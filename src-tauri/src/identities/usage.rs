// [INPUT]: Bounded Claude Code usage JSONL (both `~/.claude/projects` and active/idle `cli-slots/<record_id>/projects`), optional `<app_data>/handoff/fork-ignore-sessions.json` registry, identity HMAC keys, private SQLite ledger, quota/subscription/slot-lease side files and optional IANA display timezone.
// [OUTPUT]: Conserved scoped aggregates (100% preserving banned-account historical tokens/sessions/costs with `banned` badge flag), per-account model/effort breakdowns, proven session/activity counts, live HMAC identity registration, historical-only fallback, live subagent slot usage attribution and account-isolated HUD telemetry (15s incremental project-ingest throttle).
// [POS]: Read-only Claude source consumer and pre-switch collection boundary; never writes credentials, Claude configuration, archives or quota ledgers.
// [PROTOCOL]: Complete-line offsets, zero-open unchanged cursor fast path (no per-file owner query before skip), damaged-cursor caching with warning replay, write-free empty scans, bounded prefix/tail hashes, validated in-process snapshot cache, and v3 object/string cursor effort context live only in the usage ledger; identity database user_version remains 3. See identities/CLAUDE.md.
use super::{catalog, private};
use chrono::{DateTime, Datelike, Days, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::{GapInfo, Tz};
use ring::digest;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

#[path = "usage_attribution.rs"]
mod attribution;
#[path = "usage_logs.rs"]
pub mod logs;
#[cfg(test)]
#[path = "usage_reliability_tests.rs"]
mod reliability_tests;
#[cfg(test)]
#[path = "usage_perf_tests.rs"]
mod perf_tests;

const MAX_DEPTH: usize = 6;
const MAX_LINE_BYTES: usize = 2 * 1024 * 1024;
const MIN_DURATION_MS: u64 = 50;
const MAX_DURATION_MS: u64 = 1_200_000;
const MONITOR_INGEST_INTERVAL_SEC: u64 = 15;
static USAGE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn monitor_scan_due(clock: u64, last_scan: u64) -> bool {
    clock.saturating_sub(last_scan) >= MONITOR_INGEST_INTERVAL_SEC
}

#[derive(Clone, Default, Serialize)]
pub struct UsageTotals {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_tokens: u64,
    pub reasoning_tokens: Option<u64>,
    pub requests: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions: Option<u64>,
}

#[derive(Clone, Serialize)]
pub struct UsageAccount {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub current: bool,
    pub totals: UsageTotals,
}
#[derive(Clone, Serialize)]
pub struct UsageAccountSummary {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub current: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slot_active: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub banned: bool,
    pub totals: UsageTotals,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<UsageModel>,
}
#[derive(Clone, Serialize)]
pub struct UsageDaily {
    pub day: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_at: Option<u64>,
    pub totals: UsageTotals,
}
#[derive(Clone, Serialize)]
pub struct UsageEffort {
    pub effort: String,
    pub totals: UsageTotals,
}
#[derive(Clone, Serialize)]
pub struct UsageModel {
    pub model: String,
    pub totals: UsageTotals,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<UsageEffort>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UsageAttributionConfig {
    pub fallback_account_id: Option<String>,
    pub fallback_account_name: Option<String>,
    pub unassigned_requests: u64,
    pub unassigned_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_before: Option<u64>,
}

#[derive(Clone, Serialize)]
pub struct UsageActivity {
    pub sessions: u64,
    pub active_days: u64,
}

#[derive(Clone, Serialize)]
pub struct UsageSnapshot {
    pub generated_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    pub tracking_since: Option<u64>,
    pub totals: UsageTotals,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<UsageActivity>,
    pub unattributed: UsageTotals,
    pub accounts: Vec<UsageAccountSummary>,
    pub daily: Vec<UsageDaily>,
    pub granularity: String,
    pub models: Vec<UsageModel>,
    pub warnings: Vec<String>,
    pub attribution: UsageAttributionConfig,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Counts {
    pub input: u64,
    pub output: u64,
    pub creation: u64,
    pub read: u64,
    pub reasoning: Option<u64>,
}
impl Counts {
    pub(super) fn from_usage(u: &Value) -> Option<Self> {
        let n = |v: Option<&Value>| v.and_then(Value::as_u64).unwrap_or(0);
        let creation = u
            .get("cache_creation_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_else(|| {
                u.get("cache_creation")
                    .map(|v| {
                        n(v.get("ephemeral_5m_input_tokens"))
                            .saturating_add(n(v.get("ephemeral_1h_input_tokens")))
                    })
                    .unwrap_or(0)
            });
        let output = n(u.get("output_tokens"));
        let explicit_reasoning = u
            .get("reasoning_tokens")
            .and_then(Value::as_u64)
            .or_else(|| {
                u.pointer("/output_tokens_details/reasoning_tokens")
                    .and_then(Value::as_u64)
            });
        let value = Self {
            input: n(u.get("input_tokens")),
            output,
            creation,
            read: n(u.get("cache_read_input_tokens")),
            reasoning: explicit_reasoning,
        };
        (value.input + value.output + value.creation + value.read > 0).then_some(value)
    }
    fn add_to(&self, out: &mut UsageTotals) {
        out.input_tokens = out.input_tokens.saturating_add(self.input);
        out.output_tokens = out.output_tokens.saturating_add(self.output);
        out.cache_creation_tokens = out.cache_creation_tokens.saturating_add(self.creation);
        out.cache_read_tokens = out.cache_read_tokens.saturating_add(self.read);
        out.total_tokens = out
            .input_tokens
            .saturating_add(out.output_tokens)
            .saturating_add(out.cache_creation_tokens)
            .saturating_add(out.cache_read_tokens);
        out.requests = out.requests.saturating_add(1);
        if let Some(r) = self.reasoning {
            out.reasoning_tokens = Some(out.reasoning_tokens.unwrap_or(0).saturating_add(r));
        }
    }
    pub(super) fn component_max(self, other: Self) -> Self {
        Self {
            input: self.input.max(other.input),
            output: self.output.max(other.output),
            creation: self.creation.max(other.creation),
            read: self.read.max(other.read),
            reasoning: match (self.reasoning, other.reasoning) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, None) | (None, a) => a,
            },
        }
    }
}
#[derive(Clone)]
pub(super) struct Event {
    pub event_key: String,
    pub message_key: Option<String>,
    pub session_key: Option<String>,
    pub session_start: Option<u64>,
    pub ts: u64,
    pub ts_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub request_start_ms: Option<u64>,
    pub model: String,
    pub effort: String,
    pub stop_reason: String,
    pub tool_count: u32,
    pub speed: String,
    pub source_kind: String,
    pub counts: Counts,
    pub account: Option<String>,
    pub weak: bool,
    pub sidechain: bool,
}
fn hex_hash(bytes: &[u8]) -> String {
    digest::digest(&digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
pub(super) const USAGE_PARSER_VERSION: i64 = 6;
pub(super) const MAX_EFFORT_RECOVERY_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug)]
pub(super) struct FileCursor {
    pub size: u64,
    pub mtime: u64,
    pub offset: u64,
    pub guard: String,
    pub effort: String,
    pub parser_version: i64,
    /// A terminated line before `offset` was invalid or oversized. Such lines never become
    /// valid later, so the cursor is cached and the warning is replayed from this flag.
    pub damaged: bool,
}

/// One completed file cursor produced by a scan and committed by `persist_scan`.
#[derive(Clone, Debug)]
pub(super) struct CursorUpdate {
    pub key: String,
    pub size: u64,
    pub mtime: u64,
    pub offset: u64,
    pub guard: String,
    pub effort: String,
    pub parser_version: i64,
    pub damaged: bool,
}

/// In-process record of the newest scan per ledger path. Empty scans update this instead of
/// committing a durable write every few seconds; the durable `meta.last_scan` is refreshed at
/// most once per `LAST_SCAN_PERSIST_SECS` or together with real ledger changes.
static LAST_SCAN: std::sync::Mutex<Option<HashMap<String, u64>>> = std::sync::Mutex::new(None);
const LAST_SCAN_PERSIST_SECS: u64 = 60;

fn ledger_key(conn: &Connection) -> String {
    conn.path().unwrap_or_default().to_string()
}

fn remember_scan(conn: &Connection, at: u64) {
    let mut guard = LAST_SCAN.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let entry = map.entry(ledger_key(conn)).or_insert(0);
    *entry = (*entry).max(at);
}

fn persisted_last_scan(conn: &Connection) -> Option<u64> {
    conn.query_row("SELECT value FROM meta WHERE key='last_scan'", [], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .ok()
    .flatten()
    .and_then(|v| v.parse::<u64>().ok())
}

/// Newest completed scan known to this process or persisted by an earlier run.
fn effective_last_scan(conn: &Connection) -> Option<u64> {
    let memory = LAST_SCAN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|map| map.get(&ledger_key(conn)).copied());
    match (persisted_last_scan(conn), memory) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

fn load_cursors(conn: &Connection) -> HashMap<String, FileCursor> {
    let mut known = HashMap::new();
    if let Ok(mut q) = conn.prepare(
        "SELECT file_key,size,mtime,offset,guard,COALESCE(effort,''),COALESCE(parser_version,0),COALESCE(damaged,0) FROM files",
    ) {
        if let Ok(rows) = q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                FileCursor {
                    size: r.get::<_, i64>(1)?.max(0) as u64,
                    mtime: r.get::<_, i64>(2)?.max(0) as u64,
                    offset: r.get::<_, i64>(3)?.max(0) as u64,
                    guard: r.get::<_, String>(4)?,
                    effort: r.get::<_, String>(5)?,
                    parser_version: r.get::<_, i64>(6)?,
                    damaged: r.get::<_, i64>(7)? != 0,
                },
            ))
        }) {
            known.extend(rows.flatten());
        }
    }
    known
}

fn load_boundaries(conn: &Connection) -> Vec<(u64, Option<String>)> {
    let mut boundaries = Vec::new();
    if let Ok(mut q) = conn.prepare("SELECT ts,account_key FROM boundaries ORDER BY ts,rowid") {
        if let Ok(rows) = q.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?.max(0) as u64,
                r.get::<_, Option<String>>(1)?,
            ))
        }) {
            boundaries.extend(rows.flatten());
        }
    }
    boundaries
}

fn clean_model(v: &Value) -> String {
    let raw = v.as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return "unknown".into();
    }
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(80)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn clean_effort_str(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(24)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn extract_effort_value(v: &Value) -> Option<&str> {
    v.as_str()
        .or_else(|| v.get("level").and_then(Value::as_str))
        .or_else(|| v.get("effort").and_then(Value::as_str))
        .or_else(|| v.get("effortLevel").and_then(Value::as_str))
}

fn clean_effort(obj: &Value, msg: &Value) -> String {
    let raw = obj
        .get("perTurnEffort")
        .and_then(extract_effort_value)
        .or_else(|| obj.get("effort").and_then(extract_effort_value))
        .or_else(|| msg.get("perTurnEffort").and_then(extract_effort_value))
        .or_else(|| msg.get("effort").and_then(extract_effort_value))
        .or_else(|| msg.pointer("/output_config/effort").and_then(extract_effort_value))
        .or_else(|| obj.pointer("/output_config/effort").and_then(extract_effort_value))
        .unwrap_or("")
        .trim();
    clean_effort_str(raw)
}

pub(super) fn parse_iso_epoch_ms(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Ok(epoch) = s.parse::<u64>() {
        if epoch > 1_000_000_000_000 {
            return Some(epoch);
        }
        return (epoch > 1_000_000_000).then(|| epoch.saturating_mul(1000));
    }
    let sec = super::profile::parse_iso_epoch_sec(s)?;
    let mut ms: u64 = 0;
    if let Some(rest) = s.get(19..) {
        if let Some(frac) = rest.strip_prefix('.') {
            let digits: Vec<u8> = frac
                .bytes()
                .take_while(|b| b.is_ascii_digit())
                .take(3)
                .collect();
            if !digits.is_empty() {
                let mut val: u64 = 0;
                for &d in &digits {
                    val = val * 10 + (d - b'0') as u64;
                }
                for _ in digits.len()..3 {
                    val *= 10;
                }
                ms = val;
            }
        }
    }
    sec.checked_mul(1000)?.checked_add(ms)
}

fn clean_stop_reason(msg: &Value) -> String {
    let raw = msg
        .get("stop_reason")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match raw.as_str() {
        "end_turn"
        | "tool_use"
        | "max_tokens"
        | "stop_sequence"
        | "refusal"
        | "pause_turn"
        | "model_context_window_exceeded" => raw,
        _ => String::new(),
    }
}

fn clean_speed(usage: &Value) -> String {
    let raw = usage
        .get("speed")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match raw.as_str() {
        "standard" | "fast" | "ultrafast" => raw,
        _ => String::new(),
    }
}

fn extract_tool_use_ids(msg: &Value, line_seq: usize) -> Vec<String> {
    let Some(arr) = msg.get("content").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        if item.get("type").and_then(Value::as_str) == Some("tool_use") {
            if let Some(id) = item
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                out.push(id.to_string());
            } else {
                out.push(format!("anon:{line_seq}:{i}"));
            }
        }
    }
    out
}

fn bounded_duration_ms(start_ms: Option<u64>, end_ms: u64) -> Option<u64> {
    let start = start_ms?;
    let delta = end_ms.checked_sub(start)?;
    (MIN_DURATION_MS..=MAX_DURATION_MS)
        .contains(&delta)
        .then_some(delta)
}

#[derive(Deserialize)]
struct LightEnvelope<'a> {
    #[serde(default, borrow)]
    uuid: Option<std::borrow::Cow<'a, str>>,
    #[serde(default, rename = "parentUuid", borrow)]
    parent_uuid: Option<std::borrow::Cow<'a, str>>,
    #[serde(default, borrow)]
    timestamp: Option<std::borrow::Cow<'a, str>>,
    #[serde(default, rename = "type", borrow)]
    record_type: Option<std::borrow::Cow<'a, str>>,
}

#[derive(Clone, Debug)]
struct UuidNode {
    ts_ms: u64,
    parent_uuid: Option<String>,
    event_key: Option<String>,
    is_user: bool,
    request_start_ms: Option<u64>,
}

fn derive_event_key(
    obj: &Value,
    msg: &Value,
    file_tag: &str,
    current_ts: u64,
    counts: Option<Counts>,
) -> String {
    let msg_id = msg.get("id").and_then(Value::as_str).unwrap_or("");
    let request_id = obj.get("requestId").and_then(Value::as_str).unwrap_or("");
    let explicit_session = obj
        .get("sessionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 254);
    let session = explicit_session.unwrap_or(file_tag);
    let line_uuid = obj
        .get("uuid")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let identity = if !msg_id.is_empty() && !request_id.is_empty() {
        format!("{msg_id}\0{request_id}")
    } else if !msg_id.is_empty() {
        format!("{session}\0message\0{msg_id}")
    } else if !request_id.is_empty() {
        format!("{session}\0request\0{request_id}")
    } else if let Some(uuid) = line_uuid {
        format!("uuid\0{uuid}")
    } else {
        let c = counts.unwrap_or_default();
        format!(
            "weak\0{session}\0{current_ts}\0{}\0{}\0{}\0{}",
            c.input, c.output, c.creation, c.read
        )
    };
    hex_hash(identity.as_bytes())
}

fn has_same_event_ancestor(
    uuid_nodes: &HashMap<String, UuidNode>,
    start_uuid: &str,
    current_event_key: &str,
) -> bool {
    let mut cursor = start_uuid;
    let mut visited: HashSet<&str> = HashSet::new();
    for _ in 0..32 {
        if !visited.insert(cursor) {
            return false;
        }
        let Some(node) = uuid_nodes.get(cursor) else {
            return false;
        };
        if node.event_key.as_deref() == Some(current_event_key) {
            return true;
        }
        if node.event_key.is_some() {
            return false;
        }
        match node.parent_uuid.as_deref() {
            Some(next) => cursor = next,
            None => return false,
        }
    }
    false
}

fn resolve_request_start_ms(
    uuid_nodes: &HashMap<String, UuidNode>,
    parent_uuid: Option<&str>,
    current_event_key: &str,
    current_ts_ms: u64,
) -> Option<u64> {
    let mut cursor = parent_uuid?;
    let mut visited: HashSet<&str> = HashSet::new();
    for _ in 0..32 {
        if !visited.insert(cursor) {
            return None;
        }
        let node = uuid_nodes.get(cursor)?;
        if node.is_user {
            // In multi-tool assistant turns, Claude Code can interleave one or more `user`
            // tool_result (and progress) lines whose ancestor chain belongs to an earlier chunk
            // of the SAME assistant event_key. Keep walking back past them to anchor on the true
            // request start.
            if let Some(ref next) = node.parent_uuid {
                if has_same_event_ancestor(uuid_nodes, next.as_str(), current_event_key) {
                    cursor = next.as_str();
                    continue;
                }
            }
            return (node.ts_ms < current_ts_ms).then_some(node.ts_ms);
        }
        if node.event_key.as_deref() == Some(current_event_key) {
            if let Some(start) = node.request_start_ms {
                return (start < current_ts_ms).then_some(start);
            }
            if let Some(ref next) = node.parent_uuid {
                cursor = next.as_str();
                continue;
            }
            return None;
        }
        if node.event_key.is_some() {
            return (node.ts_ms < current_ts_ms).then_some(node.ts_ms);
        }
        if let Some(start) = node.request_start_ms {
            return (start < current_ts_ms).then_some(start);
        }
        if let Some(ref next) = node.parent_uuid {
            cursor = next.as_str();
            continue;
        }
        return (node.ts_ms < current_ts_ms).then_some(node.ts_ms);
    }
    None
}

fn chain_needs_prefix_context(
    uuid_nodes: &HashMap<String, UuidNode>,
    parent_uuid: &str,
    current_event_key: &str,
) -> bool {
    let mut cursor = parent_uuid;
    let mut visited: HashSet<&str> = HashSet::new();
    for _ in 0..32 {
        if !visited.insert(cursor) {
            return false;
        }
        let Some(node) = uuid_nodes.get(cursor) else {
            return true;
        };
        if node.event_key.as_deref() == Some(current_event_key) {
            if node.request_start_ms.is_some() {
                return false;
            }
            match node.parent_uuid.as_deref() {
                Some(next) => {
                    cursor = next;
                    continue;
                }
                None => return false,
            }
        }
        if node.event_key.is_some() {
            return false;
        }
        if node.is_user {
            // A post-offset `user` tool_result may bridge back to a pre-offset chunk of the same event.
            match node.parent_uuid.as_deref() {
                Some(next) => {
                    cursor = next;
                    continue;
                }
                None => return false,
            }
        }
        if node.request_start_ms.is_some() {
            return false;
        }
        match node.parent_uuid.as_deref() {
            Some(next) => cursor = next,
            None => return false,
        }
    }
    false
}

fn recover_prefix_context(
    path: &Path,
    start_offset: u64,
    file_tag: &str,
    uuid_nodes: &mut HashMap<String, UuidNode>,
    event_tools: &mut HashMap<String, HashSet<String>>,
) {
    if start_offset == 0 {
        return;
    }
    let Ok(mut file) = File::open(path) else {
        return;
    };
    let scan_start = start_offset.saturating_sub(MAX_EFFORT_RECOVERY_BYTES);
    if file.seek(SeekFrom::Start(scan_start)).is_err() {
        return;
    }
    let mut reader = BufReader::new(file);
    if scan_start > 0 {
        match bounded_line(&mut reader) {
            Ok(Some((_, true))) => {}
            _ => return,
        }
    }
    let has_byte_seq = |haystack: &[u8], needle: &[u8]| {
        haystack.windows(needle.len()).any(|w| w == needle)
    };
    let mut line_seq: usize = 0;
    loop {
        line_seq = line_seq.saturating_add(1);
        let pos = match reader.stream_position() {
            Ok(p) => p,
            Err(_) => break,
        };
        if pos >= start_offset {
            break;
        }
        let (line, terminated) = match bounded_line(&mut reader) {
            Ok(Some(v)) => v,
            _ => break,
        };
        if !terminated {
            break;
        }
        let end_pos = match reader.stream_position() {
            Ok(p) => p,
            Err(_) => break,
        };
        if end_pos > start_offset {
            break;
        }
        if line.is_empty() {
            continue;
        }
        if !has_byte_seq(&line, b"\"assistant\"") {
            if let Ok(env) = serde_json::from_slice::<LightEnvelope>(&line) {
                if let (Some(u), Some(ts_str)) = (env.uuid, env.timestamp) {
                    if !u.is_empty() {
                        if let Some(ts_ms) = parse_iso_epoch_ms(&ts_str) {
                            let is_user = env.record_type.as_deref() == Some("user");
                            let parent_uuid = env
                                .parent_uuid
                                .filter(|s| !s.is_empty())
                                .map(std::borrow::Cow::into_owned);
                            uuid_nodes.entry(u.into_owned()).or_insert(UuidNode {
                                ts_ms,
                                parent_uuid,
                                event_key: None,
                                is_user,
                                request_start_ms: None,
                            });
                        }
                    }
                }
            }
            continue;
        }
        let Ok(obj) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let line_uuid = obj
            .get("uuid")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let line_parent = obj
            .get("parentUuid")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let line_ts_ms = obj
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_iso_epoch_ms);
        let record_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        if record_type != "assistant" {
            if let (Some(u), Some(ts_ms)) = (line_uuid, line_ts_ms) {
                uuid_nodes.entry(u.to_string()).or_insert(UuidNode {
                    ts_ms,
                    parent_uuid: line_parent,
                    event_key: None,
                    is_user: record_type == "user",
                    request_start_ms: None,
                });
            }
            continue;
        }
        let Some(ts_ms) = line_ts_ms else {
            continue;
        };
        let Some(msg) = obj.get("message") else {
            if let Some(u) = line_uuid {
                uuid_nodes.entry(u.to_string()).or_insert(UuidNode {
                    ts_ms,
                    parent_uuid: line_parent,
                    event_key: None,
                    is_user: false,
                    request_start_ms: None,
                });
            }
            continue;
        };
        let raw_model = msg.get("model").and_then(Value::as_str).unwrap_or("");
        if raw_model.trim().eq_ignore_ascii_case("<synthetic>") {
            if let Some(u) = line_uuid {
                uuid_nodes.entry(u.to_string()).or_insert(UuidNode {
                    ts_ms,
                    parent_uuid: line_parent,
                    event_key: None,
                    is_user: false,
                    request_start_ms: None,
                });
            }
            continue;
        }
        let counts = msg.get("usage").and_then(Counts::from_usage);
        let ev_key = derive_event_key(&obj, msg, file_tag, ts_ms / 1000, counts);
        let tool_ids = extract_tool_use_ids(msg, line_seq);
        if !tool_ids.is_empty() {
            let set = event_tools.entry(ev_key.clone()).or_default();
            for tid in tool_ids {
                set.insert(tid);
            }
        }
        if let Some(u) = line_uuid {
            let start_ms =
                resolve_request_start_ms(uuid_nodes, line_parent.as_deref(), &ev_key, ts_ms);
            uuid_nodes.entry(u.to_string()).or_insert(UuidNode {
                ts_ms,
                parent_uuid: line_parent,
                event_key: Some(ev_key),
                is_user: false,
                request_start_ms: start_ms,
            });
        }
    }
}

fn recover_prefix_effort(path: &Path, start_offset: u64) -> String {
    if start_offset == 0 {
        return String::new();
    }
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let scan_start = start_offset.saturating_sub(MAX_EFFORT_RECOVERY_BYTES);
    if file.seek(SeekFrom::Start(scan_start)).is_err() {
        return String::new();
    }
    let mut reader = BufReader::new(file);
    if scan_start > 0 {
        // Discard the initial partial line so only cleanly delimited lines are parsed.
        match bounded_line(&mut reader) {
            Ok(Some((_, true))) => {}
            _ => return String::new(),
        }
    }
    let mut recovered = String::new();
    while let Ok(pos) = reader.stream_position() {
        if pos >= start_offset {
            break;
        }
        let (line, terminated) = match bounded_line(&mut reader) {
            Ok(Some(v)) => v,
            _ => break,
        };
        if !terminated {
            break;
        }
        let end_pos = match reader.stream_position() {
            Ok(p) => p,
            Err(_) => break,
        };
        if end_pos > start_offset {
            break;
        }
        if line.is_empty() {
            continue;
        }
        if let Ok(obj) = serde_json::from_slice::<Value>(&line) {
            let effort = clean_effort(&obj, obj.get("message").unwrap_or(&Value::Null));
            if !effort.is_empty() {
                recovered = effort;
            }
        }
    }
    recovered
}

fn effort_rank(effort: &str) -> u8 {
    match effort {
        "max" => 0,
        "xhigh" => 1,
        "high" => 2,
        "medium" => 3,
        "low" => 4,
        _ => 5,
    }
}

const MAX_STREAM_LINE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_STREAM_SCALAR_BYTES: usize = 512;
const MAX_STREAM_USAGE_BYTES: usize = 8 * 1024;
const MAX_STREAM_TOOL_IDS: usize = 64;

enum LineRead {
    Complete(Vec<u8>),
    Incomplete,
    Overflow { terminated: bool },
}

fn read_line_bounded_or_overflow(reader: &mut BufReader<File>) -> io::Result<Option<LineRead>> {
    let mut line = Vec::new();
    let mut overflow = false;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(if overflow {
                Some(LineRead::Overflow { terminated: false })
            } else if !line.is_empty() {
                Some(LineRead::Incomplete)
            } else {
                None
            });
        }
        let newline = buf.iter().position(|b| *b == b'\n');
        let take = newline.map_or(buf.len(), |p| p + 1);
        if !overflow && line.len().saturating_add(take) <= MAX_LINE_BYTES {
            line.extend_from_slice(&buf[..take]);
        } else {
            overflow = true;
        }
        reader.consume(take);
        if newline.is_some() {
            return Ok(Some(if overflow {
                LineRead::Overflow { terminated: true }
            } else {
                LineRead::Complete(line)
            }));
        }
        if overflow {
            while !reader.fill_buf()?.is_empty() {
                let b = reader.fill_buf()?;
                if let Some(p) = b.iter().position(|x| *x == b'\n') {
                    reader.consume(p + 1);
                    return Ok(Some(LineRead::Overflow { terminated: true }));
                }
                let n = b.len();
                reader.consume(n);
            }
            return Ok(Some(LineRead::Overflow { terminated: false }));
        }
    }
}

fn bounded_line(reader: &mut BufReader<File>) -> io::Result<Option<(Vec<u8>, bool)>> {
    match read_line_bounded_or_overflow(reader)? {
        None => Ok(None),
        Some(LineRead::Complete(bytes)) => Ok(Some((bytes, true))),
        Some(LineRead::Incomplete) => Ok(Some((Vec::new(), false))),
        Some(LineRead::Overflow { terminated }) => Ok(Some((Vec::new(), terminated))),
    }
}

struct StreamJsonReader<'a> {
    reader: &'a mut BufReader<File>,
    remaining: u64,
    ended_at_newline: bool,
}

impl<'a> StreamJsonReader<'a> {
    fn new(reader: &'a mut BufReader<File>, max_bytes: u64) -> Self {
        Self {
            reader,
            remaining: max_bytes,
            ended_at_newline: false,
        }
    }

    fn peek(&mut self) -> Result<Option<u8>, ()> {
        if self.ended_at_newline {
            return Ok(None);
        }
        let buf = self.reader.fill_buf().map_err(|_| ())?;
        if buf.is_empty() {
            return Ok(None);
        }
        let b = buf[0];
        if b == b'\n' {
            self.reader.consume(1);
            self.ended_at_newline = true;
            return Ok(None);
        }
        Ok(Some(b))
    }

    fn next_byte(&mut self) -> Result<Option<u8>, ()> {
        if self.ended_at_newline {
            return Ok(None);
        }
        let buf = self.reader.fill_buf().map_err(|_| ())?;
        if buf.is_empty() {
            return Ok(None);
        }
        let b = buf[0];
        self.reader.consume(1);
        if b == b'\n' {
            self.ended_at_newline = true;
            return Ok(None);
        }
        if self.remaining == 0 {
            return Err(());
        }
        self.remaining -= 1;
        Ok(Some(b))
    }

    fn skip_ws(&mut self) -> Result<(), ()> {
        loop {
            match self.peek()? {
                Some(b' ' | b'\t' | b'\r') => {
                    let _ = self.next_byte()?;
                }
                _ => return Ok(()),
            }
        }
    }

    fn expect_byte(&mut self, want: u8) -> Result<(), ()> {
        match self.next_byte()? {
            Some(b) if b == want => Ok(()),
            _ => Err(()),
        }
    }

    /// Reads a JSON string literal (after opening quote was consumed) into `out` up to
    /// `cap` raw bytes. Returns `Ok(true)` if the string fit without truncation.
    fn read_string_inner(&mut self, out: Option<&mut Vec<u8>>, cap: usize) -> Result<bool, ()> {
        let mut out = out;
        let mut truncated = false;
        let mut escaped = false;
        loop {
            let buf = self.reader.fill_buf().map_err(|_| ())?;
            if buf.is_empty() {
                return Err(());
            }
            let stop = buf
                .iter()
                .position(|&b| b == b'\n' || b == b'"' || b == b'\\');
            let chunk_end = stop.unwrap_or(buf.len());
            if chunk_end > 0 {
                if self.remaining < chunk_end as u64 {
                    return Err(());
                }
                self.remaining -= chunk_end as u64;
                if let Some(ref mut target) = out {
                    if !truncated && target.len().saturating_add(chunk_end) <= cap {
                        target.extend_from_slice(&buf[..chunk_end]);
                    } else {
                        truncated = true;
                    }
                }
                escaped = false;
                self.reader.consume(chunk_end);
                continue;
            }
            let b = buf[0];
            if b == b'\n' {
                return Err(());
            }
            if self.remaining == 0 {
                return Err(());
            }
            self.reader.consume(1);
            self.remaining -= 1;
            if escaped {
                if let Some(ref mut target) = out {
                    if !truncated && target.len() < cap {
                        target.push(b);
                    } else {
                        truncated = true;
                    }
                }
                escaped = false;
            } else if b == b'\\' {
                if let Some(ref mut target) = out {
                    if !truncated && target.len() < cap {
                        target.push(b);
                    } else {
                        truncated = true;
                    }
                }
                escaped = true;
            } else if b == b'"' {
                return Ok(!truncated);
            }
        }
    }

    fn read_json_string(&mut self, cap: usize) -> Result<Option<String>, ()> {
        self.expect_byte(b'"')?;
        let mut raw = Vec::new();
        raw.push(b'"');
        let fit = self.read_string_inner(Some(&mut raw), cap.saturating_add(1))?;
        if !fit {
            return Ok(None);
        }
        raw.push(b'"');
        serde_json::from_slice::<String>(&raw)
            .map(Some)
            .map_err(|_| ())
    }

    fn skip_string(&mut self) -> Result<(), ()> {
        self.expect_byte(b'"')?;
        let _ = self.read_string_inner(None, 0)?;
        Ok(())
    }

    fn capture_value_bytes(&mut self, out: &mut Vec<u8>, cap: usize, depth: usize) -> Result<bool, ()> {
        if depth > 32 {
            return Err(());
        }
        self.skip_ws()?;
        let mut fit = true;
        let first = match self.peek()? {
            Some(b) => b,
            None => return Err(()),
        };
        match first {
            b'"' => {
                self.expect_byte(b'"')?;
                if out.len() < cap {
                    out.push(b'"');
                } else {
                    fit = false;
                }
                let ok = self.read_string_inner(Some(out), cap.saturating_sub(1))?;
                if !ok {
                    fit = false;
                }
                if out.len() < cap {
                    out.push(b'"');
                } else {
                    fit = false;
                }
                Ok(fit)
            }
            b'{' => {
                self.expect_byte(b'{')?;
                if out.len() < cap {
                    out.push(b'{');
                } else {
                    fit = false;
                }
                self.skip_ws()?;
                if self.peek()? == Some(b'}') {
                    self.expect_byte(b'}')?;
                    if out.len() < cap {
                        out.push(b'}');
                    } else {
                        fit = false;
                    }
                    return Ok(fit);
                }
                loop {
                    self.skip_ws()?;
                    if !self.capture_value_bytes(out, cap, depth + 1)? {
                        fit = false;
                    }
                    self.skip_ws()?;
                    self.expect_byte(b':')?;
                    if out.len() < cap {
                        out.push(b':');
                    } else {
                        fit = false;
                    }
                    if !self.capture_value_bytes(out, cap, depth + 1)? {
                        fit = false;
                    }
                    self.skip_ws()?;
                    match self.next_byte()? {
                        Some(b',') => {
                            if out.len() < cap {
                                out.push(b',');
                            } else {
                                fit = false;
                            }
                        }
                        Some(b'}') => {
                            if out.len() < cap {
                                out.push(b'}');
                            } else {
                                fit = false;
                            }
                            return Ok(fit);
                        }
                        _ => return Err(()),
                    }
                }
            }
            b'[' => {
                self.expect_byte(b'[')?;
                if out.len() < cap {
                    out.push(b'[');
                } else {
                    fit = false;
                }
                self.skip_ws()?;
                if self.peek()? == Some(b']') {
                    self.expect_byte(b']')?;
                    if out.len() < cap {
                        out.push(b']');
                    } else {
                        fit = false;
                    }
                    return Ok(fit);
                }
                loop {
                    if !self.capture_value_bytes(out, cap, depth + 1)? {
                        fit = false;
                    }
                    self.skip_ws()?;
                    match self.next_byte()? {
                        Some(b',') => {
                            if out.len() < cap {
                                out.push(b',');
                            } else {
                                fit = false;
                            }
                        }
                        Some(b']') => {
                            if out.len() < cap {
                                out.push(b']');
                            } else {
                                fit = false;
                            }
                            return Ok(fit);
                        }
                        _ => return Err(()),
                    }
                }
            }
            _ => {
                while let Some(b) = self.peek()? {
                    if matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r') {
                        break;
                    }
                    let ch = self.next_byte()?.ok_or(())?;
                    if out.len() < cap {
                        out.push(ch);
                    } else {
                        fit = false;
                    }
                }
                Ok(fit)
            }
        }
    }

    fn skip_value(&mut self, depth: usize) -> Result<(), ()> {
        if depth > 64 {
            return Err(());
        }
        self.skip_ws()?;
        let first = self.peek()?.ok_or(())?;
        match first {
            b'"' => self.skip_string(),
            b'{' => {
                self.expect_byte(b'{')?;
                self.skip_ws()?;
                if self.peek()? == Some(b'}') {
                    return self.expect_byte(b'}');
                }
                loop {
                    self.skip_ws()?;
                    self.skip_string()?;
                    self.skip_ws()?;
                    self.expect_byte(b':')?;
                    self.skip_value(depth + 1)?;
                    self.skip_ws()?;
                    match self.next_byte()? {
                        Some(b',') => continue,
                        Some(b'}') => return Ok(()),
                        _ => return Err(()),
                    }
                }
            }
            b'[' => {
                self.expect_byte(b'[')?;
                self.skip_ws()?;
                if self.peek()? == Some(b']') {
                    return self.expect_byte(b']');
                }
                loop {
                    self.skip_value(depth + 1)?;
                    self.skip_ws()?;
                    match self.next_byte()? {
                        Some(b',') => continue,
                        Some(b']') => return Ok(()),
                        _ => return Err(()),
                    }
                }
            }
            b't' => self.skip_literal(b"true"),
            b'f' => self.skip_literal(b"false"),
            b'n' => self.skip_literal(b"null"),
            b'-' | b'0'..=b'9' => {
                let mut seen = false;
                while let Some(b) = self.peek()? {
                    if matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                        let _ = self.next_byte()?;
                        seen = true;
                    } else {
                        break;
                    }
                }
                if seen { Ok(()) } else { Err(()) }
            }
            _ => Err(()),
        }
    }

    fn skip_literal(&mut self, lit: &[u8]) -> Result<(), ()> {
        for &want in lit {
            self.expect_byte(want)?;
        }
        Ok(())
    }

    fn read_bool(&mut self) -> Result<bool, ()> {
        self.skip_ws()?;
        match self.peek()? {
            Some(b't') => {
                self.skip_literal(b"true")?;
                Ok(true)
            }
            Some(b'f') => {
                self.skip_literal(b"false")?;
                Ok(false)
            }
            _ => {
                self.skip_value(1)?;
                Ok(false)
            }
        }
    }

    fn parse_content_tool_ids(&mut self) -> Result<Vec<Value>, ()> {
        self.skip_ws()?;
        if self.peek()? != Some(b'[') {
            self.skip_value(1)?;
            return Ok(Vec::new());
        }
        self.expect_byte(b'[')?;
        let mut tools = Vec::new();
        self.skip_ws()?;
        if self.peek()? == Some(b']') {
            self.expect_byte(b']')?;
            return Ok(tools);
        }
        loop {
            self.skip_ws()?;
            if self.peek()? == Some(b'{') {
                self.expect_byte(b'{')?;
                let mut is_tool_use = false;
                let mut tool_id: Option<String> = None;
                self.skip_ws()?;
                if self.peek()? != Some(b'}') {
                    loop {
                        self.skip_ws()?;
                        let key = self.read_json_string(64)?.unwrap_or_default();
                        self.skip_ws()?;
                        self.expect_byte(b':')?;
                        match key.as_str() {
                            "type" => {
                                self.skip_ws()?;
                                if self.peek()? == Some(b'"') {
                                    if let Some(t) = self.read_json_string(64)? {
                                        is_tool_use = t == "tool_use" || t == "server_tool_use";
                                    }
                                } else {
                                    self.skip_value(2)?;
                                }
                            }
                            "id" => {
                                self.skip_ws()?;
                                if self.peek()? == Some(b'"') {
                                    tool_id = self.read_json_string(128)?;
                                } else {
                                    self.skip_value(2)?;
                                }
                            }
                            _ => self.skip_value(2)?,
                        }
                        self.skip_ws()?;
                        match self.next_byte()? {
                            Some(b',') => continue,
                            Some(b'}') => break,
                            _ => return Err(()),
                        }
                    }
                } else {
                    self.expect_byte(b'}')?;
                }
                if is_tool_use && tools.len() < MAX_STREAM_TOOL_IDS {
                    let mut m = serde_json::Map::new();
                    m.insert("type".into(), Value::String("tool_use".into()));
                    if let Some(id) = tool_id {
                        m.insert("id".into(), Value::String(id));
                    }
                    tools.push(Value::Object(m));
                }
            } else {
                self.skip_value(2)?;
            }
            self.skip_ws()?;
            match self.next_byte()? {
                Some(b',') => continue,
                Some(b']') => return Ok(tools),
                _ => return Err(()),
            }
        }
    }

    fn parse_message_object(&mut self) -> Result<Value, ()> {
        self.skip_ws()?;
        if self.peek()? != Some(b'{') {
            self.skip_value(1)?;
            return Ok(Value::Null);
        }
        self.expect_byte(b'{')?;
        let mut map = serde_json::Map::new();
        self.skip_ws()?;
        if self.peek()? == Some(b'}') {
            self.expect_byte(b'}')?;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_ws()?;
            let key = self.read_json_string(64)?.unwrap_or_default();
            self.skip_ws()?;
            self.expect_byte(b':')?;
            match key.as_str() {
                "id" | "model" | "stop_reason" | "effort" | "effortLevel" => {
                    self.skip_ws()?;
                    if self.peek()? == Some(b'"') {
                        if let Some(v) = self.read_json_string(MAX_STREAM_SCALAR_BYTES)? {
                            map.insert(key, Value::String(v));
                        }
                    } else {
                        self.skip_value(2)?;
                    }
                }
                "usage" => {
                    let mut raw = Vec::new();
                    let fit = self.capture_value_bytes(&mut raw, MAX_STREAM_USAGE_BYTES, 2)?;
                    if fit {
                        let parsed: Value = serde_json::from_slice(&raw).map_err(|_| ())?;
                        map.insert(key, parsed);
                    }
                }
                "content" => {
                    let tools = self.parse_content_tool_ids()?;
                    if !tools.is_empty() {
                        map.insert("content".into(), Value::Array(tools));
                    }
                }
                _ => self.skip_value(2)?,
            }
            self.skip_ws()?;
            match self.next_byte()? {
                Some(b',') => continue,
                Some(b'}') => return Ok(Value::Object(map)),
                _ => return Err(()),
            }
        }
    }

    fn finish_to_newline(&mut self) -> Result<(), ()> {
        while !self.ended_at_newline {
            match self.peek()? {
                Some(b' ' | b'\t' | b'\r') => {
                    let _ = self.next_byte()?;
                }
                None => break,
                Some(_) => return Err(()),
            }
        }
        Ok(())
    }
}

/// Streams an oversized (>2 MiB, <=64 MiB) terminated JSONL object in O(1) memory, skipping
/// giant content/result/base64 fields while preserving every metadata field consumed by
/// `parse_file_core`. Returns `Ok((obj, next_offset))` on valid JSON ending at `\n`.
fn stream_extract_oversized_record(
    reader: &mut BufReader<File>,
    line_start_offset: u64,
) -> Result<(Value, u64), ()> {
    reader.seek(SeekFrom::Start(line_start_offset)).map_err(|_| ())?;
    let mut sr = StreamJsonReader::new(reader, MAX_STREAM_LINE_BYTES);
    sr.skip_ws()?;
    sr.expect_byte(b'{')?;
    let mut map = serde_json::Map::new();
    sr.skip_ws()?;
    if sr.peek()? != Some(b'}') {
        loop {
            sr.skip_ws()?;
            let key = sr.read_json_string(64)?.unwrap_or_default();
            sr.skip_ws()?;
            sr.expect_byte(b':')?;
            match key.as_str() {
                "type" | "timestamp" | "uuid" | "parentUuid" | "sessionId" | "requestId"
                | "effort" | "effortLevel" => {
                    sr.skip_ws()?;
                    if sr.peek()? == Some(b'"') {
                        if let Some(v) = sr.read_json_string(MAX_STREAM_SCALAR_BYTES)? {
                            map.insert(key, Value::String(v));
                        }
                    } else {
                        sr.skip_value(1)?;
                    }
                }
                "isSidechain" => {
                    let b = sr.read_bool()?;
                    map.insert(key, Value::Bool(b));
                }
                "message" => {
                    let msg = sr.parse_message_object()?;
                    if msg.is_object() {
                        map.insert(key, msg);
                    }
                }
                _ => sr.skip_value(1)?,
            }
            sr.skip_ws()?;
            match sr.next_byte()? {
                Some(b',') => continue,
                Some(b'}') => break,
                _ => return Err(()),
            }
        }
    } else {
        sr.expect_byte(b'}')?;
    }
    sr.finish_to_newline()?;
    let next_offset = reader.stream_position().map_err(|_| ())?;
    Ok((Value::Object(map), next_offset))
}

#[cfg(test)]
pub(super) fn parse_file_with_fork_cutoff(
    path: &Path,
    file_tag: &str,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    fork_weak_cutoff_sec: Option<u64>,
) -> Option<(u64, u64, bool)> {
    let outcome = parse_file_core(
        path,
        file_tag,
        events,
        warnings,
        0,
        "",
        "main",
        fork_weak_cutoff_sec,
    )?;
    Some((
        outcome.size,
        outcome.mtime,
        outcome.io_complete && !outcome.damaged && outcome.offset == outcome.size,
    ))
}

#[cfg(test)]
pub(super) fn parse_file(
    path: &Path,
    file_tag: &str,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
) -> Option<(u64, u64, bool)> {
    let (size, mtime, offset, complete, _) =
        parse_file_from_with_context(path, file_tag, events, warnings, 0, "")?;
    Some((size, mtime, complete && offset == size))
}

#[cfg(test)]
pub(super) fn parse_file_from(
    path: &Path,
    file_tag: &str,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    start_offset: u64,
) -> Option<(u64, u64, u64, bool)> {
    let (size, mtime, offset, complete, _) =
        parse_file_from_with_context(path, file_tag, events, warnings, start_offset, "")?;
    Some((size, mtime, offset, complete))
}

#[cfg(test)]
pub(super) fn parse_file_from_with_context(
    path: &Path,
    file_tag: &str,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    start_offset: u64,
    initial_effort: &str,
) -> Option<(u64, u64, u64, bool, String)> {
    let outcome = parse_file_core(
        path,
        file_tag,
        events,
        warnings,
        start_offset,
        initial_effort,
        "main",
        None,
    )?;
    Some((
        outcome.size,
        outcome.mtime,
        outcome.offset,
        outcome.io_complete && !outcome.damaged,
        outcome.last_effort,
    ))
}

/// Result of one bounded incremental parse. `io_complete=false` means a read failed and the
/// cursor must be retried; `damaged=true` means a terminated line was invalid or oversized,
/// which is permanent for append-only logs and therefore still allows caching the cursor.
pub(super) struct ParseOutcome {
    pub size: u64,
    pub mtime: u64,
    pub offset: u64,
    pub io_complete: bool,
    pub damaged: bool,
    pub last_effort: String,
}

/// `fork_weak_cutoff_sec` is the newest active `fork-ignore-sessions.json` registration. When it
/// is set, assistant records carrying neither `message.id` nor `requestId` and stamped at or
/// before it are treated as scrubbed fork-resume history copies: their uuid still joins the
/// duration chain, but no usage event is produced. `None` keeps the historical behavior.
#[allow(clippy::too_many_arguments)]
fn parse_file_core(
    path: &Path,
    file_tag: &str,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    start_offset: u64,
    initial_effort: &str,
    source_kind: &str,
    fork_weak_cutoff_sec: Option<u64>,
) -> Option<ParseOutcome> {
    let meta = match fs::symlink_metadata(path) {
        Ok(v) => v,
        Err(_) => {
            warnings.push("partial_scan".into());
            return None;
        }
    };
    if !meta.is_file() || meta.len() == 0 {
        warnings.push("partial_scan".into());
        return None;
    }
    if private::safe(path).is_err() {
        warnings.push("partial_scan".into());
        return None;
    }
    let modified = match meta
        .modified()
        .ok()
        .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
    {
        Some(v) => v.as_nanos() as u64,
        None => {
            warnings.push("partial_scan".into());
            return None;
        }
    };
    let mut reader = match File::open(path) {
        Ok(v) => BufReader::new(v),
        Err(_) => {
            warnings.push("partial_scan".into());
            return None;
        }
    };
    if start_offset > meta.len() {
        warnings.push("partial_scan".into());
        return None;
    }
    reader.seek(SeekFrom::Start(start_offset)).ok()?;
    let mut complete_offset = start_offset;
    let mut weak = false;
    let mut complete = true;
    let mut damaged = false;
    let mut last_effort = clean_effort_str(initial_effort);
    let session_roots = attribution::session_roots(path);
    // Maps record uuid -> timestamp, parentUuid chain, and turn metadata for accurate duration recovery.
    let mut uuid_nodes: HashMap<String, UuidNode> = HashMap::new();
    let mut prefix_ctx_loaded = false;
    let mut event_tools: HashMap<String, HashSet<String>> = HashMap::new();
    let mut line_seq: usize = 0;
    loop {
        line_seq = line_seq.saturating_add(1);
        let line_start = complete_offset;
        let line_read = match read_line_bounded_or_overflow(&mut reader) {
            Ok(Some(v)) => v,
            Ok(None) => break,
            Err(_) => {
                warnings.push("partial_scan".into());
                complete = false;
                break;
            }
        };
        let obj: Value = match line_read {
            LineRead::Incomplete => {
                // Claude often appends a JSONL record in multiple writes. Keep the offset at
                // the start of this tail so the next poll retries only this unfinished line.
                break;
            }
            LineRead::Overflow { terminated: false } => {
                // Oversized tail without terminating newline: retry on the next poll.
                break;
            }
            LineRead::Overflow { terminated: true } => {
                let after_overflow = reader.stream_position().ok()?;
                match stream_extract_oversized_record(&mut reader, line_start) {
                    Ok((parsed, next_off)) => {
                        complete_offset = next_off;
                        let _ = reader.seek(SeekFrom::Start(next_off));
                        parsed
                    }
                    Err(_) => {
                        let _ = reader.seek(SeekFrom::Start(after_overflow));
                        complete_offset = after_overflow;
                        warnings.push("invalid_records".into());
                        damaged = true;
                        continue;
                    }
                }
            }
            LineRead::Complete(line) => {
                complete_offset = reader.stream_position().ok()?;
                if line.is_empty() {
                    warnings.push("invalid_records".into());
                    damaged = true;
                    continue;
                }
                let has_byte_seq = |haystack: &[u8], needle: &[u8]| {
                    haystack.windows(needle.len()).any(|w| w == needle)
                };
                if line.len() > 1024
                    && !has_byte_seq(&line, b"\"assistant\"")
                    && !has_byte_seq(&line, b"\"effort\"")
                    && !has_byte_seq(&line, b"\"effortLevel\"")
                    && !has_byte_seq(&line, b"\\u")
                {
                    match serde_json::from_slice::<LightEnvelope>(&line) {
                        Ok(env) => {
                            if let (Some(u), Some(ts_str)) = (env.uuid, env.timestamp) {
                                if !u.is_empty() {
                                    if let Some(ts_ms) = parse_iso_epoch_ms(&ts_str) {
                                        let is_user = env.record_type.as_deref() == Some("user");
                                        let parent_uuid = env
                                            .parent_uuid
                                            .filter(|s| !s.is_empty())
                                            .map(std::borrow::Cow::into_owned);
                                        uuid_nodes.insert(
                                            u.into_owned(),
                                            UuidNode {
                                                ts_ms,
                                                parent_uuid,
                                                event_key: None,
                                                is_user,
                                                request_start_ms: None,
                                            },
                                        );
                                    }
                                }
                            }
                        }
                        Err(_) => {
                            warnings.push("invalid_records".into());
                            damaged = true;
                        }
                    }
                    continue;
                }
                let Ok(parsed) = serde_json::from_slice::<Value>(&line) else {
                    warnings.push("invalid_records".into());
                    damaged = true;
                    continue;
                };
                parsed
            }
        };
        let line_effort = clean_effort(&obj, obj.get("message").unwrap_or(&Value::Null));
        if !line_effort.is_empty() {
            last_effort = line_effort.clone();
        }
        let line_uuid = obj
            .get("uuid")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let line_parent_uuid = obj
            .get("parentUuid")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let line_ts_ms = obj
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_iso_epoch_ms);
        let record_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        if record_type != "assistant" {
            if let (Some(u), Some(ts_ms)) = (line_uuid, line_ts_ms) {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: record_type == "user",
                        request_start_ms: None,
                    },
                );
            }
            continue;
        }
        let Some(current_ts_ms) = line_ts_ms else {
            warnings.push("invalid_records".into());
            damaged = true;
            continue;
        };
        let current_ts = current_ts_ms / 1000;
        let Some(msg) = obj.get("message") else {
            if let Some(u) = line_uuid {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms: current_ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: false,
                        request_start_ms: None,
                    },
                );
            }
            continue;
        };
        let Some(usage_obj) = msg.get("usage") else {
            if let Some(u) = line_uuid {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms: current_ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: false,
                        request_start_ms: None,
                    },
                );
            }
            continue;
        };
        let Some(counts) = Counts::from_usage(usage_obj) else {
            if let Some(u) = line_uuid {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms: current_ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: false,
                        request_start_ms: None,
                    },
                );
            }
            continue;
        };
        if current_ts == 0 {
            warnings.push("invalid_records".into());
            continue;
        }
        let raw_model = msg.get("model").and_then(Value::as_str).unwrap_or("");
        if raw_model.trim().eq_ignore_ascii_case("<synthetic>") {
            if let Some(u) = line_uuid {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms: current_ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: false,
                        request_start_ms: None,
                    },
                );
            }
            continue;
        }
        let model = clean_model(&msg["model"]);
        let effort = if !line_effort.is_empty() {
            line_effort
        } else {
            last_effort.clone()
        };
        let stop_reason = clean_stop_reason(msg);
        let speed = clean_speed(usage_obj);
        let msg_id = msg.get("id").and_then(Value::as_str).unwrap_or("");
        let request_id = obj.get("requestId").and_then(Value::as_str).unwrap_or("");
        if msg_id.is_empty()
            && request_id.is_empty()
            && fork_weak_cutoff_sec.is_some_and(|cutoff| current_ts <= cutoff)
        {
            // Scrubbed fork-resume history replay: the original session already counted it.
            if let Some(u) = line_uuid {
                uuid_nodes.insert(
                    u.to_string(),
                    UuidNode {
                        ts_ms: current_ts_ms,
                        parent_uuid: line_parent_uuid.map(str::to_string),
                        event_key: None,
                        is_user: false,
                        request_start_ms: None,
                    },
                );
            }
            continue;
        }
        let explicit_session = obj
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 254);
        let session_key = explicit_session.map(attribution::session_hash);
        let session_start = session_key
            .as_ref()
            .and_then(|key| session_roots.get(key))
            .copied();
        let is_weak = msg_id.is_empty() || request_id.is_empty();
        weak |= is_weak;
        // Hash all identifiers at the boundary. The ledger never stores raw IDs, paths, or message bodies.
        let event_key = derive_event_key(&obj, msg, file_tag, current_ts, Some(counts));
        let message_key = (!msg_id.is_empty()).then(|| hex_hash(msg_id.as_bytes()));
        let sidechain = obj
            .get("isSidechain")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        // Resolve request start timestamp from parentUuid (with bounded prefix recovery on incremental scans,
        // including when a post-offset bridge node like `<synthetic>`, `progress`, or `tool_result` points before `start_offset`).
        if let Some(parent_u) = line_parent_uuid {
            if start_offset > 0
                && !prefix_ctx_loaded
                && chain_needs_prefix_context(&uuid_nodes, parent_u, &event_key)
            {
                prefix_ctx_loaded = true;
                recover_prefix_context(
                    path,
                    start_offset,
                    file_tag,
                    &mut uuid_nodes,
                    &mut event_tools,
                );
            }
        }
        let request_start_ms =
            resolve_request_start_ms(&uuid_nodes, line_parent_uuid, &event_key, current_ts_ms);
        if let Some(u) = line_uuid {
            let effective_start = request_start_ms
                .or_else(|| events.get(&event_key).and_then(|e| e.request_start_ms));
            uuid_nodes.insert(
                u.to_string(),
                UuidNode {
                    ts_ms: current_ts_ms,
                    parent_uuid: line_parent_uuid.map(str::to_string),
                    event_key: Some(event_key.clone()),
                    is_user: false,
                    request_start_ms: effective_start,
                },
            );
        }

        let tool_ids = extract_tool_use_ids(msg, line_seq);
        let tool_count = if !tool_ids.is_empty() {
            let set = event_tools.entry(event_key.clone()).or_default();
            for tid in tool_ids {
                set.insert(tid);
            }
            set.len() as u32
        } else {
            event_tools
                .get(&event_key)
                .map(|s| s.len() as u32)
                .unwrap_or(0)
        };
        let duration_ms = bounded_duration_ms(request_start_ms, current_ts_ms);
        let event = Event {
            event_key: event_key.clone(),
            message_key,
            session_key,
            session_start,
            ts: current_ts,
            ts_ms: Some(current_ts_ms),
            duration_ms,
            request_start_ms,
            model,
            effort,
            stop_reason,
            tool_count,
            speed,
            source_kind: source_kind.to_string(),
            counts,
            account: None,
            weak: is_weak,
            sidechain,
        };
        events
            .entry(event_key)
            .and_modify(|old| {
                if old.sidechain != event.sidechain {
                    if old.sidechain {
                        *old = event.clone();
                    }
                    return;
                }
                old.counts = old.counts.component_max(event.counts);
                old.session_key = old
                    .session_key
                    .clone()
                    .or_else(|| event.session_key.clone());
                if event.ts > old.ts {
                    old.ts = event.ts;
                }
                old.ts_ms = match (old.ts_ms, event.ts_ms) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, None) | (None, a) => a,
                };
                old.request_start_ms = match (old.request_start_ms, event.request_start_ms) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                let end_ms = old.ts_ms.unwrap_or_else(|| old.ts.saturating_mul(1000));
                old.duration_ms = if old.request_start_ms.is_some() {
                    bounded_duration_ms(old.request_start_ms, end_ms)
                } else {
                    old.duration_ms.or(event.duration_ms)
                };
                if old.model == "unknown" {
                    old.model = event.model.clone();
                }
                if old.effort.is_empty() && !event.effort.is_empty() {
                    old.effort = event.effort.clone();
                }
                if !event.stop_reason.is_empty() {
                    old.stop_reason = event.stop_reason.clone();
                }
                old.tool_count = old.tool_count.max(event.tool_count);
                if old.speed.is_empty() && !event.speed.is_empty() {
                    old.speed = event.speed.clone();
                }
                if old.source_kind == "main" && event.source_kind != "main" {
                    old.source_kind = event.source_kind.clone();
                }
            })
            .or_insert(event);
    }
    if weak {
        warnings.push("weak_ids".into());
    }
    Some(ParseOutcome {
        size: meta.len(),
        mtime: modified,
        offset: complete_offset,
        io_complete: complete,
        damaged,
        last_effort,
    })
}

// At most 8 KiB of completed data is read to distinguish normal appends from
// prefix/boundary rewrites. Store only hashes, never source bytes or paths.
fn cursor_guard(path: &Path, offset: u64) -> io::Result<String> {
    let mut file = File::open(path)?;
    let length = offset.min(4096) as usize;
    let mut sample = vec![0; length * 2];
    file.read_exact(&mut sample[..length])?;
    file.seek(SeekFrom::Start(offset.saturating_sub(length as u64)))?;
    file.read_exact(&mut sample[length..])?;
    Ok(hex_hash(&sample))
}

/// Local fork-session registry written by `claude-relay.ps1` before a cross-account
/// `--resume <id> --fork-session`; it never lives inside a Claude `.jsonl`.
const FORK_IGNORE_FILE: &str = "fork-ignore-sessions.json";
const FORK_IGNORE_MAX_BYTES: u64 = 256 * 1024;
const FORK_IGNORE_TTL_SEC: u64 = 7 * 24 * 3600;
const FORK_IGNORE_FUTURE_SKEW_SEC: u64 = 300;
const FORK_IGNORE_MAX_ID_LEN: usize = 128;

/// Read-only scan context derived from `<app_data>/handoff/fork-ignore-sessions.json`.
/// An empty value (missing, oversized, linked or malformed registry) keeps every legacy rule.
#[derive(Clone, Debug, Default)]
pub(super) struct ForkIgnore {
    sessions: HashSet<String>,
    weak_cutoff_sec: Option<u64>,
}

impl ForkIgnore {
    pub(super) fn load(vault: &Path, clock: u64) -> Self {
        vault
            .parent()
            .map(|app_data| {
                Self::load_file(&app_data.join("handoff").join(FORK_IGNORE_FILE), clock)
            })
            .unwrap_or_default()
    }

    fn load_file(path: &Path, clock: u64) -> Self {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return Self::default();
        };
        if crate::cleaner::linked(&meta) || !meta.is_file() || meta.len() > FORK_IGNORE_MAX_BYTES
        {
            return Self::default();
        }
        let Ok(file) = File::open(path) else {
            return Self::default();
        };
        let mut bytes = Vec::new();
        if file
            .take(FORK_IGNORE_MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() as u64 > FORK_IGNORE_MAX_BYTES
        {
            return Self::default();
        }
        Self::parse(&bytes, clock)
    }

    /// Only `schema==1` entries registered within the last 7 days (and at most 5 minutes in the
    /// future) are active. Any structural error yields an empty registry instead of an error.
    pub(super) fn parse(bytes: &[u8], clock: u64) -> Self {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let Ok(root) = serde_json::from_slice::<Value>(bytes) else {
            return Self::default();
        };
        if root.get("schema").and_then(Value::as_u64) != Some(1) {
            return Self::default();
        }
        let Some(entries) = root.get("entries").and_then(Value::as_array) else {
            return Self::default();
        };
        let mut out = Self::default();
        for entry in entries {
            let Some(id) = entry
                .get("session_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| {
                    !id.is_empty()
                        && id.len() <= FORK_IGNORE_MAX_ID_LEN
                        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                })
            else {
                continue;
            };
            let Some(created) = entry.get("created_at_sec").and_then(Value::as_u64) else {
                continue;
            };
            if created > clock.saturating_add(FORK_IGNORE_FUTURE_SKEW_SEC)
                || clock.saturating_sub(created) > FORK_IGNORE_TTL_SEC
            {
                continue;
            }
            out.sessions.insert(id.to_ascii_lowercase());
            out.weak_cutoff_sec = Some(out.weak_cutoff_sec.map_or(created, |c| c.max(created)));
        }
        out
    }

    #[cfg(test)]
    pub(super) fn weak_cutoff_sec(&self) -> Option<u64> {
        self.weak_cutoff_sec
    }

    pub(super) fn skips(&self, path: &Path) -> bool {
        !self.sessions.is_empty()
            && path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|stem| self.sessions.contains(&stem.to_ascii_lowercase()))
    }
}

#[cfg(test)]
fn scan_dir(
    dir: &Path,
    depth: usize,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    cache: &mut Vec<CursorUpdate>,
    known: &HashMap<String, FileCursor>,
    source_kind: &str,
) {
    scan_dir_with(
        dir,
        depth,
        events,
        warnings,
        cache,
        known,
        source_kind,
        &ForkIgnore::default(),
    );
}

#[allow(clippy::too_many_arguments)]
fn scan_dir_with(
    dir: &Path,
    depth: usize,
    events: &mut HashMap<String, Event>,
    warnings: &mut Vec<String>,
    cache: &mut Vec<CursorUpdate>,
    known: &HashMap<String, FileCursor>,
    source_kind: &str,
    fork: &ForkIgnore,
) {
    if depth > MAX_DEPTH {
        warnings.push("partial_scan".into());
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        warnings.push("partial_scan".into());
        return;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            warnings.push("partial_scan".into());
            continue;
        };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            warnings.push("partial_scan".into());
            continue;
        };
        // Links and special files are rejected from metadata alone; the owner (SID) check
        // below runs before any byte of a file is opened or a directory is traversed.
        if crate::cleaner::linked(&meta) || (!meta.is_file() && !meta.is_dir()) {
            warnings.push("partial_scan".into());
            continue;
        }
        if meta.is_dir() {
            if super::private::safe(&path).is_err() {
                warnings.push("partial_scan".into());
                continue;
            }
            scan_dir_with(
                &path,
                depth + 1,
                events,
                warnings,
                cache,
                known,
                source_kind,
                fork,
            );
        } else if meta.is_file() && path.extension().is_some_and(|x| x == "jsonl") {
            if fork.skips(&path) {
                // Registered scrubbed fork transcript: its history was counted in the source
                // session, so it never produces events (nor a cursor) while registered.
                continue;
            }
            let tag = hex_hash(path.to_string_lossy().as_bytes());
            let mtime = meta
                .modified()
                .ok()
                .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
                .map(|v| v.as_nanos() as u64);
            if let (Some(old), Some(mtime)) = (known.get(&tag), mtime) {
                if old.parser_version >= USAGE_PARSER_VERSION
                    && old.size == meta.len()
                    && old.mtime == mtime
                    && old.offset == meta.len()
                    && !old.guard.is_empty()
                {
                    // Zero-open fast path: nothing is read from an unchanged file.
                    if old.damaged {
                        warnings.push("invalid_records".into());
                    }
                    continue;
                }
            }
            if super::private::safe(&path).is_err() {
                warnings.push("partial_scan".into());
                continue;
            }
            let old = known.get(&tag).filter(|old| {
                old.offset <= meta.len()
                    && !old.guard.is_empty()
                    && cursor_guard(&path, old.offset).ok().as_ref() == Some(&old.guard)
            });
            let (start_offset, initial_effort, inherited_damage) = match (old, mtime) {
                (Some(old), Some(mtime))
                    if old.parser_version >= USAGE_PARSER_VERSION
                        && (meta.len() > old.size
                            || (meta.len() == old.size && mtime == old.mtime)) =>
                {
                    let offset = old.offset.min(old.size);
                    let effort = if old.parser_version >= USAGE_PARSER_VERSION {
                        clean_effort_str(&old.effort)
                    } else if offset > 0 {
                        recover_prefix_effort(&path, offset)
                    } else {
                        String::new()
                    };
                    if old.damaged {
                        warnings.push("invalid_records".into());
                    }
                    (offset, effort, old.damaged)
                }
                _ => (0, String::new(), false),
            };
            if let Some(outcome) = parse_file_core(
                &path,
                &tag,
                events,
                warnings,
                start_offset,
                &initial_effort,
                source_kind,
                fork.weak_cutoff_sec,
            ) {
                // Read failures retry from the old cursor. Invalid or oversized terminated
                // lines are permanent in an append-only log, so their cursor is cached with a
                // damage flag instead of re-parsing the whole file on every scan.
                if !outcome.io_complete {
                    continue;
                }
                match cursor_guard(&path, outcome.offset) {
                    Ok(guard) => cache.push(CursorUpdate {
                        key: tag,
                        size: outcome.size,
                        mtime: outcome.mtime,
                        offset: outcome.offset,
                        guard,
                        effort: outcome.last_effort,
                        parser_version: USAGE_PARSER_VERSION,
                        damaged: inherited_damage || outcome.damaged,
                    }),
                    Err(_) => warnings.push("partial_scan".into()),
                }
            }
        }
    }
}

/// Incrementally ingest `~/.claude/projects` and non-drifted `cli-slots/<record_id>/projects`
/// into the ledger. Shared by the statistics page, request logs, HUD tick and pre-switch collection;
/// aggregation is left to the caller.
fn ingest_projects(
    conn: &Connection,
    vault: &Path,
    home: &Path,
    clock: u64,
    warnings: &mut Vec<String>,
) {
    ensure_tracking_start(conn, vault, home);
    attribution::observe(conn, vault, home, clock);
    mark_external_gap(conn, vault, home);
    let known = load_cursors(conn);
    let fork = ForkIgnore::load(vault, clock);
    let mut events = HashMap::new();
    let mut cache = Vec::new();
    let projects = home.join(".claude").join("projects");
    if let Ok(meta) = fs::symlink_metadata(&projects) {
        if meta.is_dir() && !crate::cleaner::linked(&meta) && private::safe(&projects).is_ok() {
            scan_dir_with(
                &projects,
                0,
                &mut events,
                warnings,
                &mut cache,
                &known,
                "main",
                &fork,
            );
        }
    }
    attribution::observe(conn, vault, home, clock);
    mark_external_gap(conn, vault, home);
    let boundaries = load_boundaries(conn);
    if persist_scan(conn, events, boundaries.as_slice(), &cache).is_err() {
        warnings.push("partial_scan".into());
    }
    ingest_live_slots(conn, vault, &known, &fork, warnings);
}

fn ingest_live_slots(
    conn: &Connection,
    vault: &Path,
    known: &HashMap<String, FileCursor>,
    fork: &ForkIgnore,
    warnings: &mut Vec<String>,
) {
    let Some(slots_root) = vault.parent().map(|app_dir| app_dir.join("cli-slots")) else {
        return;
    };
    let Ok(root_meta) = fs::symlink_metadata(&slots_root) else {
        return;
    };
    if !root_meta.is_dir() || crate::cleaner::linked(&root_meta) || private::safe(&slots_root).is_err() {
        return;
    }
    let Ok(entries) = fs::read_dir(&slots_root) else {
        return;
    };
    let Ok(id_db) = identity_db_readonly(vault) else {
        return;
    };
    let mut owner_by_record = HashMap::new();
    if let Ok(mut stmt) = id_db.prepare(
        "SELECT id, account_key FROM identities WHERE empty=0 AND account_key IS NOT NULL AND account_key!=''",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            owner_by_record.extend(rows.flatten());
        }
    }
    if owner_by_record.is_empty() {
        return;
    }
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str() else {
            continue;
        };
        if !super::valid_id(id) {
            continue;
        }
        let Some(acct_key) = owner_by_record.get(id) else {
            continue;
        };
        let slot_dir = entry.path();
        let Ok(slot_meta) = fs::symlink_metadata(&slot_dir) else {
            continue;
        };
        if !slot_meta.is_dir()
            || crate::cleaner::linked(&slot_meta)
            || private::safe(&slot_dir).is_err()
            || slot_dir.join(".slot-drifted").exists()
        {
            continue;
        }
        let slot_projects = slot_dir.join("projects");
        let Ok(proj_meta) = fs::symlink_metadata(&slot_projects) else {
            continue;
        };
        if !proj_meta.is_dir()
            || crate::cleaner::linked(&proj_meta)
            || private::safe(&slot_projects).is_err()
        {
            continue;
        }
        let mut slot_events = HashMap::new();
        let mut slot_cache = Vec::new();
        scan_dir_with(
            &slot_projects,
            0,
            &mut slot_events,
            warnings,
            &mut slot_cache,
            known,
            "slot",
            fork,
        );
        if slot_events.is_empty() && slot_cache.is_empty() {
            continue;
        }
        if persist_scan_with_resolver(conn, slot_events, &slot_cache, false, |_, _| {
            Some(acct_key.clone())
        })
        .is_err()
        {
            warnings.push("partial_scan".into());
        }
    }
}

/// Ledger paths whose schema/migrations/ACL were completed by this process. Later opens
/// skip the repeated DDL, `PRAGMA table_info` probes and DACL rewrite (still re-validating
/// that the file is a private, owned, non-link file).
static LEDGER_READY: std::sync::Mutex<Option<HashSet<std::path::PathBuf>>> =
    std::sync::Mutex::new(None);

pub(super) fn open_ledger(path: &Path) -> Result<Connection, String> {
    let ready = path.exists()
        && LEDGER_READY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|set| set.contains(path));
    if ready {
        private::parents(path.parent().ok_or("usage ledger path invalid")?)?;
        private::safe(path)?;
        let conn = Connection::open(path).map_err(|_| "usage ledger cannot be opened")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| "usage ledger busy")?;
        conn.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")
            .map_err(|_| "usage ledger schema unavailable")?;
        attribution::freeze_legacy_fallback(&conn)?;
        return Ok(conn);
    }
    let conn = open_ledger_full(path)?;
    LEDGER_READY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashSet::new)
        .insert(path.to_path_buf());
    Ok(conn)
}

fn open_ledger_full(path: &Path) -> Result<Connection, String> {
    private::directory(path.parent().ok_or("usage ledger path invalid")?)?;
    if !path.exists() {
        private::create(path)
            .map_err(|_| "usage ledger cannot be created")?
            .sync_all()
            .map_err(|_| "usage ledger cannot be synced")?;
    }
    private::protect(path)?;
    let conn = Connection::open(path).map_err(|_| "usage ledger cannot be opened")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "usage ledger busy")?;
    conn.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS events(event_key TEXT PRIMARY KEY,message_key TEXT,ts INTEGER NOT NULL,model TEXT NOT NULL,effort TEXT NOT NULL DEFAULT '',input INTEGER NOT NULL,output INTEGER NOT NULL,creation INTEGER NOT NULL,cache_read INTEGER NOT NULL,reasoning INTEGER,account_key TEXT,weak INTEGER NOT NULL,sidechain INTEGER NOT NULL DEFAULT 0); CREATE TABLE IF NOT EXISTS files(file_key TEXT PRIMARY KEY,size INTEGER NOT NULL,mtime INTEGER NOT NULL,offset INTEGER NOT NULL DEFAULT 0,guard TEXT NOT NULL DEFAULT '',effort TEXT NOT NULL DEFAULT '',parser_version INTEGER NOT NULL DEFAULT 0); CREATE TABLE IF NOT EXISTS boundaries(ts INTEGER NOT NULL,account_key TEXT); CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);").map_err(|_| "usage ledger schema unavailable")?;
    let has_offset: bool = conn
        .prepare("PRAGMA table_info(files)")
        .ok()
        .and_then(|mut q| {
            q.query_map([], |r| r.get::<_, String>(1))
                .ok()
                .map(|rows| rows.flatten().any(|n| n == "offset"))
        })
        .unwrap_or(false);
    if !has_offset {
        conn.execute(
            "ALTER TABLE files ADD COLUMN offset INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
        // Previous cache rows were only committed after a complete-file parse.
        conn.execute("UPDATE files SET offset=size", [])
            .map_err(|_| "usage ledger migration failed")?;
    }
    let has_guard: bool = conn
        .prepare("PRAGMA table_info(files)")
        .and_then(|mut q| {
            let rows = q.query_map([], |r| r.get::<_, String>(1))?;
            Ok(rows.flatten().any(|name| name == "guard"))
        })
        .map_err(|_| "usage ledger schema unavailable")?;
    if !has_guard {
        // Revalidate old cached files once; existing event ownership is unchanged.
        conn.execute(
            "ALTER TABLE files ADD COLUMN guard TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    let (has_file_effort, has_parser_version): (bool, bool) = conn
        .prepare("PRAGMA table_info(files)")
        .and_then(|mut q| {
            let rows = q.query_map([], |r| r.get::<_, String>(1))?;
            let mut effort = false;
            let mut version = false;
            for col in rows.flatten() {
                if col == "effort" {
                    effort = true;
                }
                if col == "parser_version" {
                    version = true;
                }
            }
            Ok((effort, version))
        })
        .map_err(|_| "usage ledger schema unavailable")?;
    if !has_file_effort {
        conn.execute(
            "ALTER TABLE files ADD COLUMN effort TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    if !has_parser_version {
        conn.execute(
            "ALTER TABLE files ADD COLUMN parser_version INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    let has_damaged: bool = conn
        .prepare("PRAGMA table_info(files)")
        .and_then(|mut q| {
            let rows = q.query_map([], |r| r.get::<_, String>(1))?;
            Ok(rows.flatten().any(|name| name == "damaged"))
        })
        .map_err(|_| "usage ledger schema unavailable")?;
    if !has_damaged {
        // Cursors that previously could not be cached because of a permanent invalid line
        // are simply absent; they are cached with this flag on the next scan.
        conn.execute(
            "ALTER TABLE files ADD COLUMN damaged INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    let event_cols: HashSet<String> = conn
        .prepare("PRAGMA table_info(events)")
        .and_then(|mut q| {
            let rows = q.query_map([], |r| r.get::<_, String>(1))?;
            Ok(rows.flatten().collect())
        })
        .map_err(|_| "usage ledger schema unavailable")?;
    if !event_cols.contains("message_key") {
        conn.execute("ALTER TABLE events ADD COLUMN message_key TEXT", [])
            .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("sidechain") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN sidechain INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("effort") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN effort TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
        conn.execute("UPDATE files SET guard=''", [])
            .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("ts_ms") {
        conn.execute("ALTER TABLE events ADD COLUMN ts_ms INTEGER", [])
            .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("duration_ms") {
        conn.execute("ALTER TABLE events ADD COLUMN duration_ms INTEGER", [])
            .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("stop_reason") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN stop_reason TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("tool_count") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN tool_count INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("speed") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN speed TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    if !event_cols.contains("source_kind") {
        conn.execute(
            "ALTER TABLE events ADD COLUMN source_kind TEXT NOT NULL DEFAULT 'main'",
            [],
        )
        .map_err(|_| "usage ledger migration failed")?;
    }
    conn.execute_batch("CREATE INDEX IF NOT EXISTS events_timestamp ON events(ts); CREATE INDEX IF NOT EXISTS events_message ON events(message_key,sidechain); CREATE INDEX IF NOT EXISTS events_account ON events(account_key); CREATE INDEX IF NOT EXISTS events_ts_desc ON events(ts DESC, ts_ms DESC); CREATE INDEX IF NOT EXISTS events_model_ts ON events(model, ts DESC);")
        .map_err(|_| "usage ledger index unavailable")?;
    let repaired_v5: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM meta WHERE key='duration_outlier_repaired_v5')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !repaired_v5 {
        // Clear physically impossible legacy duration_ms (>2000 tok/s caused by interleaved
        // multi-tool chunks exceeding the old 10min cap) so parser v5 repopulates true latency.
        let _ = conn.execute(
            "UPDATE events SET duration_ms=NULL WHERE duration_ms IS NOT NULL AND (duration_ms <= 0 OR (output > 0 AND (CAST(output AS REAL) * 1000.0 / CAST(duration_ms AS REAL)) > 2000.0))",
            [],
        );
        let _ = conn.execute(
            "INSERT OR IGNORE INTO meta(key,value) VALUES('duration_outlier_repaired_v5','1')",
            [],
        );
    }
    attribution::migrate(&conn)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS events_session_ts ON events(session_key, ts DESC);",
    )
    .map_err(|_| "usage ledger index unavailable")?;
    Ok(conn)
}

fn ensure_tracking_start(conn: &Connection, vault: &Path, home: &Path) {
    let has: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='tracking_since'",
            [],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    if has.is_some() {
        return;
    }
    // A legacy lower bound is trusted only when the persisted active slot matches the live HMAC account.
    let db = match identity_db_readonly(vault) {
        Ok(v) => v,
        Err(_) => return,
    };
    let active: String = match db.query_row("SELECT value FROM state WHERE key='active'", [], |r| {
        r.get(0)
    }) {
        Ok(v) => v,
        Err(_) => return,
    };
    let account = match live_account_key(vault, home) {
        Some(v) => v,
        None => return,
    };
    let owner: Option<String> = db
        .query_row(
            "SELECT id FROM identities WHERE account_key=?1 AND empty=0",
            [&account],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    if owner.as_deref() != Some(active.as_str()) {
        return;
    }
    let since = db
        .query_row(
            "SELECT value FROM state WHERE key='active_since'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or_else(now);
    let _ = conn.execute(
        "INSERT OR IGNORE INTO meta(key,value) VALUES('tracking_since',?1)",
        [since.to_string()],
    );
    let _ = conn.execute(
        "INSERT INTO boundaries(ts,account_key) VALUES(?1,?2)",
        params![since as i64, account],
    );
}

fn identity_db_readonly(vault: &Path) -> Result<Connection, String> {
    let path = vault.join("identities.sqlite");
    private::parents(vault)?;
    private::safe(&path)?;
    let conn = Connection::open_with_flags(
        &path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| String::from("identity index unavailable"))?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(2500));
    Ok(conn)
}
pub(crate) fn live_account_key(vault: &Path, home: &Path) -> Option<String> {
    let key_path = vault.join("key.bin");
    private::parents(vault).ok()?;
    if private::safe(&key_path).is_err() {
        return None;
    }
    let mut key = zeroize::Zeroizing::new(Vec::with_capacity(33));
    File::open(key_path)
        .ok()?
        .take(33)
        .read_to_end(&mut key)
        .ok()?;
    if key.len() != 32 {
        return None;
    }
    catalog::live_key(home, &key).ok().flatten()
}
pub(super) fn mark_external_gap(conn: &Connection, vault: &Path, home: &Path) {
    let latest: Option<(u64, Option<String>)> = conn
        .query_row(
            "SELECT ts,account_key FROM boundaries ORDER BY ts DESC,rowid DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)?.max(0) as u64, r.get(1)?)),
        )
        .optional()
        .ok()
        .flatten();
    let Some((latest_at, Some(previous))) = latest else {
        return;
    };
    let identity_db = if vault.join("identities.sqlite").exists() {
        let Ok(db) = identity_db_readonly(vault) else {
            return;
        };
        Some(db)
    } else {
        None
    };
    let active = if let Some(db) = identity_db.as_ref() {
        let Ok(active_row) = db
            .query_row("SELECT value FROM state WHERE key='active'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()
        else {
            return;
        };
        active_row
    } else {
        None
    };
    // Only record an unattributed gap boundary when we positively observe a different live
    // account key. Transient read errors (`None`) must never poison `boundaries` with NULL.
    let Some(actual_key) = live_account_key(vault, home) else {
        return;
    };
    if actual_key == previous {
        return;
    }
    let valid = if let (Some(id), Some(db)) = (active.as_ref(), identity_db.as_ref()) {
        let Ok(found_row) = db
            .query_row(
                "SELECT id FROM identities WHERE account_key=?1 AND empty=0",
                [&actual_key],
                |r| r.get::<_, String>(0),
            )
            .optional()
        else {
            return;
        };
        found_row
            .filter(|found| found == id)
            .map(|_| actual_key.clone())
    } else {
        return;
    };
    if valid.as_deref() == Some(previous.as_str()) {
        return;
    }
    let cutoff = effective_last_scan(conn)
        .or_else(|| {
            conn.query_row(
                "SELECT value FROM meta WHERE key='tracking_since'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u64>().ok())
        })
        .unwrap_or_else(now);
    let _ = conn.execute(
        "INSERT INTO boundaries(ts,account_key) VALUES(?1,NULL)",
        params![cutoff.max(latest_at) as i64],
    );
}

pub(super) fn persist_scan(
    conn: &Connection,
    events: HashMap<String, Event>,
    boundaries: &[(u64, Option<String>)],
    cache: &[CursorUpdate],
) -> Result<(), String> {
    let mut bounds = boundaries.to_vec();
    bounds.sort_by_key(|b| b.0);
    persist_scan_with_resolver(conn, events, cache, true, |tx, e| {
        // Last boundary at or before the event (same as a reverse linear search).
        let index = bounds.partition_point(|(ts, _)| *ts <= e.ts);
        let mut owner = index
            .checked_sub(1)
            .and_then(|i| bounds[i].1.clone());
        if owner.is_none() {
            owner = attribution::session_owner(tx, e);
        }
        owner
    })
}

fn persist_scan_with_resolver(
    conn: &Connection,
    events: HashMap<String, Event>,
    cache: &[CursorUpdate],
    update_last_scan: bool,
    mut resolve_owner: impl FnMut(&Connection, &Event) -> Option<String>,
) -> Result<(), String> {
    let scanned_at = now();
    if events.is_empty() && cache.is_empty() {
        // Nothing new: avoid a durable (fsync) commit on every HUD tick or page refresh.
        // The in-process marker keeps gap cutoffs exact; the durable value is refreshed
        // at a bounded cadence so a restart only ever moves the cutoff earlier.
        if update_last_scan {
            remember_scan(conn, scanned_at);
            let stale = persisted_last_scan(conn)
                .is_none_or(|at| scanned_at.saturating_sub(at) >= LAST_SCAN_PERSIST_SECS);
            if stale {
                conn.execute("INSERT INTO meta(key,value) VALUES('last_scan',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[scanned_at.to_string()]).map_err(|_|"usage scan timestamp write failed")?;
            }
        }
        return Ok(());
    }
    let tx = conn
        .unchecked_transaction()
        .map_err(|_| "usage ledger write failed")?;
    let mut sorted: Vec<_> = events.into_values().collect();
    sorted.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.event_key.cmp(&b.event_key)));
    for mut e in sorted {
        e.account = resolve_owner(&tx, &e);
        if let Some(message_key) = e.message_key.as_ref() {
            let parent_exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM events WHERE message_key=?1 AND sidechain=0)",
                    [message_key],
                    |r| r.get(0),
                )
                .map_err(|_| "usage event lookup failed")?;
            if e.sidechain && parent_exists {
                continue;
            }
            if !e.sidechain {
                tx.execute(
                    "DELETE FROM events WHERE message_key=?1 AND sidechain=1",
                    [message_key],
                )
                .map_err(|_| "usage replay cleanup failed")?;
            }
        }
        let src_kind = if e.source_kind.is_empty() {
            "main"
        } else {
            e.source_kind.as_str()
        };
        tx.execute("INSERT INTO events(event_key,message_key,session_key,ts,ts_ms,duration_ms,model,effort,stop_reason,tool_count,speed,source_kind,input,output,creation,cache_read,reasoning,account_key,weak,sidechain) VALUES(?1,?2,?14,?3,?15,?16,?4,?5,?17,?18,?19,?20,?6,?7,?8,?9,?10,?11,?12,?13) ON CONFLICT(event_key) DO UPDATE SET ts=MAX(events.ts,excluded.ts),ts_ms=CASE WHEN events.ts_ms IS NULL THEN excluded.ts_ms WHEN excluded.ts_ms IS NULL THEN events.ts_ms ELSE MAX(events.ts_ms,excluded.ts_ms) END,duration_ms=CASE WHEN events.duration_ms IS NULL THEN excluded.duration_ms WHEN excluded.duration_ms IS NULL THEN events.duration_ms ELSE MAX(events.duration_ms,excluded.duration_ms) END,session_key=COALESCE(events.session_key,excluded.session_key),input=MAX(events.input,excluded.input),output=MAX(events.output,excluded.output),creation=MAX(events.creation,excluded.creation),cache_read=MAX(events.cache_read,excluded.cache_read),reasoning=CASE WHEN events.reasoning IS NULL THEN excluded.reasoning WHEN excluded.reasoning IS NULL THEN events.reasoning ELSE MAX(events.reasoning,excluded.reasoning) END,model=CASE WHEN events.model='unknown' THEN excluded.model ELSE events.model END,effort=CASE WHEN excluded.effort!='' THEN excluded.effort ELSE events.effort END,stop_reason=CASE WHEN excluded.stop_reason!='' THEN excluded.stop_reason ELSE events.stop_reason END,tool_count=MAX(events.tool_count,excluded.tool_count),speed=CASE WHEN excluded.speed!='' THEN excluded.speed ELSE events.speed END,source_kind=CASE WHEN excluded.source_kind!='main' THEN excluded.source_kind ELSE events.source_kind END,weak=MIN(events.weak,excluded.weak)",params![e.event_key,e.message_key,e.ts as i64,e.model,e.effort,e.counts.input as i64,e.counts.output as i64,e.counts.creation as i64,e.counts.read as i64,e.counts.reasoning.map(|x|x as i64),e.account,e.weak as i64,e.sidechain as i64,e.session_key,e.ts_ms.map(|x|x as i64),e.duration_ms.map(|x|x as i64),e.stop_reason,e.tool_count as i64,e.speed,src_kind]).map_err(|_|"usage event write failed")?;
    }
    for update in cache {
        tx.execute(
            "INSERT INTO files(file_key,size,mtime,offset,guard,effort,parser_version,damaged) VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(file_key) DO UPDATE SET size=excluded.size,mtime=excluded.mtime,offset=excluded.offset,guard=excluded.guard,effort=excluded.effort,parser_version=excluded.parser_version,damaged=excluded.damaged",
            params![
                update.key,
                update.size as i64,
                update.mtime as i64,
                update.offset as i64,
                update.guard,
                update.effort,
                update.parser_version,
                update.damaged as i64,
            ],
        )
        .map_err(|_| "usage cache write failed")?;
    }
    if update_last_scan {
        tx.execute("INSERT INTO meta(key,value) VALUES('last_scan',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[scanned_at.to_string()]).map_err(|_|"usage scan timestamp write failed")?;
    }
    tx.commit().map_err(|_| "usage ledger commit failed")?;
    if update_last_scan {
        remember_scan(conn, scanned_at);
    }
    Ok(())
}

fn offset_start(period: &str, now_sec: u64, offset: i32) -> Result<Option<u64>, String> {
    if !(-840..=840).contains(&offset) {
        return Err("offset_minutes must be within ±840".into());
    }
    if period == "all" {
        return Ok(None);
    }
    let local_now = (now_sec as i64).saturating_add((offset as i64) * 60);
    let day = local_now.div_euclid(86400);
    let days = match period {
        "today" => 0,
        "yesterday" => 1,
        "week" => 6,
        "month" => 29,
        _ => return Err("period must be all/today/yesterday/week/month".into()),
    };
    Ok(Some(
        ((day - days) * 86400 - offset as i64 * 60).max(0) as u64
    ))
}

fn offset_end(period: &str, now_sec: u64, offset: i32) -> Option<u64> {
    if period == "yesterday" {
        offset_start("today", now_sec, offset).ok().flatten()
    } else {
        None
    }
}

const INVALID_TIMEZONE: &str = "usage timezone is invalid";
const INVALID_TIME_RANGE: &str = "usage time range is invalid";

fn parse_timezone(timezone: Option<&str>) -> Result<Option<Tz>, String> {
    timezone
        .map(|name| name.parse::<Tz>().map_err(|_| INVALID_TIMEZONE.into()))
        .transpose()
}

fn local_datetime(timezone: Tz, ts: u64) -> Result<DateTime<Tz>, String> {
    i64::try_from(ts)
        .ok()
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
        .map(|utc| utc.with_timezone(&timezone))
        .ok_or_else(|| INVALID_TIME_RANGE.into())
}

// Midnight can be ambiguous or absent in IANA history. Choose the earliest
// occurrence, or the first valid instant of the civil day after a midnight gap.
// A wholly skipped date shares the next date's boundary and still has a zero row.
fn local_midnight(timezone: Tz, date: NaiveDate) -> Result<u64, String> {
    let midnight = date.and_hms_opt(0, 0, 0).ok_or(INVALID_TIME_RANGE)?;
    timezone
        .from_local_datetime(&midnight)
        .earliest()
        .or_else(|| GapInfo::new(&midnight, &timezone).and_then(|gap| gap.end))
        .map(|value| value.timestamp().max(0) as u64)
        .ok_or_else(|| INVALID_TIME_RANGE.into())
}

fn named_start(period: &str, clock: u64, timezone: Tz) -> Result<Option<u64>, String> {
    let days = match period {
        "all" => return Ok(None),
        "today" => 0,
        "yesterday" => 1,
        "week" => 6,
        "month" => 29,
        _ => return Err("period must be all/today/yesterday/week/month".into()),
    };
    let date = local_datetime(timezone, clock)?
        .date_naive()
        .checked_sub_days(Days::new(days))
        .ok_or(INVALID_TIME_RANGE)?;
    local_midnight(timezone, date).map(Some)
}

fn named_end(period: &str, clock: u64, timezone: Tz) -> Result<Option<u64>, String> {
    if period == "yesterday" {
        named_start("today", clock, timezone)
    } else {
        Ok(None)
    }
}

fn named_hour_slots(timezone: Tz, clock: u64, yesterday: bool) -> Result<Vec<UsageDaily>, String> {
    let mut date = local_datetime(timezone, clock)?.date_naive();
    if yesterday {
        date = date.pred_opt().ok_or(INVALID_TIME_RANGE)?;
    }
    let start = local_midnight(timezone, date)?;
    let end = local_midnight(timezone, date.succ_opt().ok_or(INVALID_TIME_RANGE)?)?;
    let mut boundaries = vec![start, end];
    for hour in 0..24 {
        let local = date.and_hms_opt(hour, 0, 0).ok_or(INVALID_TIME_RANGE)?;
        match timezone.from_local_datetime(&local) {
            LocalResult::Single(value) => boundaries.push(value.timestamp().max(0) as u64),
            LocalResult::Ambiguous(first, second) => {
                boundaries.push(first.timestamp().max(0) as u64);
                boundaries.push(second.timestamp().max(0) as u64);
            }
            LocalResult::None => {}
        }
    }
    // Include offset changes that occur between wall-hour boundaries (e.g.
    // Lord Howe's thirty-minute rollback). Read offsets from the IANA database;
    // locate the exact transition second rather than rounding the interval.
    let offset = |ts| {
        local_datetime(timezone, ts).map(|value| {
            value
                .naive_local()
                .signed_duration_since(value.naive_utc())
                .num_seconds()
        })
    };
    let mut previous = start;
    let mut previous_offset = offset(start)?;
    while previous < end {
        let next = previous.saturating_add(60).min(end);
        let next_offset = offset(next)?;
        if next_offset != previous_offset {
            let (mut left, mut right) = (previous, next);
            while right - left > 1 {
                let mid = left + (right - left) / 2;
                if offset(mid)? == previous_offset {
                    left = mid;
                } else {
                    right = mid;
                }
            }
            boundaries.push(right);
        }
        previous = next;
        previous_offset = next_offset;
    }
    boundaries.retain(|boundary| *boundary >= start && *boundary <= end);
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .map(|interval| {
            Ok(UsageDaily {
                day: local_datetime(timezone, interval[0])?
                    .format("%Y-%m-%dT%H:%M%:z")
                    .to_string(),
                start_at: Some(interval[0]),
                end_at: Some(interval[1]),
                totals: UsageTotals::default(),
            })
        })
        .collect()
}
pub(super) fn day_label(ts: u64, offset: i32) -> String {
    let z = (ts as i64 + offset as i64 * 60).div_euclid(86400) + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}
fn hour_label(ts: u64, offset: i32) -> String {
    let local = (ts as i64).saturating_add(offset as i64 * 60);
    format!(
        "{}T{:02}:00",
        day_label(ts, offset),
        local.div_euclid(3600).rem_euclid(24)
    )
}
pub(super) fn bucket_span(
    period: &str,
    now_sec: u64,
    offset: i32,
    earliest: Option<i64>,
) -> (i64, i64) {
    let local = (now_sec as i64).saturating_add(offset as i64 * 60);
    let day = local.div_euclid(86400);
    match period {
        "today" => (day * 24, local.div_euclid(3600)),
        "yesterday" => ((day - 1) * 24, day * 24 - 1),
        "week" => (day - 6, day),
        "month" => (day - 29, day),
        _ => (earliest.unwrap_or(day), day),
    }
}
fn add_row(
    out: &mut UsageTotals,
    input: i64,
    output: i64,
    creation: i64,
    read: i64,
    reasoning: Option<i64>,
) {
    Counts {
        input: input.max(0) as u64,
        output: output.max(0) as u64,
        creation: creation.max(0) as u64,
        read: read.max(0) as u64,
        reasoning: reasoning.map(|x| x.max(0) as u64),
    }
    .add_to(out);
}

pub(crate) struct MonitorUsage {
    pub account_key: String,
    pub totals: UsageTotals,
    pub recent_tokens: u64,
    pub latest_model: Option<String>,
    pub latest_at: Option<u64>,
    pub revision: String,
}

pub(crate) fn monitor_usage(
    vault: &Path,
    home: &Path,
    clock: u64,
) -> Result<Option<MonitorUsage>, String> {
    let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(owner) = live_account_key(vault, home) else {
        return Ok(None);
    };
    let conn = open_ledger(&vault.join("usage.sqlite"))?;
    let observed = attribution::observe(&conn, vault, home, clock);
    if observed.as_deref() != Some(owner.as_str()) {
        return Ok(None);
    }
    let scanned = effective_last_scan(&conn).unwrap_or(0);
    if monitor_scan_due(clock, scanned) {
        // Same complete-line cursors as the statistics page, but ingestion only: the HUD
        // never pays for a full-history aggregation or identity catalog join.
        let mut warnings = Vec::new();
        ingest_projects(&conn, vault, home, clock, &mut warnings);
        let _ = conn.execute(
            "INSERT OR IGNORE INTO meta(key,value) VALUES('tracking_since',?1)",
            [now().to_string()],
        );
        if live_account_key(vault, home).as_deref() != Some(owner.as_str()) {
            return Ok(None);
        }
    }
    let mut totals = UsageTotals::default();
    let mut recent_tokens = 0u64;
    let mut latest_model = None;
    let mut latest_at = None;
    let mut sessions = HashSet::new();
    let mut complete = true;
    let mut query = conn.prepare("SELECT ts,model,input,output,creation,cache_read,reasoning,session_key FROM events WHERE account_key=?1 AND ts>=?2 AND ts<=?3 ORDER BY ts,event_key").map_err(|_| "usage ledger unavailable")?;
    let rows = query
        .query_map(
            params![owner, clock.saturating_sub(5 * 3600) as i64, clock as i64],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?.max(0) as u64,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .map_err(|_| "usage ledger unavailable")?;
    for row in rows {
        let (ts, model, i, o, c, r, reason, session) =
            row.map_err(|_| "usage ledger unavailable")?;
        add_row(&mut totals, i, o, c, r, reason);
        if ts >= clock.saturating_sub(600) {
            recent_tokens = recent_tokens
                .saturating_add(i.max(0) as u64)
                .saturating_add(o.max(0) as u64)
                .saturating_add(c.max(0) as u64)
                .saturating_add(r.max(0) as u64);
        }
        if let Some(session) = session {
            sessions.insert(session);
        } else {
            complete = false;
        }
        latest_at = Some(ts);
        if !model.is_empty() && model != "unknown" {
            latest_model = Some(model);
        }
    }
    totals.sessions = complete.then_some(sessions.len() as u64);
    let revision = hex_hash(
        format!(
            "{owner}\0{}\0{}\0{}\0{}\0{}\0{latest_at:?}\0{latest_model:?}",
            totals.input_tokens,
            totals.output_tokens,
            totals.cache_creation_tokens,
            totals.cache_read_tokens,
            totals.requests
        )
        .as_bytes(),
    );
    Ok(Some(MonitorUsage {
        account_key: owner,
        totals,
        recent_tokens,
        latest_model,
        latest_at,
        revision,
    }))
}

pub(crate) fn collect_before_switch(vault: &Path, home: &Path, _account_key: Option<&str>) {
    let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let projects = home.join(".claude").join("projects");
    let Ok(meta) = fs::symlink_metadata(&projects) else {
        return;
    };
    if !meta.is_dir() || private::safe(&projects).is_err() {
        return;
    }
    let ledger_path = vault.join("usage.sqlite");
    let Ok(conn) = open_ledger(&ledger_path) else {
        return;
    };
    let mut warnings = Vec::new();
    ingest_projects(&conn, vault, home, now(), &mut warnings);
}

pub(crate) fn collect_slot_usage(vault: &Path, slot_dir: &Path, account_key: &str) -> usize {
    if account_key.is_empty() {
        return 0;
    }
    let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let projects = slot_dir.join("projects");
    let Ok(meta) = fs::symlink_metadata(&projects) else {
        return 0;
    };
    if !meta.is_dir() || crate::cleaner::linked(&meta) || private::safe(&projects).is_err() {
        return 0;
    }
    let ledger_path = vault.join("usage.sqlite");
    let Ok(conn) = open_ledger(&ledger_path) else {
        return 0;
    };
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    let mut cache = Vec::new();
    let known = load_cursors(&conn);
    let fork = ForkIgnore::load(vault, now());
    scan_dir_with(
        &projects,
        0,
        &mut events,
        &mut warnings,
        &mut cache,
        &known,
        "slot",
        &fork,
    );
    let event_count = events.len();
    if persist_scan_with_resolver(&conn, events, &cache, false, |_, _| {
        Some(account_key.to_string())
    })
    .is_ok()
    {
        event_count
    } else {
        0
    }
}

pub(crate) fn commit_switch_boundary(vault: &Path, home: &Path, account_key: Option<&str>) {
    let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(conn) = open_ledger(&vault.join("usage.sqlite")) else {
        return;
    };
    ensure_tracking_start(&conn, vault, home);
    let verified = account_key
        .filter(|requested| live_account_key(vault, home).as_deref() == Some(*requested))
        .and_then(|requested| {
            let db = identity_db_readonly(vault).ok()?;
            let active = db
                .query_row("SELECT value FROM state WHERE key='active'", [], |r| {
                    r.get::<_, String>(0)
                })
                .optional()
                .ok()
                .flatten()?;
            let owner = db
                .query_row(
                    "SELECT account_key FROM identities WHERE id=?1 AND empty=0",
                    [active],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()
                .ok()
                .flatten()?;
            (owner.as_deref() == Some(requested)).then_some(requested)
        });
    // JSONL timestamps have second precision. Leave the switching second unknown so a
    // request written on either side of the filesystem commit cannot be assigned wrongly.
    let boundary = now();
    if verified.is_some() {
        let _ = conn.execute("DELETE FROM meta WHERE key='pending_empty_login'", []);
    }
    let latest: Option<Option<String>> = conn
        .query_row(
            "SELECT account_key FROM boundaries ORDER BY ts DESC,rowid DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    let committed: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='committed_account_window'",
            [],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    if verified.is_some()
        && latest.as_ref().and_then(|v| v.as_deref()) == verified
        && committed.as_deref() == verified
    {
        return;
    }
    let _ = conn.execute(
        "INSERT INTO boundaries(ts,account_key) VALUES(?1,NULL)",
        params![boundary as i64],
    );
    if let Some(account) = verified {
        let _ = conn.execute(
            "INSERT INTO boundaries(ts,account_key) VALUES(?1,?2)",
            params![boundary.saturating_add(1) as i64, account],
        );
        let _ = conn.execute("INSERT INTO meta(key,value) VALUES('committed_account_window',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [account]);
    }
}

pub(crate) fn observe_current(vault: &Path, home: &Path) {
    // Identity reads must never queue behind a long usage scan. Every holder of the
    // usage lock that ingests logs observes the live login itself, so a busy lock can
    // safely skip this opportunistic observation; the next read repeats it.
    let _guard = match USAGE_LOCK.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    if let Ok(conn) = open_ledger(&vault.join("usage.sqlite")) {
        attribution::observe(&conn, vault, home, now());
        mark_external_gap(&conn, vault, home);
    }
}

pub(crate) fn commit_empty_login_boundary(vault: &Path, home: &Path) {
    commit_switch_boundary(vault, home, None);
    let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if live_account_key(vault, home).is_some() {
        return;
    }
    if let Ok(conn) = open_ledger(&vault.join("usage.sqlite")) {
        let _ = conn.execute("INSERT INTO meta(key,value) VALUES('pending_empty_login',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [now().to_string()]);
        let _ = conn.execute(
            "INSERT INTO live_windows(started_at,account_key,controlled) VALUES(?1,NULL,0)",
            [now() as i64],
        );
    }
}

#[tauri::command]
pub async fn usage_statistics_read(
    app: tauri::AppHandle,
    period: String,
    account_id: Option<String>,
    offset_minutes: i32,
    fallback_account_name: Option<String>,
    timezone: Option<String>,
) -> Result<UsageSnapshot, String> {
    parse_timezone(timezone.as_deref())?;
    if !(-840..=840).contains(&offset_minutes) {
        return Err("offset_minutes must be within ±840".into());
    }
    if !matches!(
        period.as_str(),
        "all" | "today" | "yesterday" | "week" | "month"
    ) {
        return Err("period must be all/today/yesterday/week/month".into());
    }
    if let Some(id) = account_id.as_deref() {
        if id != "unattributed" && !super::valid_id(id) {
            return Err("account_id is invalid".into());
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vault = app
            .path()
            .app_data_dir()
            .map_err(|_| "usage ledger unavailable")?
            .join("identity-vault");
        let home = crate::cleaner::identity::root()?;
        read_at_with_timezone_now(
            &vault,
            &home,
            &period,
            account_id.as_deref(),
            offset_minutes,
            fallback_account_name.as_deref(),
            timezone.as_deref(),
            now(),
        )
    })
    .await
    .map_err(|_| "usage statistics worker interrupted".to_string())?
}

#[allow(dead_code)]
#[tauri::command]
pub async fn usage_attribution_read(
    app: tauri::AppHandle,
) -> Result<UsageAttributionConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vault = app
            .path()
            .app_data_dir()
            .map_err(|_| "usage ledger unavailable")?
            .join("identity-vault");
        read_attribution_config(&vault)
    })
    .await
    .map_err(|_| "usage attribution worker interrupted".to_string())?
}

#[allow(dead_code)]
#[tauri::command]
pub async fn usage_attribution_set(
    app: tauri::AppHandle,
    account_id: String,
) -> Result<UsageAttributionConfig, String> {
    if !super::valid_id(&account_id) {
        return Err("account_id is invalid".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vault = app
            .path()
            .app_data_dir()
            .map_err(|_| "usage ledger unavailable")?
            .join("identity-vault");
        set_fallback_account_id(&vault, &account_id)
    })
    .await
    .map_err(|_| "usage attribution worker interrupted".to_string())?
}

#[allow(dead_code)]
#[tauri::command]
pub async fn usage_attribution_clear(
    app: tauri::AppHandle,
) -> Result<UsageAttributionConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vault = app
            .path()
            .app_data_dir()
            .map_err(|_| "usage ledger unavailable")?
            .join("identity-vault");
        clear_fallback_account_id(&vault)
    })
    .await
    .map_err(|_| "usage attribution worker interrupted".to_string())?
}

pub(crate) fn validate_account_id_exists(vault: &Path, id: &str) -> Result<String, String> {
    if !super::valid_id(id) {
        return Err("account_id is invalid".into());
    }
    let db = identity_db_readonly(vault)?;
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM identities WHERE id=?1 AND empty=0)",
            [id],
            |r| r.get(0),
        )
        .map_err(|_| "identity catalog query failed")?;
    if !exists {
        return Err("account_id does not exist in catalog".into());
    }
    Ok(id.to_string())
}

pub(crate) fn set_fallback_account_id(
    vault: &Path,
    account_id: &str,
) -> Result<UsageAttributionConfig, String> {
    let verified_id = validate_account_id_exists(vault, account_id)?;
    let ledger_path = vault.join("usage.sqlite");
    let conn = open_ledger(&ledger_path)?;
    attribution::fallback_before(&conn, true)?;
    conn.execute(
        "INSERT INTO meta(key,value) VALUES('fallback_account_id',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [&verified_id],
    )
    .map_err(|_| "usage attribution write failed")?;
    read_attribution_config(vault)
}

pub(crate) fn clear_fallback_account_id(vault: &Path) -> Result<UsageAttributionConfig, String> {
    let ledger_path = vault.join("usage.sqlite");
    let conn = open_ledger(&ledger_path)?;
    conn.execute("DELETE FROM meta WHERE key='fallback_account_id'", [])
        .map_err(|_| "usage attribution clear failed")?;
    read_attribution_config(vault)
}

fn count_unassigned_events(conn: &Connection, is_known: impl Fn(&str) -> bool) -> (u64, u64) {
    let mut unassigned_requests = 0u64;
    let mut unassigned_tokens = 0u64;
    if let Ok(mut q) = conn.prepare(
        "SELECT COALESCE(account_key,''), COUNT(*), COALESCE(SUM(input + output + creation + cache_read), 0) FROM events GROUP BY 1",
    ) {
        if let Ok(rows) = q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?.max(0) as u64,
                r.get::<_, i64>(2)?.max(0) as u64,
            ))
        }) {
            for (owner, count, tokens) in rows.flatten() {
                if owner.is_empty() || !is_known(&owner) {
                    unassigned_requests = unassigned_requests.saturating_add(count);
                    unassigned_tokens = unassigned_tokens.saturating_add(tokens);
                }
            }
        }
    }
    (unassigned_requests, unassigned_tokens)
}

fn build_usage_models(
    models: BTreeMap<String, UsageTotals>,
    mut model_efforts: BTreeMap<String, BTreeMap<String, UsageTotals>>,
) -> Vec<UsageModel> {
    models
        .into_iter()
        .map(|(model, totals)| {
            let mut efforts: Vec<UsageEffort> = model_efforts
                .remove(&model)
                .unwrap_or_default()
                .into_iter()
                .map(|(effort, totals)| UsageEffort { effort, totals })
                .collect();
            efforts.sort_by(|a, b| {
                b.totals
                    .total_tokens
                    .cmp(&a.totals.total_tokens)
                    .then_with(|| effort_rank(&a.effort).cmp(&effort_rank(&b.effort)))
                    .then_with(|| a.effort.cmp(&b.effort))
            });
            UsageModel {
                model,
                totals,
                efforts,
            }
        })
        .collect()
}

pub(crate) fn read_attribution_config(vault: &Path) -> Result<UsageAttributionConfig, String> {
    let ledger_path = vault.join("usage.sqlite");
    let conn = open_ledger(&ledger_path)?;
    let saved_fallback: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='fallback_account_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| "usage attribution unavailable")?;

    let db = identity_db_readonly(vault).ok();
    let fallback_account_name = if let (Some(id), Some(db)) = (saved_fallback.as_ref(), db.as_ref())
    {
        db.query_row(
            "SELECT name FROM identities WHERE id=?1 AND empty=0",
            [id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
    } else {
        None
    };

    let effective_fallback_id = if fallback_account_name.is_some() {
        saved_fallback
    } else {
        None
    };

    let mut known_keys = std::collections::HashSet::new();
    if let Some(db) = db.as_ref() {
        if let Ok(mut q) = db.prepare(
            "SELECT account_key FROM identities WHERE empty=0 AND account_key IS NOT NULL AND account_key != ''",
        ) {
            if let Ok(rows) = q.query_map([], |r| r.get::<_, String>(0)) {
                for k in rows.flatten() {
                    known_keys.insert(k);
                }
            }
        }
    }

    if let Ok(mut q) = conn.prepare("SELECT account_key FROM usage_identities") {
        if let Ok(rows) = q.query_map([], |r| r.get::<_, String>(0)) {
            known_keys.extend(rows.flatten());
        }
    }

    let (unassigned_requests, unassigned_tokens) =
        count_unassigned_events(&conn, |owner| known_keys.contains(owner));

    Ok(UsageAttributionConfig {
        fallback_account_id: effective_fallback_id,
        fallback_account_name,
        unassigned_requests,
        unassigned_tokens,
        fallback_before: attribution::fallback_before(&conn, false)?,
    })
}

#[cfg(test)]
pub(super) fn read_at(
    vault: &Path,
    home: &Path,
    period: &str,
    account_id: Option<&str>,
    offset: i32,
) -> Result<UsageSnapshot, String> {
    read_at_with_fallback(vault, home, period, account_id, offset, None)
}

#[cfg(test)]
pub(super) fn read_at_with_fallback(
    vault: &Path,
    home: &Path,
    period: &str,
    account_id: Option<&str>,
    offset: i32,
    fallback_name: Option<&str>,
) -> Result<UsageSnapshot, String> {
    read_at_with_timezone_now(
        vault,
        home,
        period,
        account_id,
        offset,
        fallback_name,
        None,
        now(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn read_at_with_timezone_now(
    vault: &Path,
    home: &Path,
    period: &str,
    account_id: Option<&str>,
    offset: i32,
    fallback_name: Option<&str>,
    timezone: Option<&str>,
    snapshot_now: u64,
) -> Result<UsageSnapshot, String> {
    let timezone = parse_timezone(timezone)?;
    // Validate before touching the ledger, including for offset-only callers.
    offset_start(period, snapshot_now, offset)?;
    let start = match timezone {
        Some(timezone) => named_start(period, snapshot_now, timezone)?,
        None => offset_start(period, snapshot_now, offset)?,
    };
    let end = match timezone {
        Some(timezone) => named_end(period, snapshot_now, timezone)?,
        None => offset_end(period, snapshot_now, offset),
    };
    let hourly = period == "today" || period == "yesterday";
    let mut hourly_slots = if hourly {
        timezone
            .map(|timezone| named_hour_slots(timezone, snapshot_now, period == "yesterday"))
            .transpose()?
    } else {
        None
    };
    let ledger_path = vault.join("usage.sqlite");
    let mut warnings = Vec::new();
    let conn = open_ledger(&ledger_path)?;
    ingest_projects(&conn, vault, home, snapshot_now, &mut warnings);
    // After ingestion, an unchanged ledger + identity catalog + live login within the same
    // minute yields the same aggregate; reuse it instead of re-reading the full history.
    let cache_key = snapshot_cache_key(
        vault,
        home,
        &ledger_path,
        period,
        account_id,
        offset,
        fallback_name,
        timezone.map(|tz| tz.name()),
        snapshot_now,
    );
    if let Some(mut cached) = cache_key.as_deref().and_then(cached_snapshot) {
        cached.generated_at = snapshot_now;
        return Ok(cached);
    }
    let snapshot = aggregate_snapshot(
        &conn,
        vault,
        home,
        period,
        account_id,
        offset,
        fallback_name,
        timezone,
        snapshot_now,
        start,
        end,
        hourly,
        hourly_slots.take(),
        warnings,
    )?;
    if let Some(key) = cache_key {
        // The key is re-derived after the write-free aggregation; tracking_since initialization
        // or any other write changes the ledger stamp and simply skips caching this round.
        let still = snapshot_cache_key(
            vault,
            home,
            &ledger_path,
            period,
            account_id,
            offset,
            fallback_name,
            timezone.map(|tz| tz.name()),
            snapshot_now,
        );
        if still.as_deref() == Some(key.as_str()) {
            store_snapshot(key, &snapshot);
        }
    }
    Ok(snapshot)
}

static SNAPSHOT_CACHE: std::sync::Mutex<Option<HashMap<String, UsageSnapshot>>> =
    std::sync::Mutex::new(None);
const SNAPSHOT_CACHE_ENTRIES: usize = 24;

fn file_stamp(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{}:{mtime}", meta.len()))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn snapshot_cache_key(
    vault: &Path,
    home: &Path,
    ledger: &Path,
    period: &str,
    account_id: Option<&str>,
    offset: i32,
    fallback_name: Option<&str>,
    timezone: Option<&str>,
    snapshot_now: u64,
) -> Option<String> {
    let ledger_stamp = file_stamp(ledger)?;
    let catalog_stamp =
        file_stamp(&vault.join("identities.sqlite")).unwrap_or_else(|| "none".into());
    let banned_stamp =
        file_stamp(&vault.join(super::banned::FILE_NAME)).unwrap_or_else(|| "none".into());
    // Account plan/quota projections and slot badges read these side files during aggregation.
    let side_stamp = snapshot_side_stamp(vault);
    let live = live_account_key(vault, home).unwrap_or_default();
    Some(hex_hash(
        format!(
            "{}\0{ledger_stamp}\0{catalog_stamp}\0{banned_stamp}\0{side_stamp}\0{live}\0{period}\0{}\0{offset}\0{}\0{}\0{}",
            ledger.to_string_lossy(),
            account_id.unwrap_or("*"),
            fallback_name.unwrap_or(""),
            timezone.unwrap_or(""),
            snapshot_now / 60
        )
        .as_bytes(),
    ))
}

/// Stamps of the non-ledger inputs consumed by `aggregate_snapshot`: `<app_data>/quota_ledger.json`
/// (`profile::read_ledger_root`), `<vault>/quota_web_metadata.json` (`online::read_metadata_root`),
/// `<vault>/manual_subscriptions.json` (`subscription::read_store`) and every
/// `<app_data>/cli-slots/<id>/.slot-lease.json` (stamp plus mtime freshness for `slot_active`).
fn snapshot_side_stamp(vault: &Path) -> String {
    let stamp = |path: &Path| file_stamp(path).unwrap_or_else(|| "none".into());
    let mut parts = vec![
        stamp(&vault.join("quota_web_metadata.json")),
        stamp(&vault.join(super::subscription::FILE_NAME)),
    ];
    let Some(app_data) = vault.parent() else {
        return parts.join("\0");
    };
    parts.push(stamp(&app_data.join("quota_ledger.json")));
    let slots_root = app_data.join("cli-slots");
    let mut leases: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&slots_root) {
        for entry in entries.flatten() {
            let Some(id) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !super::valid_id(&id) {
                continue;
            }
            let slot_dir = entry.path();
            let fresh = super::orchestrator::slots::slot_lease_fresh_by_mtime(&slot_dir);
            leases.push(format!(
                "{id}={}:{}",
                stamp(&slot_dir.join(".slot-lease.json")),
                u8::from(fresh)
            ));
        }
    }
    leases.sort_unstable();
    parts.push(leases.join(","));
    parts.join("\0")
}

fn cached_snapshot(key: &str) -> Option<UsageSnapshot> {
    SNAPSHOT_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|cache| cache.get(key).cloned())
}

fn store_snapshot(key: String, snapshot: &UsageSnapshot) {
    let mut guard = SNAPSHOT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    if cache.len() >= SNAPSHOT_CACHE_ENTRIES {
        cache.clear();
    }
    cache.insert(key, snapshot.clone());
}

#[allow(clippy::too_many_arguments)]
fn aggregate_snapshot(
    conn: &Connection,
    vault: &Path,
    home: &Path,
    period: &str,
    account_id: Option<&str>,
    offset: i32,
    fallback_name: Option<&str>,
    timezone: Option<Tz>,
    snapshot_now: u64,
    start: Option<u64>,
    end: Option<u64>,
    hourly: bool,
    mut hourly_slots: Option<Vec<UsageDaily>>,
    mut warnings: Vec<String>,
) -> Result<UsageSnapshot, String> {
    let tracking = conn
        .query_row(
            "SELECT value FROM meta WHERE key='tracking_since'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .and_then(|x| x.parse().ok());
    let tracking = if let Some(v) = tracking {
        Some(v)
    } else {
        warnings.push("attribution_gap".into());
        let v = now();
        let _ = conn.execute(
            "INSERT OR IGNORE INTO meta(key,value) VALUES('tracking_since',?1)",
            [v.to_string()],
        );
        Some(v)
    };
    let db = identity_db_readonly(vault).ok();
    let active = db.as_ref().and_then(|d| {
        d.query_row("SELECT value FROM state WHERE key='active'", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .ok()
        .flatten()
    });
    let live = live_account_key(vault, home);
    let current = db
        .as_ref()
        .and_then(|d| {
            live.as_ref().and_then(|key| {
                d.query_row(
                    "SELECT id FROM identities WHERE account_key=?1 AND empty=0",
                    [key],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .ok()
                .flatten()
            })
        })
        .filter(|id| active.as_deref() == Some(id));
    let mut account_map: HashMap<String, UsageAccount> = HashMap::new();
    let mut unbound_accounts = Vec::new();
    let mut key_to_id = HashMap::new();
    let mut summaries = HashMap::new();
    if let Some(db) = db.as_ref() {
        if let Ok(mut q) = db.prepare("SELECT id,summary FROM identity_summaries") {
            if let Ok(rows) =
                q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for row in rows.flatten() {
                    if let Ok(v) = serde_json::from_str::<Value>(&row.1) {
                        summaries.insert(row.0, v);
                    }
                }
            }
        }
        if let Ok(mut q) = db.prepare(
            "SELECT id,name,account_key FROM identities WHERE empty=0 ORDER BY saved_at DESC,id",
        ) {
            if let Ok(rows) = q.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            }) {
                for row in rows.flatten() {
                    let (id, name, key) = row;
                    let email = summaries
                        .get(&id)
                        .and_then(|v| v.get("email"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let account = UsageAccount {
                        id: id.clone(),
                        name,
                        email,
                        current: current.as_deref() == Some(&id),
                        totals: UsageTotals::default(),
                    };
                    if let Some(key) = key.filter(|k| !k.is_empty()) {
                        key_to_id.entry(key.clone()).or_insert(id);
                        account_map.entry(key).or_insert(account);
                    } else {
                        unbound_accounts.push(account);
                    }
                }
            }
        }
    }
    attribution::append_registry(conn, live.as_deref(), &mut account_map, &mut key_to_id);
    if !unbound_accounts.is_empty() {
        warnings.push("attribution_gap".into());
    }
    // Persist only a stable catalog ID. A private build preference seeds the first
    // selection; renaming never redirects history to a different account.
    let saved_fallback: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='fallback_account_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| "usage attribution unavailable")?;
    let candidates: Vec<_> = account_map
        .values()
        .filter(|a| Some(a.name.as_str()) == fallback_name)
        .collect();
    let fallback_id = saved_fallback
        .clone()
        .filter(|id| account_map.values().any(|a| &a.id == id))
        .or_else(|| {
            if candidates.len() == 1 {
                Some(candidates[0].id.clone())
            } else {
                None
            }
        });
    let fallback_before = attribution::fallback_before(conn, fallback_id.is_some())?;
    let weak_from = start.unwrap_or(0).min(i64::MAX as u64) as i64;
    let weak_to = end
        .map(|e| e.saturating_sub(1))
        .unwrap_or(snapshot_now)
        .min(snapshot_now)
        .min(i64::MAX as u64) as i64;
    let has_weak: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM events WHERE weak=1 AND ts>=?1 AND ts<=?2)",
            params![weak_from, weak_to],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if has_weak {
        warnings.push("weak_ids".into());
    }
    let mut rows = Vec::new();
    {
        let mut q=conn.prepare("SELECT COALESCE(account_key,''),ts,model,COALESCE(effort,''),input,output,creation,cache_read,reasoning,session_key FROM events WHERE ts>=?1 AND ts<=?2 ORDER BY ts").map_err(|_|"usage ledger unavailable")?;
        let mapped = q
            .query_map(params![weak_from, weak_to], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?.max(0) as u64,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                ))
            })
            .map_err(|_| "usage ledger unavailable")?;
        for x in mapped.flatten() {
            rows.push(x);
        }
    }
    let mut totals = UsageTotals::default();
    let mut unknown = UsageTotals::default();
    let mut buckets: BTreeMap<i64, UsageTotals> = BTreeMap::new();
    let mut models: BTreeMap<String, UsageTotals> = BTreeMap::new();
    let mut model_efforts: BTreeMap<String, BTreeMap<String, UsageTotals>> = BTreeMap::new();
    let mut account_models: HashMap<String, BTreeMap<String, UsageTotals>> = HashMap::new();
    let mut account_model_efforts: HashMap<String, BTreeMap<String, BTreeMap<String, UsageTotals>>> =
        HashMap::new();
    let mut sessions = HashSet::new();
    let mut session_complete = true;
    let mut active_days = HashSet::new();
    // Account ID → catalog key, so each row resolves its account in O(1).
    let id_to_key: HashMap<String, String> = account_map
        .iter()
        .map(|(key, account)| (account.id.clone(), key.clone()))
        .collect();
    // Every IANA offset is a multiple of 15 minutes, so the local day (and day bucket) is
    // constant within a 15-minute UTC slot. Rows arrive ordered by ts; memoize the slot.
    let mut day_slot: Option<(u64, String, i64)> = None;
    for (owner, ts, model, effort, i, o, c, r, reason, session) in rows {
        if start.is_some_and(|s| ts < s) || end.is_some_and(|e| ts >= e) || ts > snapshot_now {
            continue;
        }
        let id = key_to_id.get(&owner).cloned().or_else(|| {
            fallback_before
                .filter(|before| ts <= *before)
                .and_then(|_| fallback_id.clone())
        });
        if id.is_none() {
            add_row(&mut unknown, i, o, c, r, reason);
        } else if let Some(id) = id.as_ref() {
            if let Some(a) = id_to_key.get(id).and_then(|key| account_map.get_mut(key)) {
                add_row(&mut a.totals, i, o, c, r, reason);
                add_row(
                    account_models
                        .entry(id.clone())
                        .or_default()
                        .entry(model.clone())
                        .or_default(),
                    i,
                    o,
                    c,
                    r,
                    reason,
                );
                if !effort.is_empty() {
                    add_row(
                        account_model_efforts
                            .entry(id.clone())
                            .or_default()
                            .entry(model.clone())
                            .or_default()
                            .entry(effort.clone())
                            .or_default(),
                        i,
                        o,
                        c,
                        r,
                        reason,
                    );
                }
            }
        }
        let selected = match account_id {
            None => true,
            Some("unattributed") => id.is_none(),
            Some(filter) => id.as_deref() == Some(filter),
        };
        if selected {
            if let Some(session) = session {
                sessions.insert(session);
            } else {
                session_complete = false;
            }
            // Named zones: key on the 15-minute UTC slot. Fixed offsets (any minute value):
            // key on the exact local day number, which is what both outputs derive from.
            let local_second = (ts as i64).saturating_add(offset as i64 * 60);
            let slot = if timezone.is_some() {
                (ts / 900) as i64
            } else {
                local_second.div_euclid(86400)
            };
            if day_slot.as_ref().map(|(s, _, _)| *s as i64) != Some(slot) {
                day_slot = Some(if let Some(timezone) = timezone {
                    let date = local_datetime(timezone, ts)?.date_naive();
                    (
                        slot as u64,
                        date.format("%Y-%m-%d").to_string(),
                        date.num_days_from_ce() as i64,
                    )
                } else {
                    (slot as u64, day_label(ts, offset), slot)
                });
            }
            let (_, day, day_bucket) = day_slot.as_ref().expect("day slot initialized");
            if !active_days.contains(day) {
                active_days.insert(day.clone());
            }
            add_row(&mut totals, i, o, c, r, reason);
            let bucket = if let Some(slots) = hourly_slots.as_ref().filter(|_| timezone.is_some()) {
                let index = slots
                    .partition_point(|slot| slot.start_at.unwrap_or(0) <= ts)
                    .saturating_sub(1);
                slots[index].start_at.unwrap_or(0) as i64
            } else if timezone.is_none() && hourly {
                local_second.div_euclid(3600)
            } else {
                *day_bucket
            };
            add_row(buckets.entry(bucket).or_default(), i, o, c, r, reason);
            add_row(models.entry(model.clone()).or_default(), i, o, c, r, reason);
            if !effort.is_empty() {
                add_row(
                    model_efforts
                        .entry(model)
                        .or_default()
                        .entry(effort)
                        .or_default(),
                    i,
                    o,
                    c,
                    r,
                    reason,
                );
            }
        }
    }
    if unknown.requests > 0 {
        warnings.push("attribution_gap".into());
    }
    if !warnings.is_empty() {
        warnings.sort();
        warnings.dedup();
    }
    let mut raw_accounts: Vec<_> = account_map.into_values().collect();
    raw_accounts.extend(unbound_accounts);
    let manual_subs = super::subscription::read_store(vault);
    let banned_ids = super::banned::load_ids(vault);
    let ledger_root = super::profile::read_ledger_root(vault);
    let web_metadata_root = super::online::read_metadata_root(vault);
    let active_slot_ids: HashSet<String> = vault
        .parent()
        .filter(|app_data| app_data.join("cli-slots").is_dir())
        .map(|app_data| {
            let slots_root = app_data.join("cli-slots");
            let mut has_session_files = false;
            let mut active_ids = HashSet::new();
            if let Ok(entries) = fs::read_dir(&slots_root) {
                for entry in entries.flatten() {
                    let Some(id) = entry.file_name().to_str().map(str::to_string) else {
                        continue;
                    };
                    if !super::valid_id(&id) {
                        continue;
                    }
                    let slot_dir = entry.path();
                    if super::orchestrator::slots::slot_lease_fresh_by_mtime(&slot_dir) {
                        active_ids.insert(id.clone());
                    }
                    if !has_session_files
                        && slot_dir
                            .join("sessions")
                            .read_dir()
                            .ok()
                            .is_some_and(|mut d| d.next().is_some())
                    {
                        has_session_files = true;
                    }
                }
            }
            if has_session_files {
                #[cfg(target_os = "windows")]
                let procs_res = crate::windows::claude_processes();
                #[cfg(not(target_os = "windows"))]
                let procs_res: Result<Vec<crate::cleaner::ClaudeProcess>, String> =
                    Ok(crate::cleaner::identity::running_processes());
                if let Ok(procs) = procs_res {
                    for (id, sessions) in
                        super::orchestrator::slots::slot_sessions_by_record(app_data, &procs)
                    {
                        if !sessions.is_empty() {
                            active_ids.insert(id);
                        }
                    }
                }
            }
            active_ids
        })
        .unwrap_or_default();
    let accounts: Vec<UsageAccountSummary> = raw_accounts
        .into_iter()
        .map(|acc| {
            let acc_models = account_models.remove(&acc.id).unwrap_or_default();
            let acc_efforts = account_model_efforts.remove(&acc.id).unwrap_or_default();
            let plan = summaries.get(&acc.id).and_then(|val| {
                let mut sum: super::profile::Summary = serde_json::from_value(val.clone()).ok()?;
                super::profile::apply_parsed_ledger_to_summary(
                    ledger_root.as_ref(),
                    &mut sum,
                    0,
                    snapshot_now,
                );
                super::online::apply_parsed_metadata(
                    web_metadata_root.as_ref(),
                    sum.quota_identity.as_deref(),
                    &mut sum.web,
                );
                super::profile::apply_web_plan_tier(&mut sum.plan, &sum.web);
                super::profile::enforce_plan_quota_limits(
                    sum.plan.as_deref(),
                    &mut sum.quota_no_5h_limit,
                );
                let mut dummy_exp = None;
                super::subscription::apply_manual_with_plan(
                    &manual_subs,
                    sum.quota_identity.as_deref(),
                    Some(acc.id.as_str()),
                    &mut sum.plan,
                    &mut sum.quota_no_5h_limit,
                    &mut sum.web,
                    &mut dummy_exp,
                );
                sum.plan
            });
            let slot_active = active_slot_ids.contains(&acc.id);
            let banned = banned_ids.contains(&acc.id);
            UsageAccountSummary {
                id: acc.id,
                name: acc.name,
                email: acc.email,
                current: acc.current,
                plan,
                slot_active,
                banned,
                totals: acc.totals,
                models: build_usage_models(acc_models, acc_efforts),
            }
        })
        .collect();
    let earliest = buckets.keys().next().copied();
    let (first_bucket, last_bucket) = if let Some(timezone) = timezone {
        let today = local_datetime(timezone, snapshot_now)?
            .date_naive()
            .num_days_from_ce() as i64;
        (
            match period {
                "week" => today - 6,
                "month" => today - 29,
                _ => earliest.unwrap_or(today),
            },
            today,
        )
    } else {
        bucket_span(period, snapshot_now, offset, earliest)
    };
    let daily = if let Some(mut slots) = hourly_slots.take() {
        for slot in &mut slots {
            slot.totals = buckets
                .remove(&(slot.start_at.unwrap_or(0) as i64))
                .unwrap_or_default();
        }
        slots
    } else if first_bucket <= last_bucket {
        (first_bucket..=last_bucket)
            .map(|bucket| {
                let label = if timezone.is_some() {
                    NaiveDate::from_num_days_from_ce_opt(bucket as i32)
                        .map(|date| date.format("%Y-%m-%d").to_string())
                        .unwrap_or_default()
                } else if hourly {
                    hour_label((bucket * 3600 - offset as i64 * 60).max(0) as u64, offset)
                } else {
                    day_label((bucket * 86400 - offset as i64 * 60).max(0) as u64, offset)
                };
                UsageDaily {
                    day: label,
                    start_at: None,
                    end_at: None,
                    totals: buckets.remove(&bucket).unwrap_or_default(),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let attribution = {
        let effective_id = saved_fallback.filter(|id| accounts.iter().any(|a| &a.id == id));
        let fallback_account_name = effective_id.as_ref().and_then(|id| {
            accounts
                .iter()
                .find(|a| &a.id == id)
                .map(|a| a.name.clone())
        });
        let (unassigned_requests, unassigned_tokens) =
            count_unassigned_events(conn, |owner| key_to_id.contains_key(owner));
        UsageAttributionConfig {
            fallback_account_id: effective_id,
            fallback_account_name,
            unassigned_requests,
            unassigned_tokens,
            fallback_before,
        }
    };
    Ok(UsageSnapshot {
        generated_at: snapshot_now,
        timezone: timezone.map(|timezone| timezone.name().to_string()),
        tracking_since: tracking,
        totals: {
            totals.sessions = session_complete.then_some(sessions.len() as u64);
            totals
        },
        activity: session_complete.then_some(UsageActivity {
            sessions: sessions.len() as u64,
            active_days: active_days.len() as u64,
        }),
        unattributed: unknown,
        accounts,
        daily,
        granularity: if hourly { "hour" } else { "day" }.into(),
        models: build_usage_models(models, model_efforts),
        warnings,
        attribution,
    })
}

#[cfg(test)]
mod bg_perf_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn monitor_usage_throttles_ingest_to_15s_and_single_parse_observe_keeps_projection() {
        let dir = std::env::temp_dir().join(format!(
            "claude-local-usage-throttle-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let vault = dir.join("vault");
        let home = dir.join("home");
        let project = home.join(".claude/projects/demo");
        private::directory(&vault).unwrap();
        private::directory(&project).unwrap();
        private::write(&vault.join("key.bin"), &[42; 32]).unwrap();
        fs::write(
            home.join(".claude.json"),
            serde_json::json!({
                "oauthAccount": {
                    "accountUuid": "synth-uuid-1",
                    "organizationUuid": "synth-org-1",
                    "displayName": "Synth User",
                    "emailAddress": "synth@example.invalid"
                }
            })
            .to_string(),
        )
        .unwrap();

        let base = now();
        // Prime the observed login window before the synthetic turns so attribution owns them.
        let prime = monitor_usage(&vault, &home, base - 30).unwrap().unwrap();
        assert_eq!(prime.totals.requests, 0);
        let t0 = {
            let conn = open_ledger(&vault.join("usage.sqlite")).unwrap();
            effective_last_scan(&conn).unwrap()
        };
        let ts = DateTime::<Utc>::from_timestamp((base - 10) as i64, 0)
            .unwrap()
            .to_rfc3339();
        let jsonl = project.join("sess-1.jsonl");
        let mut f = File::create(&jsonl).unwrap();
        writeln!(
            f,
            "{}",
            serde_json::json!({"type":"user","sessionId":"sess-1","parentUuid":null,"timestamp":ts,"message":{"content":"hi"}})
        )
        .unwrap();
        writeln!(
            f,
            "{}",
            serde_json::json!({"type":"assistant","sessionId":"sess-1","timestamp":ts,"requestId":"r1","isSidechain":false,"message":{"id":"m1","model":"claude-sonnet-5-5","usage":{"input_tokens":10,"output_tokens":20}}})
        )
        .unwrap();
        drop(f);

        assert!(!monitor_scan_due(t0 + 14, t0));
        assert!(monitor_scan_due(t0 + 15, t0));

        let first = monitor_usage(&vault, &home, t0 + 15).unwrap().unwrap();
        assert_eq!(first.totals.requests, 1);
        let t1 = {
            let conn = open_ledger(&vault.join("usage.sqlite")).unwrap();
            effective_last_scan(&conn).unwrap()
        };

        // Append a second turn; 5s and 14s after t1 are still within the 15s ingest throttle window.
        let mut f = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
        writeln!(
            f,
            "{}",
            serde_json::json!({"type":"assistant","sessionId":"sess-1","timestamp":ts,"requestId":"r2","isSidechain":false,"message":{"id":"m2","model":"claude-sonnet-5-5","usage":{"input_tokens":30,"output_tokens":40}}})
        )
        .unwrap();
        drop(f);

        let at_5 = monitor_usage(&vault, &home, t1 + 5).unwrap().unwrap();
        assert_eq!(at_5.totals.requests, 1);
        let at_14 = monitor_usage(&vault, &home, t1 + 14).unwrap().unwrap();
        assert_eq!(at_14.totals.requests, 1);
        let at_15 = monitor_usage(&vault, &home, t1 + 15).unwrap().unwrap();
        assert_eq!(at_15.totals.requests, 2);

        // Verify single-parse attribution::observe populated display metadata and live_windows.
        let conn = open_ledger(&vault.join("usage.sqlite")).unwrap();
        let (name, email): (String, Option<String>) = conn
            .query_row(
                "SELECT name,email FROM usage_identities WHERE account_key=?1",
                [&first.account_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(name, "Synth User");
        assert_eq!(email.as_deref(), Some("synth@example.invalid"));

        // Corrupt `.claude.json` drops live key and avoids dirtying usage_identities.
        fs::write(home.join(".claude.json"), b"{bad json").unwrap();
        assert!(attribution::observe(&conn, &vault, &home, t1 + 20).is_none());
        assert!(monitor_usage(&vault, &home, t1 + 20).unwrap().is_none());

        drop(conn);
        let _ = fs::remove_dir_all(&dir);
    }
}
