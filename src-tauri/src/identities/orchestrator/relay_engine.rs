// [INPUT]: Session JSONL transcripts, normalized proxy URL/NO_PROXY inputs, AppData directory, sentinel events, and pure local status snapshot fields.
// [OUTPUT]: Bounded reverse tail reading & fail-closed error classification, streaming fork_resume 3.0 sanitization with fork-ignore registration, proxy-lock ephemeral settings synthesis, relay-live FILETIME state files, pure RelayState FSM transitions, and enriched local status dashboard formatting (including 5-minute Prompt Cache window state).
// [POS]: Native Rust relay engine core (Wave 1B/Wave 3 standalone module; wired into `orchestrator/mod.rs` and CLI `--relay-engine` in Wave 2/3). Zero extra crate dependencies.
// [PROTOCOL]: Update this header and identities/CLAUDE.md when relay state schemas, NO_PROXY guard rules, or fork-ignore contracts change.
#![allow(dead_code)]

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_TAIL_READ_BYTES: u64 = 4 * 1024 * 1024;
const FORK_MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const FORK_IGNORE_MAX_BYTES: u64 = 256 * 1024;
const FORK_IGNORE_TTL_SEC: u64 = 604_800;
const FORK_IGNORE_FUTURE_SKEW_SEC: u64 = 300;
const RELAY_LIVE_STALE_SEC: u64 = 24 * 3600;
const PROMPT_CACHE_TTL_SEC: u64 = 300;
const DEFAULT_COOKED_TIMEOUT_SEC: u64 = 15;
const DEFAULT_EXTERNAL_WORKER_TIMEOUT_SEC: u64 = 300;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

// Keep aligned with spec/routing.json & spec/cli-shield.json (re-exported via generated_specs once wired).
pub(crate) const FULL_SAFE_NO_PROXY: &str =
    "localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";

pub(crate) const PROTECTED_NO_PROXY_DOMAINS: &[&str] = &[
    "claude.ai",
    "anthropic.com",
    "claude.com",
    "claudeusercontent.com",
    "claudemcpclient.com",
    "claudemcpcontent.com",
    "claudepages.dev",
    "claude.site",
    "claude.app",
    "claude.dev",
    "claude.new",
    "claudestudio.com",
    "claudeacademy.com",
    "chatbotclaude.com",
    "claude-media.com",
    "servd-anthropic-website.b-cdn.net",
    "anthropic-com.ghost.io",
    "anthropic.auth0.com",
    "anthropic.com.cdn.cloudflare.net",
    "claude.ai.cdn.cloudflare.net",
    "claude.com.cdn.cloudflare.net",
    "ant.dev",
    "antspace.dev",
    "anthropic.dev",
    "anthropic.team",
    "clau.de",
    "datadoghq.com",
    "segment.com",
    "anthropic-api.com",
    "a-cdn.claude.ai",
];

pub(crate) const ANTHROPIC_OFFICIAL_IPV4_CIDRS: &[(&str, u8)] = &[
    ("160.79.104.0", 21),
    ("153.61.208.0", 20),
    ("153.61.224.0", 22),
];

pub(crate) const PROXY_ENV_URL_KEYS: &[&str] = &[
    "HTTP_PROXY",
    "http_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
    "GRPC_PROXY",
    "grpc_proxy",
];

pub(crate) const SHIELD_DEFAULT_ENV: &[(&str, &str)] = &[
    ("DISABLE_TELEMETRY", "1"),
    ("DISABLE_ERROR_REPORTING", "1"),
    ("DO_NOT_TRACK", "1"),
    ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1"),
    ("DISABLE_FEEDBACK_COMMAND", "1"),
];

pub(crate) const SCRUB_RELAY_ENV_KEYS: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
    "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_USE_GATEWAY",
    "CLAUDE_CODE_SIMPLE",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_LOCAL_RELAY_ACTIVE",
    "CLAUDE_LOCAL_RELAY_THRESHOLD",
];

const FORK_DROP_RECORD_TYPES: &[&str] = &[
    "session-owner",
    "isolation-latch",
    "history-suppression",
    "atis-latch",
    "bridge-session",
    "api-request",
    "api-request-blob",
    "api-request-shape",
    "api-request-route",
    "call-started",
    "cost-state",
    "session_cron_carry",
    "system",
    "queue-operation",
    "file-history-snapshot",
    "file-history-delta",
    "last-prompt",
    "tools-used",
    "ai-title",
    "mode",
    "permission-mode",
    "custom-title",
    "agent-name",
    "progress",
    "summary",
    "continued-in",
];

const FORK_DROP_ATTACHMENT_TYPES: &[&str] = &[
    "credential_org",
    "hook_stopped_continuation",
    "hook_system_message",
    "hook_additional_context",
    "hook_success",
    "session_cron_carry",
    "environment",
    "instructions",
    "session_context",
    "remote_session_change",
    "prompt_snapshot",
    "compact_file_reference",
    "dynamic_system_prompt_section",
    "memory",
    "user_context",
    "system_context",
    "claudemd",
    "nested_memory",
    "ide_context",
];

const FORK_DROP_PROP_NAMES: &[&str] = &[
    "signature",
    "credential_org",
    "accountUuid",
    "organizationUuid",
    "orgUuid",
    "emailAddress",
    "requestId",
    "requestSessionId",
    "requestRef",
    "requestDigest",
    "cutRequestDigest",
    "shapeHash",
    "billingHeader",
];

const FORK_UUID_PROP_NAMES: &[&str] = &[
    "uuid",
    "parentUuid",
    "logicalParentUuid",
    "leafUuid",
    "lastRowUuid",
    "promptId",
    "promptUuid",
    "turnPromptId",
    "sourceToolAssistantUUID",
    "messageId",
];

const FORK_TOOL_REF_PROP_NAMES: &[&str] = &[
    "tool_use_id",
    "toolUseId",
    "sourceToolUseID",
    "parentToolUseID",
    "parent_tool_use_id",
];

const FORK_STRUCTURAL_KEYS: &[&str] = &[
    "id",
    "tool_use_id",
    "toolUseId",
    "sourceToolUseID",
    "parentToolUseID",
    "parent_tool_use_id",
    "uuid",
    "parentUuid",
    "logicalParentUuid",
    "leafUuid",
    "lastRowUuid",
    "promptId",
    "promptUuid",
    "turnPromptId",
    "sourceToolAssistantUUID",
    "messageId",
    "sessionId",
    "session_id",
    "type",
    "role",
    "name",
    "model",
    "timestamp",
    "cwd",
];

fn now_unix_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn write_atomic_json(dest: &Path, obj: &Value) -> io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(dest) {
        if is_reparse_or_symlink(&meta) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "refusing to replace symlink or reparse point",
            ));
        }
    }
    let parent = dest.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "destination missing parent dir")
    })?;
    if let Ok(meta) = fs::symlink_metadata(parent) {
        if !meta.is_dir() || is_reparse_or_symlink(&meta) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "parent directory is not a safe directory",
            ));
        }
    } else {
        fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("tmp");
    let tmp = parent.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(obj)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let write_res = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.write_all(b"\n")?;
        f.flush()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    for attempt in 0..5 {
        match fs::rename(&tmp, dest) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < 4 => thread::sleep(Duration::from_millis(25)),
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
    Ok(())
}

// ============================================================================
// 1. Bounded reverse JSONL tail reader & fail-closed signal classifier
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TailLine {
    pub text: String,
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TranscriptSignal {
    None,
    RateLimit,
    AuthFailure,
    AutoContinueNotice,
}

/// Reads up to `max_tail` lines from the end of `path` after `start_offset`, bounded by 4 MiB.
/// A single trailing line larger than 4 MiB is explicitly tagged `truncated: true` so downstream
/// classifiers fail closed instead of matching error tokens inside truncated JSON fragments.
pub(crate) fn read_jsonl_tail_lines(
    path: &Path,
    start_offset: u64,
    max_tail: usize,
) -> Vec<TailLine> {
    if max_tail == 0 {
        return Vec::new();
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Vec::new();
    };
    if !meta.is_file() || is_reparse_or_symlink(&meta) {
        return Vec::new();
    }
    let file_len = meta.len();
    if file_len <= start_offset {
        return Vec::new();
    }
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let available = file_len - start_offset;
    let read_len = available.min(MAX_TAIL_READ_BYTES);
    let seek_from = file_len - read_len;
    let dropped_prefix = seek_from > start_offset;
    if file.seek(SeekFrom::Start(seek_from)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::with_capacity(read_len as usize);
    if file.take(read_len).read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let raw_lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut start_idx = 0usize;
    let mut first_truncated = false;
    if dropped_prefix {
        if let Some(first_nl) = raw_lines.first() {
            if raw_lines.len() == 1 || (raw_lines.len() == 2 && raw_lines[1].trim().is_empty()) {
                return vec![TailLine {
                    text: first_nl.trim_end_matches('\r').to_string(),
                    truncated: true,
                }];
            }
            // Drop partial first line sliced at seek boundary.
            start_idx = 1;
            first_truncated = false;
        }
    }
    let _ = first_truncated;
    for ln in &raw_lines[start_idx..] {
        let trimmed = ln.trim_end_matches('\r');
        if trimmed.trim().is_empty() {
            continue;
        }
        out.push(TailLine {
            text: trimmed.to_string(),
            truncated: false,
        });
    }
    if out.len() > max_tail {
        out.drain(..out.len() - max_tail);
    }
    out
}

pub(crate) fn classify_jsonl_tail(lines: &[TailLine]) -> TranscriptSignal {
    let mut saw_rate = false;
    let mut saw_auto_continue = false;
    for tl in lines.iter().rev() {
        if tl.truncated {
            continue;
        }
        let t = tl.text.trim();
        if !t.starts_with('{') {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(t) else {
            continue;
        };
        let rec_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        if FORK_DROP_RECORD_TYPES.contains(&rec_type) {
            if rec_type == "system" {
                let txt = obj
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if txt.contains("auto-continue") || txt.contains("automatically continuing") {
                    saw_auto_continue = true;
                }
            }
            continue;
        }
        let is_err_row = obj
            .get("isApiErrorMessage")
            .or_else(|| obj.get("is_api_error_message"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || rec_type == "error";
        let err_code = obj
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let status = obj
            .get("apiErrorStatus")
            .or_else(|| obj.get("status"))
            .and_then(Value::as_i64);
        let msg_model = obj
            .get("message")
            .and_then(|m| m.get("model"))
            .or_else(|| obj.get("model"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_synthetic = msg_model.trim().eq_ignore_ascii_case("<synthetic>");

        if is_err_row || is_synthetic || !err_code.is_empty() || matches!(status, Some(401 | 403 | 429 | 529)) {
            let content_text = extract_message_text(&obj).to_ascii_lowercase();
            let combined = format!("{err_code} {content_text}");
            if matches!(status, Some(401 | 403))
                || combined.contains("authentication_error")
                || combined.contains("authentication_failed")
                || combined.contains("invalid_grant")
                || combined.contains("oauth token has expired")
                || combined.contains("account has been disabled")
                || combined.contains("not available in your country")
            {
                return TranscriptSignal::AuthFailure;
            }
            if matches!(status, Some(429 | 529))
                || combined.contains("rate_limit")
                || combined.contains("billing_error")
                || combined.contains("you've hit your limit")
                || combined.contains("usage limit reached")
                || combined.contains("5-hour limit")
                || combined.contains("weekly limit")
                || combined.contains("overloaded_error")
            {
                saw_rate = true;
            }
        }
    }
    if saw_rate {
        TranscriptSignal::RateLimit
    } else if saw_auto_continue {
        TranscriptSignal::AutoContinueNotice
    } else {
        TranscriptSignal::None
    }
}

fn extract_message_text(obj: &Value) -> String {
    let content = obj
        .get("message")
        .and_then(|m| m.get("content"))
        .or_else(|| obj.get("content"));
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => {
            let mut out = String::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(s);
                } else if item.get("type").and_then(Value::as_str) == Some("text") {
                    if let Some(s) = item.get("text").and_then(Value::as_str) {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(s);
                    }
                }
            }
            out
        }
        _ => String::new(),
    }
}

// ============================================================================
// 2. Proxy-lock ephemeral settings synthesizer & NO_PROXY anti-bypass guard
// ============================================================================

fn parse_ipv4_cidr(tok: &str) -> Option<(u32, u8)> {
    let (ip_str, bits_opt) = match tok.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (tok, None),
    };
    let mut octets = [0u8; 4];
    let parts: Vec<&str> = ip_str.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        octets[i] = p.parse::<u8>().ok()?;
    }
    let bits = match bits_opt {
        Some(bs) => {
            if bs.is_empty() || !bs.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let b = bs.parse::<u8>().ok()?;
            if b > 32 {
                return None;
            }
            b
        }
        None => 32,
    };
    Some((u32::from_be_bytes(octets), bits))
}

fn cidr_range(ip: u32, bits: u8) -> (u32, u32) {
    if bits == 0 {
        return (0, u32::MAX);
    }
    let mask = u32::MAX << (32 - bits);
    let start = ip & mask;
    let end = start | (!mask);
    (start, end)
}

pub(crate) fn is_protected_ip_token(tok: &str) -> bool {
    let Some((ip, bits)) = parse_ipv4_cidr(tok) else {
        return false;
    };
    let (tok_start, tok_end) = cidr_range(ip, bits);
    for &(base_str, base_bits) in ANTHROPIC_OFFICIAL_IPV4_CIDRS {
        if let Some((base_ip, _)) = parse_ipv4_cidr(base_str) {
            let (r_start, r_end) = cidr_range(base_ip, base_bits);
            if tok_start <= r_end && tok_end >= r_start {
                return true;
            }
        }
    }
    false
}

fn extract_clean_no_proxy_host(raw_tok: &str) -> Option<(String, bool)> {
    let lower = raw_tok.trim().to_ascii_lowercase();
    if lower.is_empty() || lower == "*" {
        return None;
    }
    let (host_part, has_port) = if let Some(rest) = lower.strip_prefix('[') {
        let close = rest.find(']')?;
        let hp = &rest[..close];
        let after = &rest[close + 1..];
        (hp, after.starts_with(':'))
    } else if lower.matches(':').count() == 1 {
        let (hp, _) = lower.split_once(':')?;
        (hp, true)
    } else {
        (lower.as_str(), false)
    };
    let clean = host_part
        .trim_start_matches('*')
        .trim_start_matches('.')
        .trim_end_matches('.');
    if clean.is_empty() {
        return None;
    }
    Some((clean.to_string(), has_port))
}

fn is_protected_domain_host(clean: &str) -> bool {
    PROTECTED_NO_PROXY_DOMAINS.iter().any(|p| {
        clean == *p
            || clean.ends_with(&format!(".{p}"))
            || p.ends_with(&format!(".{clean}"))
    })
}

pub(crate) fn is_no_proxy_safe(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let mut has_entry = false;
    let mut has_localhost = false;
    let mut has_loopback_ip = false;
    for part in trimmed.split(',') {
        let tok = part.trim();
        if tok.is_empty() {
            continue;
        }
        has_entry = true;
        if tok == "*" {
            return false;
        }
        let Some((clean, has_port)) = extract_clean_no_proxy_host(tok) else {
            return false;
        };
        if is_protected_ip_token(&clean) || is_protected_domain_host(&clean) {
            return false;
        }
        if !has_port && clean == "localhost" {
            has_localhost = true;
        } else if !has_port && (clean == "127.0.0.1" || clean == "127.0.0.0/8") {
            has_loopback_ip = true;
        }
    }
    has_entry && has_localhost && has_loopback_ip
}

pub(crate) fn merge_safe_no_proxy(existing_values: &[&str]) -> String {
    let mut tokens: Vec<String> = FULL_SAFE_NO_PROXY
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    for raw in existing_values {
        for part in raw.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() || trimmed == "*" {
                continue;
            }
            let Some((clean, _)) = extract_clean_no_proxy_host(trimmed) else {
                continue;
            };
            if is_protected_ip_token(&clean) || is_protected_domain_host(&clean) {
                continue;
            }
            if !tokens.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
                tokens.push(trimmed.to_string());
            }
        }
    }
    tokens.join(",")
}

pub(crate) fn canonical_proxy_endpoint_key(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    while s.ends_with('/') {
        s.pop();
    }
    if s.is_empty() {
        return String::new();
    }
    let after_scheme = match s.split_once("://") {
        Some((_, rest)) => rest,
        None => s.as_str(),
    };
    let host_port = after_scheme.split('/').next().unwrap_or(after_scheme);
    let (raw_host, port_opt) = if let Some(rest) = host_port.strip_prefix('[') {
        match rest.split_once(']') {
            Some((h, after)) => (h, after.strip_prefix(':')),
            None => return s,
        }
    } else if let Some(after_v6) = host_port.strip_prefix("::1:") {
        ("::1", Some(after_v6))
    } else {
        match host_port.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (host_port, None),
        }
    };
    let canon_host = match raw_host {
        "localhost" | "::1" | "0:0:0:0:0:0:0:1" => "127.0.0.1",
        other => other,
    };
    match port_opt {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{canon_host}:{p}")
        }
        _ => canon_host.to_string(),
    }
}

pub(crate) fn build_ephemeral_relay_settings(
    normalized_proxy: &str,
    existing_no_proxy: &[&str],
    extra_env: &BTreeMap<String, String>,
) -> Value {
    let mut env_map = Map::new();
    let safe_np = merge_safe_no_proxy(existing_no_proxy);
    if !normalized_proxy.is_empty() {
        for &k in PROXY_ENV_URL_KEYS {
            env_map.insert(k.to_string(), Value::String(normalized_proxy.to_string()));
        }
    }
    env_map.insert("NO_PROXY".to_string(), Value::String(safe_np.clone()));
    env_map.insert("no_proxy".to_string(), Value::String(safe_np));
    for &(k, v) in SHIELD_DEFAULT_ENV {
        env_map.insert(k.to_string(), Value::String(v.to_string()));
    }
    for (k, v) in extra_env {
        let upper = k.to_ascii_uppercase();
        if upper == "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"
            || upper.starts_with("CLAUDE_LOCAL_RELAY_")
        {
            continue;
        }
        env_map.insert(k.clone(), Value::String(v.clone()));
    }
    json!({ "env": Value::Object(env_map) })
}

// ============================================================================
// 3. Full-chain redaction & fork_resume 3.0 streaming rewriter
// ============================================================================

fn replace_pattern_token<F>(input: &str, start_matches: F, mut token_len: impl FnMut(&str) -> usize, repl: &str) -> String
where
    F: Fn(&str, usize) -> bool,
{
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if start_matches(input, i) {
            let len = token_len(&input[i..]);
            if len > 0 {
                out.push_str(repl);
                i += len;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_word_boundary_before(s: &str, idx: usize) -> bool {
    idx == 0
        || s[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
}

fn redact_hex_runs(input: &str, target_len: usize, repl: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() && is_word_boundary_before(input, i) {
            let mut end = i;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            let after_ok = end == bytes.len()
                || input[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            if after_ok && end - i == target_len {
                out.push_str(repl);
                i = end;
                continue;
            }
            out.push_str(&input[i..end]);
            i = end;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_emails(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = input[i..].chars().next().unwrap();
        let is_local = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-');
        if ch.is_ascii() && is_local(ch as u8) {
            let mut j = i;
            while j < bytes.len() && is_local(bytes[j]) {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'@' {
                let mut k = j + 1;
                let mut saw_dot = false;
                while k < bytes.len() && (bytes[k].is_ascii_alphanumeric() || matches!(bytes[k], b'-' | b'.')) {
                    if bytes[k] == b'.' {
                        saw_dot = true;
                    }
                    k += 1;
                }
                if saw_dot && k > j + 3 && bytes[k - 1].is_ascii_alphabetic() {
                    out.push_str("[email]");
                    i = k;
                    continue;
                }
            }
            out.push_str(&input[i..j]);
            i = j;
            continue;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_user_paths(input: &str) -> String {
    // Windows C:\Users\<user> or C:/Users/<user>
    let win_redacted = replace_pattern_token(
        input,
        |s, idx| {
            let rest = &s[idx..];
            let b = rest.as_bytes();
            if b.len() < 10 || !b[0].is_ascii_alphabetic() || b[1] != b':' {
                return false;
            }
            if !matches!(b[2], b'\\' | b'/') {
                return false;
            }
            let after_sep = rest[3..].trim_start_matches(['\\', '/']);
            after_sep.len() >= 6
                && after_sep[..5].eq_ignore_ascii_case("users")
                && matches!(after_sep.as_bytes().get(5), Some(b'\\' | b'/'))
        },
        |rest| {
            let mut pos = 3;
            while pos < rest.len() && matches!(rest.as_bytes()[pos], b'\\' | b'/') {
                pos += 1;
            }
            pos += 5; // "users"
            while pos < rest.len() && matches!(rest.as_bytes()[pos], b'\\' | b'/') {
                pos += 1;
            }
            let user_start = pos;
            while pos < rest.len()
                && !matches!(rest.as_bytes()[pos], b'\\' | b'/' | b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'')
            {
                pos += 1;
            }
            if pos > user_start { pos } else { 0 }
        },
        "~",
    );
    // Unix /home/<user>
    replace_pattern_token(
        &win_redacted,
        |s, idx| s[idx..].to_ascii_lowercase().starts_with("/home/"),
        |rest| {
            let mut pos = 6;
            while pos < rest.len()
                && !matches!(rest.as_bytes()[pos], b'/' | b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'')
            {
                pos += 1;
            }
            if pos > 6 { pos } else { 0 }
        },
        "~",
    )
}

pub(crate) fn scrub_visible_sensitive_text(text: &str, aliases: &[&str]) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut t = text.to_string();
    if t.to_ascii_lowercase().contains("<system-reminder>") {
        t = t
            .split('\n')
            .filter(|ln| !redact_emails(ln).contains("[email]"))
            .collect::<Vec<_>>()
            .join("\n");
    }
    // Redact product-specific local markers.
    for marker in ["ai.local.claude-local", "cli-slots"] {
        if t.to_ascii_lowercase().contains(marker) {
            t = replace_pattern_token(
                &t,
                |s, idx| {
                    let rest = &s[idx..];
                    rest.len() >= marker.len() && rest[..marker.len()].eq_ignore_ascii_case(marker)
                },
                |rest| {
                    let mut end = marker.len();
                    while end < rest.len()
                        && !matches!(rest.as_bytes()[end], b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';')
                    {
                        end += 1;
                    }
                    end
                },
                "[local-path]",
            );
        }
    }
    // Alias literals (case-insensitive, skip overly short tokens).
    for &alias in aliases {
        let al = alias.trim();
        if al.len() >= 4 {
            let lower_al = al.to_ascii_lowercase();
            let mut out = String::with_capacity(t.len());
            let mut i = 0;
            while i < t.len() {
                if t.len() - i >= al.len()
                    && t.is_char_boundary(i)
                    && t.is_char_boundary(i + al.len())
                    && t[i..i + al.len()].to_ascii_lowercase() == lower_al
                {
                    out.push_str("[redacted]");
                    i += al.len();
                } else {
                    let ch = t[i..].chars().next().unwrap();
                    out.push(ch);
                    i += ch.len_utf8();
                }
            }
            t = out;
        }
    }
    // sk-ant-* API keys
    t = replace_pattern_token(
        &t,
        |s, idx| {
            is_word_boundary_before(s, idx)
                && s[idx..].len() >= 7
                && s[idx..idx + 7].eq_ignore_ascii_case("sk-ant-")
        },
        |rest| {
            let mut end = 7;
            while end < rest.len()
                && (rest.as_bytes()[end].is_ascii_alphanumeric()
                    || matches!(rest.as_bytes()[end], b'_' | b'-'))
            {
                end += 1;
            }
            if end > 7 { end } else { 0 }
        },
        "[token]",
    );
    // Bearer tokens
    t = replace_pattern_token(
        &t,
        |s, idx| {
            is_word_boundary_before(s, idx)
                && s[idx..].len() >= 7
                && s[idx..idx + 7].eq_ignore_ascii_case("bearer ")
        },
        |rest| {
            let mut pos = 7;
            while pos < rest.len() && rest.as_bytes()[pos].is_ascii_whitespace() {
                pos += 1;
            }
            let tok_start = pos;
            while pos < rest.len()
                && (rest.as_bytes()[pos].is_ascii_alphanumeric()
                    || matches!(rest.as_bytes()[pos], b'.' | b'_' | b'~' | b'+' | b'/' | b'=' | b'-'))
            {
                pos += 1;
            }
            if pos - tok_start >= 8 { pos } else { 0 }
        },
        "Bearer [token]",
    );
    // JWTs (eyJ... . ... . ...)
    t = replace_pattern_token(
        &t,
        |s, idx| s[idx..].starts_with("eyJ"),
        |rest| {
            let mut dots = 0;
            let mut end = 0;
            while end < rest.len()
                && (rest.as_bytes()[end].is_ascii_alphanumeric()
                    || matches!(rest.as_bytes()[end], b'_' | b'-' | b'.'))
            {
                if rest.as_bytes()[end] == b'.' {
                    dots += 1;
                }
                end += 1;
            }
            if dots == 2 && end >= 20 { end } else { 0 }
        },
        "[token]",
    );
    t = redact_emails(&t);
    t = redact_hex_runs(&t, 64, "[redacted-hex]");
    t = redact_hex_runs(&t, 32, "[id]");
    redact_user_paths(&t)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ForkTranscriptResult {
    pub session_id: String,
    pub path: PathBuf,
    pub kept_turns: usize,
}

fn generate_uuid_v4_like() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed) as u128;
    let pid = std::process::id() as u128;
    // Simple deterministic-free mix (use OS CSPRNG if wired into main crate; here mix address + time + seq).
    let addr = &seq as *const u128 as usize as u128;
    let mut hi = (nanos ^ (pid << 40) ^ addr).wrapping_mul(0x9e37_79b9_7f4a_7c15_u128);
    let mut lo = (nanos.rotate_left(29) ^ (seq << 17) ^ pid).wrapping_mul(0xbf58_476d_1ce4_e5b9_u128);
    hi = (hi & !0xF000_u128) | 0x4000_u128; // version 4 nibble
    lo = (lo & !(0xC000_0000_0000_0000_u128)) | 0x8000_0000_0000_0000_u128; // RFC4122 variant
    let h = hi as u64;
    let l = lo as u64;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (h >> 32) as u32,
        ((h >> 16) & 0xffff) as u16,
        (h & 0xffff) as u16,
        ((l >> 48) & 0xffff) as u16,
        l & 0x0000_ffff_ffff_ffff
    )
}

fn remap_uuid(old: &str, map: &mut HashMap<String, String>) -> String {
    if old.is_empty() {
        return String::new();
    }
    let key = old.to_ascii_lowercase();
    if let Some(existing) = map.get(&key) {
        return existing.clone();
    }
    let fresh = generate_uuid_v4_like();
    map.insert(key, fresh.clone());
    fresh
}

fn remap_tool_id(old: &str, map: &mut HashMap<String, String>) -> String {
    if !(old.starts_with("toolu_01") || old.starts_with("srvtoolu_01")) || old.len() < 14 {
        return old.to_string();
    }
    if let Some(existing) = map.get(old) {
        return existing.clone();
    }
    let u = generate_uuid_v4_like().replace('-', "");
    let fresh = format!("toolu_01{}", &u[..22]);
    map.insert(old.to_string(), fresh.clone());
    fresh
}

fn is_pure_local_slash_exit_row(obj: &Value) -> bool {
    if obj.get("type").and_then(Value::as_str) != Some("user") {
        return false;
    }
    let content = obj
        .get("message")
        .and_then(|m| m.get("content"))
        .or_else(|| obj.get("content"));
    let text = match content {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Array(arr)) if arr.len() == 1 => {
            if let Some(s) = arr[0].as_str() {
                s
            } else if arr[0].get("type").and_then(Value::as_str) == Some("text") {
                arr[0].get("text").and_then(Value::as_str).unwrap_or("")
            } else {
                return false;
            }
        }
        _ => return false,
    };
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("<command-name>")
        && lower.contains("/exit")
        && lower.contains("</command-name>")
}

fn sanitize_fork_node(
    node: Value,
    aliases: &[String],
    prop_name: &str,
    tool_map: &mut HashMap<String, String>,
    uuid_map: &mut HashMap<String, String>,
    new_session_id: &str,
) -> Value {
    match node {
        Value::String(s) => {
            if prop_name == "sessionId" || prop_name == "session_id" {
                return Value::String(new_session_id.to_string());
            }
            if FORK_TOOL_REF_PROP_NAMES.contains(&prop_name) {
                return Value::String(remap_tool_id(&s, tool_map));
            }
            if FORK_UUID_PROP_NAMES.contains(&prop_name) {
                return Value::String(remap_uuid(&s, uuid_map));
            }
            if !prop_name.is_empty() && FORK_STRUCTURAL_KEYS.contains(&prop_name) {
                return Value::String(s);
            }
            let alias_refs: Vec<&str> = aliases.iter().map(String::as_str).collect();
            Value::String(scrub_visible_sensitive_text(&s, &alias_refs))
        }
        Value::Object(mut map) => {
            for &drop_k in FORK_DROP_PROP_NAMES {
                map.remove(drop_k);
            }
            let node_type = map
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let is_tool = node_type == "tool_use" || node_type == "server_tool_use";
            if is_tool {
                if let Some(Value::String(old_id)) = map.get("id") {
                    let mapped = remap_tool_id(old_id, tool_map);
                    map.insert("id".into(), Value::String(mapped));
                }
            } else if let Some(Value::String(id_str)) = map.get("id") {
                if id_str.starts_with("msg_")
                    || (id_str.len() == 36
                        && id_str.bytes().filter(|&b| b == b'-').count() == 4
                        && id_str.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
                {
                    map.remove("id");
                }
            }
            let keys: Vec<String> = map.keys().cloned().collect();
            for k in keys {
                if k == "id" && is_tool {
                    continue;
                }
                if let Some(v) = map.remove(&k) {
                    let cleaned =
                        sanitize_fork_node(v, aliases, &k, tool_map, uuid_map, new_session_id);
                    map.insert(k, cleaned);
                }
            }
            Value::Object(map)
        }
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for el in arr {
                let is_thinking = el
                    .get("type")
                    .and_then(Value::as_str)
                    .is_some_and(|t| t == "thinking" || t == "redacted_thinking");
                if is_thinking {
                    continue;
                }
                out.push(sanitize_fork_node(
                    el,
                    aliases,
                    "",
                    tool_map,
                    uuid_map,
                    new_session_id,
                ));
            }
            Value::Array(out)
        }
        other => other,
    }
}

pub(crate) fn register_fork_ignore_session(app_data_dir: &Path, session_id: &str) -> bool {
    let sid = session_id.trim();
    if sid.is_empty()
        || sid.len() > 128
        || !sid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return false;
    }
    if let Ok(meta) = fs::symlink_metadata(app_data_dir) {
        if is_reparse_or_symlink(&meta) {
            return false;
        }
    }
    let handoff_dir = app_data_dir.join("handoff");
    if let Ok(meta) = fs::symlink_metadata(&handoff_dir) {
        if !meta.is_dir() || is_reparse_or_symlink(&meta) {
            return false;
        }
    } else if fs::create_dir_all(&handoff_dir).is_err() {
        return false;
    }
    let reg_path = handoff_dir.join("fork-ignore-sessions.json");
    let now_sec = now_unix_sec();
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    seen.insert(sid.to_ascii_lowercase());
    entries.push(json!({ "session_id": sid, "created_at_sec": now_sec }));

    if let Ok(meta) = fs::symlink_metadata(&reg_path) {
        if meta.is_file() && !is_reparse_or_symlink(&meta) && meta.len() <= FORK_IGNORE_MAX_BYTES {
            if let Ok(raw) = fs::read_to_string(&reg_path) {
                if let Ok(v) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) {
                    if v.get("schema").and_then(Value::as_u64) == Some(1) {
                        if let Some(arr) = v.get("entries").and_then(Value::as_array) {
                            for ent in arr {
                                let eid = ent
                                    .get("session_id")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .unwrap_or("");
                                let created = ent.get("created_at_sec").and_then(Value::as_u64);
                                let (Some(created_sec), true) = (
                                    created,
                                    !eid.is_empty()
                                        && eid.len() <= 128
                                        && eid.bytes().all(|b| {
                                            b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
                                        }),
                                ) else {
                                    continue;
                                };
                                if created_sec > now_sec.saturating_add(FORK_IGNORE_FUTURE_SKEW_SEC)
                                    || now_sec.saturating_sub(created_sec) > FORK_IGNORE_TTL_SEC
                                {
                                    continue;
                                }
                                if seen.insert(eid.to_ascii_lowercase()) {
                                    entries.push(json!({
                                        "session_id": eid,
                                        "created_at_sec": created_sec,
                                    }));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    while entries.len() > 1 {
        let cand = json!({ "schema": 1, "entries": entries });
        if serde_json::to_vec(&cand).is_ok_and(|b| (b.len() as u64) < FORK_IGNORE_MAX_BYTES) {
            break;
        }
        entries.pop();
    }
    write_atomic_json(&reg_path, &json!({ "schema": 1, "entries": entries })).is_ok()
}

pub(crate) fn rewrite_fork_transcript(
    source_jsonl: &Path,
    app_data_dir: Option<&Path>,
    aliases: &[&str],
) -> Option<ForkTranscriptResult> {
    let meta = fs::symlink_metadata(source_jsonl).ok()?;
    if !meta.is_file() || is_reparse_or_symlink(&meta) || meta.len() > FORK_MAX_SOURCE_BYTES {
        return None;
    }
    let parent = source_jsonl.parent()?;
    let new_id = generate_uuid_v4_like();
    let dest_path = parent.join(format!("{new_id}.jsonl"));

    // Pass 1 (streaming): collect paired tool IDs & old session literals.
    let mut seen_use = HashSet::new();
    let mut seen_res = HashSet::new();
    let mut old_sids: HashSet<String> = HashSet::new();
    if let Some(stem) = source_jsonl.file_stem().and_then(|s| s.to_str()) {
        if stem.len() >= 4 {
            old_sids.insert(stem.to_string());
        }
    }
    {
        let reader = BufReader::new(File::open(source_jsonl).ok()?);
        for ln in reader.lines() {
            let Ok(line) = ln else { return None };
            if line.trim().is_empty() {
                continue;
            }
            let Ok(obj) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            for k in ["sessionId", "session_id", "requestSessionId"] {
                if let Some(s) = obj.get(k).and_then(Value::as_str) {
                    if s.trim().len() >= 4 {
                        old_sids.insert(s.trim().to_string());
                    }
                }
            }
            let rec_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
            if rec_type != "user" && rec_type != "assistant" {
                continue;
            }
            if let Some(arr) = obj
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
            {
                for blk in arr {
                    match blk.get("type").and_then(Value::as_str) {
                        Some("tool_use" | "server_tool_use") => {
                            if let Some(id) = blk.get("id").and_then(Value::as_str) {
                                seen_use.insert(id.trim().to_string());
                            }
                        }
                        Some("tool_result") => {
                            if let Some(id) = blk
                                .get("tool_use_id")
                                .or_else(|| blk.get("toolUseId"))
                                .and_then(Value::as_str)
                            {
                                seen_res.insert(id.trim().to_string());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    let paired_tools: HashSet<String> = seen_use.intersection(&seen_res).cloned().collect();
    let mut merged_aliases: Vec<String> = aliases.iter().map(|s| (*s).to_string()).collect();
    merged_aliases.extend(old_sids);

    // Pass 2 (streaming): scrub, drop disallowed rows, re-anchor dangling UUIDs, write output.
    let mut tool_map = HashMap::new();
    let mut uuid_map = HashMap::new();
    let mut kept_orig_uuids = HashSet::new();
    let mut last_kept_mapped_uuid: Option<String> = None;
    let mut kept_turns = 0usize;

    let write_res = (|| -> io::Result<()> {
        let reader = BufReader::new(File::open(source_jsonl)?);
        let mut writer = BufWriter::new(File::create(&dest_path)?);
        for ln in reader.lines() {
            let line = ln?;
            if line.trim().is_empty() {
                continue;
            }
            let Ok(mut obj) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let rec_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if FORK_DROP_RECORD_TYPES.contains(&rec_type.as_str()) {
                continue;
            }
            if rec_type == "attachment" {
                let att = obj.get("attachment");
                let att_type = att
                    .and_then(|a| a.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if FORK_DROP_ATTACHMENT_TYPES.contains(&att_type)
                    || att.is_some_and(|a| {
                        a.get("scratchpadDirectory").is_some() || a.get("userEmail").is_some()
                    })
                {
                    continue;
                }
            }
            if obj
                .get("isApiErrorMessage")
                .or_else(|| obj.get("is_api_error_message"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                continue;
            }
            let msg_model = obj
                .get("message")
                .and_then(|m| m.get("model"))
                .or_else(|| obj.get("model"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if msg_model.trim() == "<synthetic>" {
                continue;
            }
            if is_pure_local_slash_exit_row(&obj) {
                continue;
            }
            if rec_type == "user" || rec_type == "assistant" {
                if let Some(arr) = obj
                    .get_mut("message")
                    .and_then(|m| m.get_mut("content"))
                    .and_then(Value::as_array_mut)
                {
                    arr.retain(|blk| match blk.get("type").and_then(Value::as_str) {
                        Some("thinking" | "redacted_thinking") => false,
                        Some("tool_use" | "server_tool_use") => blk
                            .get("id")
                            .and_then(Value::as_str)
                            .is_some_and(|id| paired_tools.contains(id.trim())),
                        Some("tool_result") => blk
                            .get("tool_use_id")
                            .or_else(|| blk.get("toolUseId"))
                            .and_then(Value::as_str)
                            .is_some_and(|id| paired_tools.contains(id.trim())),
                        _ => true,
                    });
                    if arr.is_empty() {
                        continue;
                    }
                }
            }
            let orig_uuid = obj
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let orig_parent = obj
                .get("parentUuid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let orig_logical = obj
                .get("logicalParentUuid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let orig_src_tool_ast = obj
                .get("sourceToolAssistantUUID")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let orig_leaf = obj
                .get("leafUuid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let orig_last_row = obj
                .get("lastRowUuid")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();

            let parent_kept = !orig_parent.is_empty() && kept_orig_uuids.contains(&orig_parent.to_ascii_lowercase());
            let logical_kept = !orig_logical.is_empty() && kept_orig_uuids.contains(&orig_logical.to_ascii_lowercase());
            let src_ast_kept = !orig_src_tool_ast.is_empty() && kept_orig_uuids.contains(&orig_src_tool_ast.to_ascii_lowercase());
            let leaf_kept = !orig_leaf.is_empty() && kept_orig_uuids.contains(&orig_leaf.to_ascii_lowercase());
            let last_row_kept = !orig_last_row.is_empty() && kept_orig_uuids.contains(&orig_last_row.to_ascii_lowercase());

            let mut cleaned = sanitize_fork_node(
                obj,
                &merged_aliases,
                "",
                &mut tool_map,
                &mut uuid_map,
                &new_id,
            );
            if let Some(m) = cleaned.as_object_mut() {
                let reanchor = |map: &mut Map<String, Value>, key: &str, was_kept: bool, had_orig: bool, last: &Option<String>| {
                    if had_orig && !was_kept && map.contains_key(key) {
                        match last {
                            Some(u) => map.insert(key.to_string(), Value::String(u.clone())),
                            None => map.insert(key.to_string(), Value::Null),
                        };
                    }
                };
                reanchor(m, "parentUuid", parent_kept, !orig_parent.is_empty(), &last_kept_mapped_uuid);
                reanchor(m, "logicalParentUuid", logical_kept, !orig_logical.is_empty(), &last_kept_mapped_uuid);
                reanchor(m, "leafUuid", leaf_kept, !orig_leaf.is_empty(), &last_kept_mapped_uuid);
                reanchor(m, "lastRowUuid", last_row_kept, !orig_last_row.is_empty(), &last_kept_mapped_uuid);
                if !orig_src_tool_ast.is_empty() && !src_ast_kept {
                    m.remove("sourceToolAssistantUUID");
                }
                if !orig_uuid.is_empty() {
                    kept_orig_uuids.insert(orig_uuid.to_ascii_lowercase());
                }
                if let Some(mapped_u) = m.get("uuid").and_then(Value::as_str) {
                    if !mapped_u.is_empty() {
                        last_kept_mapped_uuid = Some(mapped_u.to_string());
                    }
                }
            }
            let encoded = serde_json::to_vec(&cleaned)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
            writer.write_all(&encoded)?;
            writer.write_all(b"\n")?;
            if rec_type == "user" || rec_type == "assistant" {
                kept_turns += 1;
            }
        }
        writer.flush()
    })();

    if write_res.is_err() || kept_turns == 0 {
        let _ = fs::remove_file(&dest_path);
        return None;
    }
    if let Some(app_dir) = app_data_dir {
        let _ = register_fork_ignore_session(app_dir, &new_id);
    }
    Some(ForkTranscriptResult {
        session_id: new_id,
        path: dest_path,
        kept_turns,
    })
}

// ============================================================================
// 4. relay-live v2 (Win32 FILETIME), RelayState FSM & rich status dashboard
// ============================================================================

#[cfg(windows)]
mod win32_times {
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetProcessTimes(
            handle: *mut core::ffi::c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }

    pub fn process_start_filetime(pid: u32) -> Option<u64> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut creation = FileTime { low: 0, high: 0 };
            let mut exit = FileTime { low: 0, high: 0 };
            let mut kernel = FileTime { low: 0, high: 0 };
            let mut user = FileTime { low: 0, high: 0 };
            let ok = GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user);
            let _ = CloseHandle(handle);
            if ok == 0 {
                return None;
            }
            let ft = ((creation.high as u64) << 32) | (creation.low as u64);
            (ft > 0).then_some(ft)
        }
    }
}

pub(crate) fn process_start_filetime(pid: u32) -> Option<u64> {
    #[cfg(windows)]
    {
        win32_times::process_start_filetime(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

pub(crate) fn write_relay_live_state(
    app_data_dir: &Path,
    threshold_pct: u32,
    child_pid: Option<u32>,
    sweep_stale: bool,
) -> Option<PathBuf> {
    if let Ok(meta) = fs::symlink_metadata(app_data_dir) {
        if is_reparse_or_symlink(&meta) {
            return None;
        }
    }
    let live_dir = app_data_dir.join("relay-live");
    if let Ok(meta) = fs::symlink_metadata(&live_dir) {
        if !meta.is_dir() || is_reparse_or_symlink(&meta) {
            return None;
        }
    } else if fs::create_dir_all(&live_dir).is_err() {
        return None;
    }
    if sweep_stale {
        if let Ok(rd) = fs::read_dir(&live_dir) {
            let now = SystemTime::now();
            for entry in rd.flatten() {
                let p = entry.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with("relay-") || !name.ends_with(".json") {
                    continue;
                }
                if let Ok(meta) = fs::symlink_metadata(&p) {
                    if meta.is_file() && !is_reparse_or_symlink(&meta) {
                        if let Ok(modified) = meta.modified() {
                            if now.duration_since(modified).is_ok_and(|d| d.as_secs() > RELAY_LIVE_STALE_SEC) {
                                let _ = fs::remove_file(&p);
                            }
                        }
                    }
                }
            }
        }
    }
    let relay_pid = std::process::id();
    let relay_ft = process_start_filetime(relay_pid);
    let child_ft = child_pid.and_then(process_start_filetime);
    let live_path = live_dir.join(format!("relay-{relay_pid}.json"));
    let payload = json!({
        "schema": 1,
        "relay_pid": relay_pid,
        "relay_start_filetime": relay_ft,
        "child_pid": child_pid,
        "child_start_filetime": child_ft,
        "threshold_pct": threshold_pct,
        "updated_at_sec": now_unix_sec(),
    });
    write_atomic_json(&live_path, &payload).ok().map(|()| live_path)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SwitchReason {
    ProactiveThreshold,
    RateLimit,
    AuthFailure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelayState {
    Running,
    WaitingExternalWorker {
        reason: SwitchReason,
        started_at_sec: u64,
    },
    Exiting {
        reason: SwitchReason,
        sent_exit: bool,
        sent_bg_choice: bool,
        attempts: u32,
        cooked_started_at_sec: Option<u64>,
        has_confirmed_bg_modal: bool,
    },
    Switching {
        reason: SwitchReason,
    },
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelayEvent {
    ProactiveTriggered {
        has_external_worker: bool,
        has_confirmed_bg_modal: bool,
        now_sec: u64,
    },
    FatalSignal {
        reason: SwitchReason, // RateLimit or AuthFailure
        has_external_worker: bool,
        has_confirmed_bg_modal: bool,
        now_sec: u64,
    },
    Tick {
        console_raw_mode: bool,
        has_external_worker: bool,
        has_confirmed_bg_modal: bool,
        now_sec: u64,
        cooked_timeout_sec: u64,
        external_timeout_sec: u64,
    },
    ChildExited,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelayEffect {
    SendPhasedExit,
    SendBackgroundChoice,
    LogWaitingExternalWorker,
    LogCookedModeTimeout,
    TriggerAccountSwitch(SwitchReason),
    Finish,
}

/// Pure, side-effect-free transition function for the relay lifecycle FSM.
/// Guarantees: (1) fatal signals preempt proactive wrap-up, (2) external worker deferral is
/// bounded, (3) cooked mode times out cleanly without injecting into a shell prompt, and
/// (4) blind `'2' + Enter` is emitted ONLY when `has_confirmed_bg_modal` is true.
pub(crate) fn step_relay(state: &mut RelayState, event: RelayEvent) -> Vec<RelayEffect> {
    let mut effects = Vec::new();
    match event {
        RelayEvent::ChildExited => {
            *state = match state.clone() {
                RelayState::WaitingExternalWorker { reason, .. }
                | RelayState::Exiting { reason, .. }
                | RelayState::Switching { reason } => {
                    effects.push(RelayEffect::TriggerAccountSwitch(reason.clone()));
                    RelayState::Switching { reason }
                }
                RelayState::Running | RelayState::Stopped => {
                    effects.push(RelayEffect::Finish);
                    RelayState::Stopped
                }
            };
        }
        RelayEvent::FatalSignal {
            reason,
            has_external_worker,
            has_confirmed_bg_modal,
            now_sec,
        } => {
            if matches!(state, RelayState::Switching { .. } | RelayState::Stopped) {
                return effects;
            }
            if has_external_worker {
                *state = RelayState::WaitingExternalWorker {
                    reason,
                    started_at_sec: now_sec,
                };
                effects.push(RelayEffect::LogWaitingExternalWorker);
            } else {
                *state = RelayState::Exiting {
                    reason,
                    sent_exit: false,
                    sent_bg_choice: false,
                    attempts: 0,
                    cooked_started_at_sec: None,
                    has_confirmed_bg_modal,
                };
            }
        }
        RelayEvent::ProactiveTriggered {
            has_external_worker,
            has_confirmed_bg_modal,
            now_sec,
        } => {
            if !matches!(state, RelayState::Running) {
                return effects;
            }
            if has_external_worker {
                *state = RelayState::WaitingExternalWorker {
                    reason: SwitchReason::ProactiveThreshold,
                    started_at_sec: now_sec,
                };
                effects.push(RelayEffect::LogWaitingExternalWorker);
            } else {
                *state = RelayState::Exiting {
                    reason: SwitchReason::ProactiveThreshold,
                    sent_exit: false,
                    sent_bg_choice: false,
                    attempts: 0,
                    cooked_started_at_sec: None,
                    has_confirmed_bg_modal,
                };
            }
        }
        RelayEvent::Tick {
            console_raw_mode,
            has_external_worker,
            has_confirmed_bg_modal,
            now_sec,
            cooked_timeout_sec,
            external_timeout_sec,
        } => {
            let eff_cooked = if cooked_timeout_sec == 0 {
                DEFAULT_COOKED_TIMEOUT_SEC
            } else {
                cooked_timeout_sec
            };
            let eff_ext = if external_timeout_sec == 0 {
                DEFAULT_EXTERNAL_WORKER_TIMEOUT_SEC
            } else {
                external_timeout_sec
            };
            match state {
                RelayState::WaitingExternalWorker {
                    reason,
                    started_at_sec,
                } => {
                    let timed_out = now_sec.saturating_sub(*started_at_sec) >= eff_ext;
                    if !has_external_worker || timed_out {
                        *state = RelayState::Exiting {
                            reason: reason.clone(),
                            sent_exit: false,
                            sent_bg_choice: false,
                            attempts: 0,
                            cooked_started_at_sec: None,
                            has_confirmed_bg_modal,
                        };
                    }
                }
                RelayState::Exiting {
                    sent_exit,
                    sent_bg_choice,
                    attempts,
                    cooked_started_at_sec,
                    has_confirmed_bg_modal: bg_flag,
                    ..
                } => {
                    if has_confirmed_bg_modal {
                        *bg_flag = true;
                    }
                    if !console_raw_mode {
                        let start = *cooked_started_at_sec.get_or_insert(now_sec);
                        if now_sec.saturating_sub(start) >= eff_cooked {
                            effects.push(RelayEffect::LogCookedModeTimeout);
                        }
                        return effects;
                    }
                    *cooked_started_at_sec = None;
                    if !*sent_exit && *attempts < 6 {
                        *attempts += 1;
                        *sent_exit = true;
                        *sent_bg_choice = false;
                        effects.push(RelayEffect::SendPhasedExit);
                    } else if *sent_exit && !*sent_bg_choice {
                        *sent_bg_choice = true;
                        if *bg_flag {
                            effects.push(RelayEffect::SendBackgroundChoice);
                        }
                    }
                }
                RelayState::Running | RelayState::Switching { .. } | RelayState::Stopped => {}
            }
        }
    }
    effects
}

// ============================================================================
// 5. Enriched pure-local `cr -Status` dashboard (including Prompt Cache TTL)
// ============================================================================

#[derive(Clone, Debug)]
pub(crate) struct DashboardAccountRow {
    pub label: String,
    pub is_current: bool,
    pub used_5h: Option<u32>,
    pub used_7d: Option<u32>,
    pub cooldown_remaining_sec: u64,
    pub banned: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct StatusDashboardInput {
    pub accounts: Vec<DashboardAccountRow>,
    pub last_switch_from: Option<String>,
    pub last_switch_to: Option<String>,
    pub last_switch_reason: Option<String>,
    pub last_switch_age_sec: Option<u64>,
    pub last_request_ts_sec: Option<u64>,
    pub now_sec: u64,
}

pub(crate) fn format_compact_duration(sec: u64) -> String {
    if sec >= 3600 {
        format!("{}h {}m", sec / 3600, (sec % 3600) / 60)
    } else if sec >= 60 {
        format!("{}m {:02}s", sec / 60, sec % 60)
    } else {
        format!("{sec}s")
    }
}

pub(crate) fn prompt_cache_warmth_label(last_request_ts_sec: Option<u64>, now_sec: u64) -> String {
    let Some(ts) = last_request_ts_sec.filter(|&t| t > 0 && t <= now_sec) else {
        return "COLD (no recent turn)".to_string();
    };
    let elapsed = now_sec - ts;
    if elapsed >= PROMPT_CACHE_TTL_SEC {
        format!("COLD (expired {} ago)", format_compact_duration(elapsed - PROMPT_CACHE_TTL_SEC))
    } else {
        let rem = PROMPT_CACHE_TTL_SEC - elapsed;
        let tier = if rem > 120 { "HOT" } else { "WARM" };
        format!("{tier} ({} left in 5m TTL)", format_compact_duration(rem))
    }
}

pub(crate) fn format_rich_status_dashboard(input: &StatusDashboardInput) -> String {
    let mut lines = Vec::new();
    lines.push("[Claude-Local Relay Status]".to_string());
    lines.push(format!(
        "Prompt Cache: {}",
        prompt_cache_warmth_label(input.last_request_ts_sec, input.now_sec)
    ));
    if let (Some(from), Some(to), Some(reason)) = (
        input.last_switch_from.as_deref(),
        input.last_switch_to.as_deref(),
        input.last_switch_reason.as_deref(),
    ) {
        let age = input
            .last_switch_age_sec
            .map(|s| format!(" ({} ago)", format_compact_duration(s)))
            .unwrap_or_default();
        lines.push(format!("Last Switch: {from} -> {to} [{reason}]{age}"));
    }
    for acc in &input.accounts {
        let marker = if acc.is_current { "*" } else { " " };
        let u5 = acc
            .used_5h
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "-".into());
        let u7 = acc
            .used_7d
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "-".into());
        let mut status = String::new();
        if acc.banned {
            status.push_str(" [BANNED]");
        } else if acc.cooldown_remaining_sec > 0 {
            status.push_str(&format!(
                " [cooldown {}]",
                format_compact_duration(acc.cooldown_remaining_sec)
            ));
        }
        lines.push(format!("{marker} {:<20} 5h={u5:<4} 7d={u7:<4}{status}", acc.label));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cl-relay-engine-{tag}-{}-{}",
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn tail_reader_tags_oversized_single_line_and_classifier_fails_closed() {
        let dir = temp_dir("tail");
        let p = dir.join("huge.jsonl");
        let huge = format!(
            "{{\"type\":\"assistant\",\"isApiErrorMessage\":true,\"message\":{{\"content\":\"{} rate_limit_error authentication_error\"}}}}\n",
            "a".repeat(4 * 1024 * 1024 + 4096)
        );
        fs::write(&p, huge).unwrap();
        let lines = read_jsonl_tail_lines(&p, 0, 10);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].truncated);
        assert_eq!(classify_jsonl_tail(&lines), TranscriptSignal::None);

        let clean = dir.join("small.jsonl");
        fs::write(
            &clean,
            "{\"type\":\"assistant\",\"isApiErrorMessage\":true,\"error\":\"rate_limit\",\"message\":{\"content\":\"You've hit your limit\"}}\n",
        )
        .unwrap();
        assert_eq!(
            classify_jsonl_tail(&read_jsonl_tail_lines(&clean, 0, 10)),
            TranscriptSignal::RateLimit
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn no_proxy_guard_blocks_trailing_dot_parent_domain_and_as399358_cidrs() {
        assert!(is_no_proxy_safe("localhost,127.0.0.1,::1,192.168.0.0/16"));
        assert!(!is_no_proxy_safe("localhost:8080,127.0.0.1"));
        assert!(!is_no_proxy_safe("localhost,127.0.0.1,claude.ai."));
        assert!(!is_no_proxy_safe("localhost,127.0.0.1,cloudflare.net"));
        assert!(!is_no_proxy_safe("localhost,127.0.0.1,160.79.104.5"));
        assert!(!is_no_proxy_safe("localhost,127.0.0.1,153.61.208.0/24"));
        let merged = merge_safe_no_proxy(&["claude.ai.,160.79.104.5,corp.internal"]);
        assert!(!merged.contains("claude.ai"));
        assert!(!merged.contains("160.79.104.5"));
        assert!(merged.contains("corp.internal"));
        assert_eq!(
            canonical_proxy_endpoint_key("http://localhost:7899/"),
            canonical_proxy_endpoint_key("http://127.0.0.1:7899")
        );

        let mut extra = BTreeMap::new();
        extra.insert("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(), "1".into());
        extra.insert("CLAUDE_LOCAL_RELAY_ACTIVE".into(), "1".into());
        let settings = build_ephemeral_relay_settings("http://127.0.0.1:7899", &[], &extra);
        let env = settings["env"].as_object().unwrap();
        assert_eq!(env["HTTPS_PROXY"], "http://127.0.0.1:7899");
        assert_eq!(env["DISABLE_FEEDBACK_COMMAND"], "1");
        assert!(!env.contains_key("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"));
        assert!(!env.contains_key("CLAUDE_LOCAL_RELAY_ACTIVE"));
    }

    #[test]
    fn fork_rewriter_scrubs_secrets_reanchors_uuids_and_registers_ignore() {
        let dir = temp_dir("fork");
        let app_data = dir.join("appdata");
        let src = dir.join("52282a34-c890-4e44-8911-48094d6dfd7f.jsonl");
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.sigpart";
        let hex64 = "a1b2c3d4".repeat(8);
        let hex32 = "deadbeef".repeat(4);
        let rows = [
            json!({"type": "attachment", "attachment": {"type": "environment", "scratchpadDirectory": "C:\\Users\\Alice\\Temp"}}),
            json!({
                "type": "user",
                "uuid": "11111111-1111-4111-8111-111111111111",
                "parentUuid": null,
                "logicalParentUuid": "99999999-9999-4999-8999-999999999999",
                "sourceToolAssistantUUID": "88888888-8888-4888-8888-888888888888",
                "shapeHash": "LEAK_SHAPE",
                "sessionId": "52282a34-c890-4e44-8911-48094d6dfd7f",
                "message": {"role": "user", "content": format!("sk-ant-api03-SECRET Bearer abcdef12345678 {jwt} {hex64} {hex32} C:\\Users\\Alice\\a.txt /home/alice/b.txt mail@example.invalid AcctAlpha")},
            }),
            json!({
                "type": "user",
                "uuid": "22222222-2222-4222-8222-222222222222",
                "parentUuid": "11111111-1111-4111-8111-111111111111",
                "message": {"role": "user", "content": "<command-name>/exit</command-name>"},
            }),
            json!({
                "type": "assistant",
                "uuid": "33333333-3333-4333-8333-333333333333",
                "parentUuid": "22222222-2222-4222-8222-222222222222",
                "logicalParentUuid": "77777777-7777-4777-8777-777777777777",
                "message": {"id": "msg_01DROP", "role": "assistant", "content": [
                    {"type": "thinking", "thinking": "hidden", "signature": "SIG"},
                    {"type": "text", "text": "ok"},
                    {"type": "tool_use", "id": "toolu_01UNPAIRED123456", "name": "Read", "input": {}},
                ]},
            }),
        ];
        fs::write(
            &src,
            rows.iter().map(Value::to_string).collect::<Vec<_>>().join("\n") + "\n",
        )
        .unwrap();

        let res = rewrite_fork_transcript(&src, Some(&app_data), &["AcctAlpha"]).expect("fork ok");
        assert_eq!(res.kept_turns, 2);
        let text = fs::read_to_string(&res.path).unwrap();
        for leak in [
            "sk-ant-api03-SECRET",
            "abcdef12345678",
            jwt,
            &hex64,
            &hex32,
            "Alice",
            "alice",
            "mail@example.invalid",
            "AcctAlpha",
            "LEAK_SHAPE",
            "52282a34-c890-4e44-8911-48094d6dfd7f",
            "toolu_01UNPAIRED123456",
            "scratchpadDirectory",
            "/exit",
        ] {
            assert!(!text.contains(leak), "fork leaked {leak:?}");
        }
        let out_rows: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(out_rows.len(), 2);
        assert!(out_rows[0]["logicalParentUuid"].is_null());
        assert!(out_rows[0].get("sourceToolAssistantUUID").is_none());
        assert_eq!(out_rows[1]["parentUuid"], out_rows[0]["uuid"]);
        assert_eq!(out_rows[1]["logicalParentUuid"], out_rows[0]["uuid"]);

        let reg: Value = serde_json::from_str(
            &fs::read_to_string(app_data.join("handoff/fork-ignore-sessions.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(reg["schema"], 1);
        assert_eq!(reg["entries"][0]["session_id"], res.session_id);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn relay_live_state_fsm_and_rich_dashboard() {
        let dir = temp_dir("live-fsm");
        let p = write_relay_live_state(&dir, 90, Some(std::process::id()), true).expect("live");
        let obj: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(obj["schema"], 1);
        assert_eq!(obj["threshold_pct"], 90);
        #[cfg(windows)]
        {
            assert!(obj["relay_start_filetime"].as_u64().unwrap() > 130_000_000_000_000_000);
            assert!(obj["child_start_filetime"].as_u64().unwrap() > 130_000_000_000_000_000);
        }

        // FSM: fatal signal preempts proactive wrap-up; no blind '2' without confirmed modal; cooked mode times out.
        let mut st = RelayState::Running;
        assert!(step_relay(
            &mut st,
            RelayEvent::ProactiveTriggered {
                has_external_worker: false,
                has_confirmed_bg_modal: false,
                now_sec: 100,
            }
        )
        .is_empty());
        assert!(step_relay(
            &mut st,
            RelayEvent::FatalSignal {
                reason: SwitchReason::RateLimit,
                has_external_worker: false,
                has_confirmed_bg_modal: false,
                now_sec: 101,
            }
        )
        .is_empty());
        assert_eq!(
            step_relay(
                &mut st,
                RelayEvent::Tick {
                    console_raw_mode: true,
                    has_external_worker: false,
                    has_confirmed_bg_modal: false,
                    now_sec: 102,
                    cooked_timeout_sec: 15,
                    external_timeout_sec: 300,
                }
            ),
            vec![RelayEffect::SendPhasedExit]
        );
        // Without confirmed bg modal, next tick emits NO blind SendBackgroundChoice.
        assert!(step_relay(
            &mut st,
            RelayEvent::Tick {
                console_raw_mode: true,
                has_external_worker: false,
                has_confirmed_bg_modal: false,
                now_sec: 104,
                cooked_timeout_sec: 15,
                external_timeout_sec: 300,
            }
        )
        .is_empty());
        assert_eq!(
            step_relay(&mut st, RelayEvent::ChildExited),
            vec![RelayEffect::TriggerAccountSwitch(SwitchReason::RateLimit)]
        );

        // Cooked mode timeout test.
        let mut st_cook = RelayState::Exiting {
            reason: SwitchReason::ProactiveThreshold,
            sent_exit: false,
            sent_bg_choice: false,
            attempts: 0,
            cooked_started_at_sec: None,
            has_confirmed_bg_modal: false,
        };
        assert!(step_relay(
            &mut st_cook,
            RelayEvent::Tick {
                console_raw_mode: false,
                has_external_worker: false,
                has_confirmed_bg_modal: false,
                now_sec: 100,
                cooked_timeout_sec: 15,
                external_timeout_sec: 300,
            }
        )
        .is_empty());
        assert_eq!(
            step_relay(
                &mut st_cook,
                RelayEvent::Tick {
                    console_raw_mode: false,
                    has_external_worker: false,
                    has_confirmed_bg_modal: false,
                    now_sec: 116,
                    cooked_timeout_sec: 15,
                    external_timeout_sec: 300,
                }
            ),
            vec![RelayEffect::LogCookedModeTimeout]
        );

        // Rich dashboard formatting.
        let dash = format_rich_status_dashboard(&StatusDashboardInput {
            accounts: vec![
                DashboardAccountRow {
                    label: "Acct-One".into(),
                    is_current: true,
                    used_5h: Some(82),
                    used_7d: Some(40),
                    cooldown_remaining_sec: 0,
                    banned: false,
                },
                DashboardAccountRow {
                    label: "Acct-Two".into(),
                    is_current: false,
                    used_5h: Some(100),
                    used_7d: Some(60),
                    cooldown_remaining_sec: 185,
                    banned: false,
                },
            ],
            last_switch_from: Some("Acct-Prev".into()),
            last_switch_to: Some("Acct-One".into()),
            last_switch_reason: Some("rate_limited".into()),
            last_switch_age_sec: Some(90),
            last_request_ts_sec: Some(960),
            now_sec: 1000,
        });
        assert!(dash.contains("HOT (4m 20s left in 5m TTL)"));
        assert!(dash.contains("Last Switch: Acct-Prev -> Acct-One [rate_limited] (1m 30s ago)"));
        assert!(dash.contains("[cooldown 3m 05s]"));
        let _ = fs::remove_dir_all(dir);
    }
}
