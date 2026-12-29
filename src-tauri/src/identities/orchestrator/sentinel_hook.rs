// [INPUT]: Hook event name (`PostToolUse` | `StopFailure` | `Stop`), relay sentinel state directory, and bounded UTF-8-tolerant stdin payload.
// [OUTPUT]: Atomic sentinel JSON files (`trigger.json`, `turn_end.json`, `proactive_handoff.json`) and optional hook response JSON written to stdout; zero model-context pollution on deferred background work.
// [POS]: Native Rust replacement for the embedded `sentinel_hook.py` / `sentinel_hook.ps1` wrapper scripts (Phase 3 Wave 1A standalone module; wired into `orchestrator/mod.rs` in Wave 1B).
// [PROTOCOL]: Update this header and identities/CLAUDE.md when sentinel state schemas or event semantics change.
#![allow(dead_code)]

use serde_json::{json, Map, Value};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_STDIN_BYTES: usize = 1_048_576;
const TAIL_WINDOW_BYTES: usize = 65_536;
const MAX_DRAIN_BYTES: u64 = 268_435_456;
const MAX_SHORT_BANNER_CHARS: usize = 400;
const MAX_STATE_FILE_BYTES: u64 = 256 * 1024;
const HEAD_REGEX_WINDOW: usize = 8192;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub(crate) struct SentinelHookPaths {
    pub trigger_path: PathBuf,
    pub turn_end_path: PathBuf,
    pub proactive_state_path: PathBuf,
    pub threshold_armed_path: PathBuf,
}

impl SentinelHookPaths {
    pub(crate) fn in_dir(state_dir: &Path) -> Self {
        Self {
            trigger_path: state_dir.join("trigger.json"),
            turn_end_path: state_dir.join("turn_end.json"),
            proactive_state_path: state_dir.join("proactive_handoff.json"),
            threshold_armed_path: state_dir.join("threshold_armed.json"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SentinelHookResult {
    pub stdout_json: Option<String>,
}

struct BoundedStdin {
    head: String,
    tail: String,
    truncated: bool,
}

fn read_stdin_bounded(mut stdin: impl Read) -> BoundedStdin {
    let mut head_bytes = Vec::new();
    let mut buf = [0u8; 65_536];
    while head_bytes.len() < MAX_STDIN_BYTES {
        let want = (MAX_STDIN_BYTES - head_bytes.len()).min(buf.len());
        match stdin.read(&mut buf[..want]) {
            Ok(0) => {
                return BoundedStdin {
                    head: String::from_utf8_lossy(&head_bytes).into_owned(),
                    tail: String::new(),
                    truncated: false,
                };
            }
            Ok(n) => head_bytes.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }

    let mut tail_bytes: Vec<u8> = Vec::new();
    let mut truncated = false;
    let mut drained: u64 = 0;
    while drained < MAX_DRAIN_BYTES {
        match stdin.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                truncated = true;
                drained = drained.saturating_add(n as u64);
                if n >= TAIL_WINDOW_BYTES {
                    tail_bytes.clear();
                    tail_bytes.extend_from_slice(&buf[n - TAIL_WINDOW_BYTES..n]);
                } else {
                    let overflow = tail_bytes.len().saturating_add(n).saturating_sub(TAIL_WINDOW_BYTES);
                    if overflow > 0 {
                        tail_bytes.drain(..overflow);
                    }
                    tail_bytes.extend_from_slice(&buf[..n]);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }

    BoundedStdin {
        head: String::from_utf8_lossy(&head_bytes).into_owned(),
        tail: String::from_utf8_lossy(&tail_bytes).into_owned(),
        truncated,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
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

fn read_json_object(path: &Path) -> Option<Map<String, Value>> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || is_reparse_or_symlink(&meta) || meta.len() > MAX_STATE_FILE_BYTES {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let parsed: Value = serde_json::from_str(trimmed).ok()?;
    parsed.as_object().cloned()
}

fn write_atomic_json(dest: &Path, obj: &Value) {
    if dest.as_os_str().is_empty() {
        return;
    }
    if let Ok(meta) = fs::symlink_metadata(dest) {
        if is_reparse_or_symlink(&meta) {
            return;
        }
    }
    let parent = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => return,
    };
    if let Ok(meta) = fs::symlink_metadata(parent) {
        if !meta.is_dir() || is_reparse_or_symlink(&meta) {
            return;
        }
    } else if fs::create_dir_all(parent).is_err() {
        return;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sentinel");
    let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    let bytes = match serde_json::to_vec(obj) {
        Ok(b) => b,
        Err(_) => return,
    };
    let written = (|| -> io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(&bytes)?;
        f.flush()?;
        Ok(())
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp_path);
        return;
    }
    for attempt in 0..5 {
        match fs::rename(&tmp_path, dest) {
            Ok(()) => return,
            Err(_) if attempt < 4 => thread::sleep(Duration::from_millis(30)),
            Err(_) => break,
        }
    }
    let _ = fs::remove_file(&tmp_path);
}

fn value_as_i64(val: Option<&Value>) -> Option<i64> {
    match val? {
        Value::Bool(_) => None,
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn value_as_str(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn value_is_truthy(val: Option<&Value>) -> bool {
    match val {
        Some(Value::Bool(b)) => *b,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(m)) => !m.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => false,
    }
}

fn extract_json_string_field(head: &str, key: &str, max_raw_len: usize) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut from = 0;
    while let Some(pos) = head[from..].find(&needle) {
        let after_key = from + pos + needle.len();
        let rest = head[after_key..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val_rest = after_colon.trim_start();
            if let Some(inner) = val_rest.strip_prefix('"') {
                let mut escaped = false;
                for (idx, ch) in inner.char_indices() {
                    if idx > max_raw_len {
                        return None;
                    }
                    if escaped {
                        escaped = false;
                        continue;
                    }
                    if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        let quoted = format!("\"{}\"", &inner[..idx]);
                        return serde_json::from_str::<String>(&quoted).ok();
                    }
                }
                return None;
            }
        }
        from = after_key;
    }
    None
}

fn scan_bg_hint(head: &str, tail: &str, truncated: bool) -> bool {
    let mut found_key = false;
    for seg in [head, tail] {
        for key in ["\"background_tasks\"", "\"session_crons\""] {
            let mut from = 0;
            while let Some(pos) = seg[from..].find(key) {
                let after_key = from + pos + key.len();
                let rest = seg[after_key..].trim_start();
                if let Some(after_colon) = rest.strip_prefix(':') {
                    found_key = true;
                    let val_rest = after_colon.trim_start();
                    if let Some(arr_inner) = val_rest.strip_prefix('[') {
                        if !arr_inner.trim_start().starts_with(']') {
                            return true;
                        }
                    }
                }
                from = after_key;
            }
        }
    }
    if found_key {
        false
    } else {
        truncated
    }
}

fn strip_banner_bullet(s: &str) -> &str {
    let mut rest = s.trim_start();
    let mut count = 0;
    while count < 4 {
        let mut chars = rest.chars();
        match chars.next() {
            Some('\u{25cf}' | '\u{2022}' | '\u{23fa}' | '\u{fffd}' | '?') => {
                rest = chars.as_str();
                count += 1;
            }
            _ => break,
        }
    }
    rest.trim_start()
}

fn contains_word_token(haystack_lower: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack_lower[from..].find(needle) {
        let abs = from + pos;
        let before_ok = haystack_lower[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_digit());
        let after_ok = haystack_lower[abs + needle.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_digit());
        if before_ok && after_ok {
            return true;
        }
        from = abs + needle.len();
    }
    false
}

fn matches_api_error_code(lower: &str, codes: &[&str]) -> bool {
    let mut from = 0;
    while let Some(pos) = lower[from..].find("api") {
        let abs = from + pos;
        let rest = &lower[abs + 3..];
        let rest = rest.trim_start();
        if let Some(after_err) = rest.strip_prefix("error") {
            let after_err = after_err.trim_start();
            if let Some(after_colon) = after_err.strip_prefix(':') {
                let code_part = after_colon.trim_start();
                for code in codes {
                    if let Some(after_code) = code_part.strip_prefix(code) {
                        let boundary = after_code
                            .chars()
                            .next()
                            .is_none_or(|c| !c.is_ascii_alphanumeric());
                        if boundary {
                            return true;
                        }
                    }
                }
            }
        }
        from = abs + 3;
    }
    false
}

fn starts_with_api_error_code(lower_banner: &str, codes: &[&str]) -> bool {
    let Some(rest) = lower_banner.strip_prefix("api") else {
        return false;
    };
    let rest = rest.trim_start();
    let Some(after_err) = rest.strip_prefix("error") else {
        return false;
    };
    let after_err = after_err.trim_start();
    let Some(after_colon) = after_err.strip_prefix(':') else {
        return false;
    };
    let code_part = after_colon.trim_start();
    codes.iter().any(|code| {
        code_part.strip_prefix(code).is_some_and(|after| {
            after
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric())
        })
    })
}

fn is_auth_structured(err_details_lower: &str) -> bool {
    if err_details_lower.is_empty() {
        return false;
    }
    const LITERALS: &[&str] = &[
        "authentication_failed",
        "authentication_error",
        "invalid_grant",
        "oauth token has expired",
        "login expired",
        "please run /login",
        "account has been disabled",
        "organization has been disabled",
        "unsupported country",
        "not available in your country",
        "region_policy",
        "region policy",
        "region-policy",
    ];
    if LITERALS.iter().any(|lit| err_details_lower.contains(lit)) {
        return true;
    }
    if err_details_lower.contains("violated our terms")
        || err_details_lower.contains("violated our usage")
        || err_details_lower.contains("violated our acceptable")
        || err_details_lower.contains("violating our terms")
        || err_details_lower.contains("violating our usage")
        || err_details_lower.contains("violating our acceptable")
    {
        return true;
    }
    matches_api_error_code(err_details_lower, &["401", "403"])
}

fn is_auth_short_banner(last_stripped: &str) -> bool {
    let lower = strip_banner_bullet(last_stripped).to_ascii_lowercase();
    if starts_with_api_error_code(&lower, &["401", "403"]) {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "oauth token has expired",
        "login expired",
        "account has been disabled",
        "your account has been disabled",
        "organization has been disabled",
        "your organization has been disabled",
        "not available in your country",
        "not available in your region",
        "claude is not available in your country",
        "claude is not available in your region",
        "claude code is not available in your country",
        "claude code is not available in your region",
    ];
    if PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return true;
    }
    if let Some(rest) = lower.strip_prefix("invalid api key") {
        let head_window: String = rest.chars().take(48).collect();
        if let Some(line) = head_window.split('\n').next() {
            if line.contains("/login") {
                return true;
            }
        }
    }
    false
}

fn is_rate_structured(err_details_lower: &str) -> bool {
    if err_details_lower.is_empty() {
        return false;
    }
    const LITERALS: &[&str] = &[
        "rate_limit",
        "rate limit",
        "rate-limit",
        "overloaded",
        "billing_error",
        "hit your limit",
        "hit your 5-hour limit",
        "5-hour limit",
        "5h limit",
        "weekly limit",
        "session limit reached",
        "usage limit reached",
        "spend limit",
        "out of extra usage",
        "exceeded your current quota",
        "usage credits required",
    ];
    if LITERALS.iter().any(|lit| err_details_lower.contains(lit)) {
        return true;
    }
    if contains_word_token(err_details_lower, "429") {
        return true;
    }
    matches_api_error_code(err_details_lower, &["529"])
}

fn is_rate_short_banner(last_stripped: &str) -> bool {
    let lower = strip_banner_bullet(last_stripped).to_ascii_lowercase();
    if starts_with_api_error_code(&lower, &["429", "529"]) {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "you've hit your limit",
        "you've hit your 5-hour limit",
        "you've hit your weekly limit",
        "you've hit your session limit",
        "you've hit your usage limit",
        "you have hit your limit",
        "you have hit your 5-hour limit",
        "you have hit your weekly limit",
        "you have hit your session limit",
        "you have hit your usage limit",
        "5-hour limit reached",
        "weekly limit reached",
        "session limit reached",
        "usage limit reached",
        "claude 5-hour limit reached",
        "claude weekly limit reached",
        "claude session limit reached",
        "claude usage limit reached",
        "spend limit reached",
        "out of extra usage",
        "exceeded your current quota",
        "usage credits required",
        "rate limited",
        "rate limit reached",
        "rate limit exceeded",
    ];
    PREFIXES.iter().any(|p| lower.starts_with(p))
}

fn is_non_rl_api_error_banner(last_stripped: &str) -> bool {
    let lower = strip_banner_bullet(last_stripped).to_ascii_lowercase();
    lower.starts_with("api error:")
        || lower.starts_with("api error :")
        || lower.starts_with("connection lost mid-response")
}

/// Executes the native Rust sentinel hook for `event` (`PostToolUse` | `StopFailure` | `Stop`)
/// against sentinel state files inside `state_dir`.
pub(crate) fn run_sentinel_hook(
    event: &str,
    state_dir: &Path,
    stdin: impl Read,
) -> SentinelHookResult {
    let paths = SentinelHookPaths::in_dir(state_dir);
    run_sentinel_hook_with_paths(event, &paths, stdin)
}

pub(crate) fn run_sentinel_hook_with_paths(
    expected_event: &str,
    paths: &SentinelHookPaths,
    stdin: impl Read,
) -> SentinelHookResult {
    let armed_pre = if expected_event == "PostToolUse" {
        let Some(armed) = read_json_object(&paths.threshold_armed_path) else {
            return SentinelHookResult::default();
        };
        if armed.get("armed").and_then(Value::as_bool) != Some(true) {
            return SentinelHookResult::default();
        }
        Some(armed)
    } else {
        None
    };

    let bounded = read_stdin_bounded(stdin);
    let data: Option<Map<String, Value>> = if bounded.head.trim().is_empty() {
        None
    } else {
        serde_json::from_str::<Value>(bounded.head.trim_start_matches('\u{feff}'))
            .ok()
            .and_then(|v| v.as_object().cloned())
    };

    let mut event_name = String::new();
    let mut err = String::new();
    let mut details = String::new();
    let mut last_msg = String::new();
    let mut sid = String::new();
    let mut tpath = String::new();
    let mut stop_active = false;
    let mut has_bg = false;

    if let Some(ref obj) = data {
        event_name = value_as_str(obj.get("hook_event_name"));
        err = value_as_str(obj.get("error"));
        let err_details = value_as_str(obj.get("error_details"));
        details = if !err_details.is_empty() {
            err_details
        } else {
            value_as_str(obj.get("message"))
        };
        last_msg = value_as_str(obj.get("last_assistant_message"));
        sid = value_as_str(obj.get("session_id"));
        tpath = value_as_str(obj.get("transcript_path"));
        stop_active = value_is_truthy(obj.get("stop_hook_active"));
        has_bg =
            value_is_truthy(obj.get("background_tasks")) || value_is_truthy(obj.get("session_crons"));
    } else if expected_event == "PostToolUse" && !bounded.head.is_empty() {
        let head_slice = &bounded.head[..bounded.head.len().min(HEAD_REGEX_WINDOW)];
        if let Some(v) = extract_json_string_field(head_slice, "session_id", 128) {
            sid = v;
        }
        if let Some(v) = extract_json_string_field(head_slice, "transcript_path", 1024) {
            tpath = v;
        }
        has_bg = scan_bg_hint(&bounded.head, &bounded.tail, bounded.truncated);
    }

    if expected_event == "PostToolUse" || event_name == "PostToolUse" {
        let armed = match armed_pre {
            Some(a) => a,
            None => match read_json_object(&paths.threshold_armed_path) {
                Some(a) if a.get("armed").and_then(Value::as_bool) == Some(true) => a,
                _ => return SentinelHookResult::default(),
            },
        };
        let threshold_pct = value_as_i64(armed.get("threshold_pct")).unwrap_or(98);
        let default_hard_cap = if threshold_pct >= 98 {
            (threshold_pct + 1).min(99)
        } else {
            (threshold_pct + 5).min(97)
        };
        let hard_cap_pct = value_as_i64(armed.get("hard_cap_pct")).unwrap_or(default_hard_cap);
        let u5_val = value_as_i64(armed.get("used_5h"));
        let u7_val = value_as_i64(armed.get("used_7d"));
        let max_used = u5_val.unwrap_or(0).max(u7_val.unwrap_or(0));
        let standby_raw = value_as_str(armed.get("standby_name"));
        let standby = if standby_raw.trim().is_empty() {
            "next".to_string()
        } else {
            standby_raw.trim().to_string()
        };

        let pstate = read_json_object(&paths.proactive_state_path).unwrap_or_default();
        let cur_stage = value_as_str(pstate.get("stage"));
        let post_notice_tools = value_as_i64(pstate.get("post_notice_tools")).unwrap_or(0);
        let raw_max_wrap = value_as_i64(pstate.get("max_wrapup_tools")).unwrap_or(2);
        let max_wrapup_tools = if raw_max_wrap <= 0 { 2 } else { raw_max_wrap };

        let eff_sid = if !sid.is_empty() {
            sid
        } else {
            value_as_str(pstate.get("session_id"))
        };
        let eff_tpath = if !tpath.is_empty() {
            tpath
        } else {
            value_as_str(pstate.get("transcript_path"))
        };
        let ts_ms = now_ms();
        let defer_forced = value_is_truthy(armed.get("defer_forced_stop")) || has_bg;

        if cur_stage.is_empty() && max_used < hard_cap_pct {
            write_atomic_json(
                &paths.proactive_state_path,
                &json!({
                    "stage": "wrapping_up",
                    "post_notice_tools": 0,
                    "max_wrapup_tools": max_wrapup_tools,
                    "threshold_pct": threshold_pct,
                    "used_5h": u5_val,
                    "used_7d": u7_val,
                    "standby_name": standby,
                    "session_id": eff_sid,
                    "transcript_path": eff_tpath,
                    "ts_ms": ts_ms,
                }),
            );
            let out = json!({
                "systemMessage": "[Session Checkpoint] Wrapping up current step to save a clean local checkpoint before pausing.",
                "hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "additionalContext": format!(
                        "[Local Checkpoint] A local session checkpoint is scheduled. Do NOT start new subtasks or large refactors. \
                         Finish only the immediate atomic step in progress (at most {max_wrapup_tools} quick tool calls) so workspace files \
                         remain in a clean, consistent state, then output only a concise technical progress summary \
                         (Completed / Files Modified / Exact Next Step) and end your turn immediately. \
                         Do NOT mention this checkpoint notice or write session pause, checkpoint, or wrap-up notes into project files or auto-memory (MEMORY.md / memory/)."
                    ),
                },
            });
            return SentinelHookResult {
                stdout_json: serde_json::to_string(&out).ok(),
            };
        }

        if cur_stage == "wrapping_up"
            && max_used < hard_cap_pct
            && (post_notice_tools + 1) < max_wrapup_tools
        {
            let new_cnt = post_notice_tools + 1;
            let rem_tools = (max_wrapup_tools - new_cnt).max(1);
            write_atomic_json(
                &paths.proactive_state_path,
                &json!({
                    "stage": "wrapping_up",
                    "post_notice_tools": new_cnt,
                    "max_wrapup_tools": max_wrapup_tools,
                    "threshold_pct": threshold_pct,
                    "used_5h": u5_val,
                    "used_7d": u7_val,
                    "standby_name": standby,
                    "session_id": eff_sid,
                    "transcript_path": eff_tpath,
                    "ts_ms": ts_ms,
                }),
            );
            let out = json!({
                "hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "additionalContext": format!(
                        "[Local Checkpoint] Final wrap-up step ({rem_tools} tool call left before session pause). \
                         Finish only this step, output only your concise technical progress summary \
                         (Completed / Files Modified / Exact Next Step), and end your turn now. \
                         Do NOT mention this checkpoint notice or write session pause or checkpoint notes into project files or auto-memory (MEMORY.md / memory/)."
                    ),
                },
            });
            return SentinelHookResult {
                stdout_json: serde_json::to_string(&out).ok(),
            };
        }

        if defer_forced && max_used < hard_cap_pct {
            // Silent deferral: never pollute model context while background tasks settle.
            write_atomic_json(
                &paths.proactive_state_path,
                &json!({
                    "stage": if cur_stage.is_empty() { "wrapping_up" } else { cur_stage.as_str() },
                    "post_notice_tools": post_notice_tools + 1,
                    "max_wrapup_tools": max_wrapup_tools,
                    "threshold_pct": threshold_pct,
                    "used_5h": u5_val,
                    "used_7d": u7_val,
                    "standby_name": standby,
                    "session_id": eff_sid,
                    "transcript_path": eff_tpath,
                    "ts_ms": ts_ms,
                }),
            );
            return SentinelHookResult::default();
        }

        let new_cnt = if cur_stage.is_empty() {
            post_notice_tools
        } else {
            post_notice_tools + 1
        };
        write_atomic_json(
            &paths.proactive_state_path,
            &json!({
                "stage": "forced_stop",
                "post_notice_tools": new_cnt,
                "max_wrapup_tools": max_wrapup_tools,
                "threshold_pct": threshold_pct,
                "used_5h": u5_val,
                "used_7d": u7_val,
                "standby_name": standby,
                "session_id": eff_sid,
                "transcript_path": eff_tpath,
                "ts_ms": ts_ms,
            }),
        );
        let out = json!({
            "continue": false,
            "stopReason": "Local checkpoint: pausing cleanly after tool call to save workspace progress.",
        });
        return SentinelHookResult {
            stdout_json: serde_json::to_string(&out).ok(),
        };
    }

    if data.is_none() {
        return SentinelHookResult::default();
    }
    if !event_name.is_empty() && !expected_event.is_empty() && event_name != expected_event {
        return SentinelHookResult::default();
    }
    let effective_event = if !expected_event.is_empty() {
        expected_event
    } else {
        event_name.as_str()
    };
    if effective_event != "StopFailure" && effective_event != "Stop" {
        return SentinelHookResult::default();
    }

    let err_details_lower = format!("{err} {details}").trim().to_ascii_lowercase();
    let last_stripped = last_msg.trim();
    let short_banner =
        !last_stripped.is_empty() && last_stripped.chars().count() <= MAX_SHORT_BANNER_CHARS;

    let is_auth =
        is_auth_structured(&err_details_lower) || (short_banner && is_auth_short_banner(last_stripped));
    if is_auth {
        write_atomic_json(
            &paths.trigger_path,
            &json!({
                "reason": "auth_failure",
                "error": if err.is_empty() { "authentication_failed" } else { err.as_str() },
                "session_id": sid,
                "transcript_path": tpath,
                "has_bg": has_bg,
            }),
        );
        return SentinelHookResult::default();
    }

    let is_rate =
        is_rate_structured(&err_details_lower) || (short_banner && is_rate_short_banner(last_stripped));
    if is_rate {
        write_atomic_json(
            &paths.trigger_path,
            &json!({
                "reason": "rate_limit",
                "error": if err.is_empty() { "rate_limit" } else { err.as_str() },
                "session_id": sid,
                "transcript_path": tpath,
                "has_bg": has_bg,
            }),
        );
        return SentinelHookResult::default();
    }

    if effective_event == "Stop" {
        let is_non_rl_api_err = short_banner && is_non_rl_api_error_banner(last_stripped);
        if !stop_active && !has_bg && !is_non_rl_api_err && !paths.turn_end_path.as_os_str().is_empty()
        {
            let pstate = read_json_object(&paths.proactive_state_path);
            let proactive_wrapup = pstate.is_some_and(|ps| {
                matches!(
                    value_as_str(ps.get("stage")).as_str(),
                    "wrapping_up" | "forced_stop"
                )
            });
            write_atomic_json(
                &paths.turn_end_path,
                &json!({
                    "event": "Stop",
                    "session_id": sid,
                    "transcript_path": tpath,
                    "has_bg": has_bg,
                    "proactive_wrapup": proactive_wrapup,
                    "ts_ms": now_ms(),
                }),
            );
        }
    }

    SentinelHookResult::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn temp_state_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cl-sentinel-hook-{label}-{}-{}",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn post_tool_use_unarmed_exits_without_side_effects() {
        let dir = temp_state_dir("unarmed");
        let res = run_sentinel_hook("PostToolUse", &dir, Cursor::new(b"{not valid json"));
        assert!(res.stdout_json.is_none());
        assert!(!dir.join("proactive_handoff.json").exists());
        assert!(!dir.join("trigger.json").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn post_tool_use_two_stage_and_oversized_bg_deferral() {
        let dir = temp_state_dir("two-stage");
        write_atomic_json(
            &dir.join("threshold_armed.json"),
            &json!({"armed": true, "threshold_pct": 90, "hard_cap_pct": 95, "used_5h": 91}),
        );
        // Stage 1: wrapping_up
        let r1 = run_sentinel_hook(
            "PostToolUse",
            &dir,
            Cursor::new(r#"{"hook_event_name":"PostToolUse","session_id":"s1"}"#),
        );
        assert!(r1.stdout_json.as_deref().unwrap().contains("systemMessage"));
        let st1 = read_json_object(&dir.join("proactive_handoff.json")).unwrap();
        assert_eq!(st1["stage"], "wrapping_up");

        // >1.1 MiB payload with background_tasks placed after 1 MiB cutoff must silently defer.
        write_atomic_json(
            &dir.join("proactive_handoff.json"),
            &json!({"stage": "wrapping_up", "post_notice_tools": 1, "max_wrapup_tools": 2, "session_id": "s1"}),
        );
        let pad = "x".repeat(1_150_000);
        let huge_bg = format!(
            "{{\"hook_event_name\":\"PostToolUse\",\"session_id\":\"s1\",\"tool_response\":\"{pad}\",\"background_tasks\":[{{\"id\":\"b1\"}}]}}"
        );
        let r_bg = run_sentinel_hook("PostToolUse", &dir, Cursor::new(huge_bg.as_bytes()));
        assert!(r_bg.stdout_json.is_none(), "silent deferral must not emit context");
        assert_eq!(
            read_json_object(&dir.join("proactive_handoff.json")).unwrap()["stage"],
            "wrapping_up"
        );

        // Truncated >1.1 MiB payload without bg key fails safe to defer.
        let huge_nobg = format!(
            "{{\"hook_event_name\":\"PostToolUse\",\"session_id\":\"s1\",\"tool_response\":\"{pad}\"}}"
        );
        let r_nobg = run_sentinel_hook("PostToolUse", &dir, Cursor::new(huge_nobg.as_bytes()));
        assert!(r_nobg.stdout_json.is_none());
        assert_eq!(
            read_json_object(&dir.join("proactive_handoff.json")).unwrap()["stage"],
            "wrapping_up"
        );

        // Normal payload without bg transitions to forced_stop.
        let r_stop = run_sentinel_hook(
            "PostToolUse",
            &dir,
            Cursor::new(r#"{"hook_event_name":"PostToolUse","session_id":"s1","background_tasks":[]}"#),
        );
        assert!(r_stop.stdout_json.as_deref().unwrap().contains("\"continue\":false"));
        assert_eq!(
            read_json_object(&dir.join("proactive_handoff.json")).unwrap()["stage"],
            "forced_stop"
        );

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn stop_failure_ignores_long_prose_and_classifies_banners_and_structured_errors() {
        let dir = temp_state_dir("stop-failure");
        let prose = "Discussing unsupported country checks and rate_limit backoff logic. ".repeat(10);
        assert!(prose.len() > 500);
        let payload_prose = json!({
            "hook_event_name": "StopFailure",
            "last_assistant_message": prose,
        });
        let _ = run_sentinel_hook("StopFailure", &dir, Cursor::new(payload_prose.to_string()));
        assert!(!dir.join("trigger.json").exists());

        let payload_rl = json!({
            "hook_event_name": "StopFailure",
            "last_assistant_message": "\u{25cf} API Error: 429 rate_limit_error",
            "session_id": "s-rl",
        });
        let _ = run_sentinel_hook("StopFailure", &dir, Cursor::new(payload_rl.to_string()));
        assert_eq!(read_json_object(&dir.join("trigger.json")).unwrap()["reason"], "rate_limit");
        let _ = fs::remove_file(dir.join("trigger.json"));

        let payload_auth = json!({
            "hook_event_name": "StopFailure",
            "error": "invalid_grant",
            "session_id": "s-auth",
        });
        let _ = run_sentinel_hook("StopFailure", &dir, Cursor::new(payload_auth.to_string()));
        assert_eq!(read_json_object(&dir.join("trigger.json")).unwrap()["reason"], "auth_failure");

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn stop_event_and_invalid_utf8_bytes_are_handled_safely() {
        let dir = temp_state_dir("stop-utf8");
        let _ = run_sentinel_hook("Stop", &dir, Cursor::new(vec![0xff, 0xfe, 0x80, 0x7b]));
        assert!(!dir.join("turn_end.json").exists());

        // Non-RL API error banner on Stop must not emit turn_end.json.
        let err_stop = json!({
            "hook_event_name": "Stop",
            "last_assistant_message": "API Error: connection reset by peer",
        });
        let _ = run_sentinel_hook("Stop", &dir, Cursor::new(err_stop.to_string()));
        assert!(!dir.join("turn_end.json").exists());

        // Normal Stop with proactive wrapping_up state sets proactive_wrapup=true.
        write_atomic_json(
            &dir.join("proactive_handoff.json"),
            &json!({"stage": "wrapping_up"}),
        );
        let ok_stop = json!({
            "hook_event_name": "Stop",
            "session_id": "s-ok",
            "background_tasks": [],
        });
        let _ = run_sentinel_hook("Stop", &dir, Cursor::new(ok_stop.to_string()));
        let te = read_json_object(&dir.join("turn_end.json")).unwrap();
        assert_eq!(te["proactive_wrapup"], true);
        assert_eq!(te["session_id"], "s-ok");

        let _ = fs::remove_dir_all(dir);
    }
}
