// [INPUT]: Optional relay workspace/session scope; 只读 ~/.claude/{projects,todos,tasks,teams,plans,jobs}、Store 切换上下文与 <app_data_dir>/handoff/ 持久化目录。
// [OUTPUT]: Scoped immutable relay bundles with a latest GUI index; 零配置扰动防封交接检查点（捕获只读 HandoffDraft、自适应 256KiB->4MiB 尾部有界窗口防超长单行截断、提取首条目标/最新用户指令/多步前序进展/至多 1200 字符最终进度摘要与最多 20 项改动文件并过滤 v2.1.358 闩锁元记录、硬防封脱敏防火墙剥离账号/组织/邮箱/UUID/路径/ai.local.claude-local/内部接力标签/凭据/思考签名、结构化/有界横幅 429 识别免正文与非 429 断流错误误报、区分未恢复非 429 API 异常与限流中断、可选 handoffReason 触发归因、原子提交完全中性的本地工作断点 latest-handoff.md［含防写入项目记忆声明与相对 subagent-outputs 路径，Task Items 段先于 Recent Sessions 以抵御内联摘要尾部截断；子代理同 stem 取 .meta.json/.jsonl 最新 mtime 判 TTL；改动文件含 file_path/notebook_path/path］、自包含去敏 copy_prompt、latest-handoff.json 与 subagent-outputs/sub-XX.md）、identities_latest_handoff 与 identities_dismiss_handoff 命令。
// [POS]: 身份切换后的跨账号断点续接与防封隔离防火墙；绝不写入 ~/.claude/settings.json 或 ~/.claude/projects/*.jsonl。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{codec, private, profile};
use crate::cleaner;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

const HANDOFF_DIR: &str = "handoff";
const HANDOFF_OUTPUTS_DIR: &str = "subagent-outputs";
const HANDOFF_JSON_FILE: &str = "latest-handoff.json";
const HANDOFF_MD_FILE: &str = "latest-handoff.md";
pub(crate) const HANDOFF_TTL_SEC: u64 = 12 * 3600;
const MAX_JSONL_SESSIONS: usize = 3;
const MAX_ITEMS: usize = 12;
const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_TAIL_BYTES: usize = 256 * 1024;
const MAX_TAIL_EXPANDED_BYTES: usize = 4 * 1024 * 1024;
const MIN_TAIL_COMPLETE_LINES: usize = 8;
const MAX_AUX_FILE_BYTES: u64 = 64 * 1024;
const MAX_JSON_READ_BYTES: u64 = 256 * 1024;
const MAX_OUTPUT_CHARS: usize = 2048;
const MAX_TOTAL_OUTPUT_BYTES: usize = 24 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffItem {
    pub id: String,
    pub status: String,
    pub title: String,
    pub output_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffSummary {
    pub created_at_sec: u64,
    pub dismissed: bool,
    pub handoff_md_path: String,
    pub handoff_dir: String,
    pub session_count: usize,
    pub output_ready_count: usize,
    pub interrupted_count: usize,
    pub external_running_count: usize,
    pub copy_prompt: String,
    pub items: Vec<HandoffItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_session_id: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct HandoffDraftItem {
    pub id: String,
    pub status: String,
    pub title: String,
    pub instruction: String,
    pub output_body: Option<String>,
    pub touched_files: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct HandoffSessionBrief {
    pub label: String,
    pub goal: String,
    pub latest_request: Option<String>,
    pub prior_progress: Vec<String>,
    pub last_progress: String,
    pub touched_files: Vec<String>,
    #[cfg(test)]
    pub rate_limited: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HandoffScope<'a> {
    pub cwd: Option<&'a str>,
    pub session_id: Option<&'a str>,
}

#[derive(Clone, Debug)]
pub(crate) struct HandoffDraft {
    pub created_at_sec: u64,
    pub sessions: Vec<HandoffSessionBrief>,
    pub context_notes: Vec<String>,
    pub items: Vec<HandoffDraftItem>,
    source_cwd: Option<String>,
    source_session_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ScrubContext {
    home_variants: Vec<String>,
    exact_literals: Vec<String>,
    alias_literals: Vec<String>,
}

impl ScrubContext {
    pub(crate) fn from_home_and_metadata(
        home: &Path,
        extra_exact: &[String],
        extra_aliases: &[String],
    ) -> Self {
        let mut home_variants = Vec::new();
        let raw = home.to_string_lossy().trim_end_matches(['/', '\\']).to_string();
        if !raw.is_empty() {
            let fwd = raw.replace('\\', "/");
            let bwd = raw.replace('/', "\\");
            home_variants.push(fwd);
            if bwd != raw.replace('\\', "/") {
                home_variants.push(bwd);
            }
        }
        let mut exact_set = HashSet::new();
        for lit in extra_exact {
            let t = lit.trim();
            if t.len() >= 4 {
                exact_set.insert(t.to_string());
            }
        }
        let mut exact_literals: Vec<String> = exact_set.into_iter().collect();
        exact_literals.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

        let mut alias_set = HashSet::new();
        for alias in extra_aliases {
            let t = alias.trim();
            if t.chars().count() >= 3 && !is_generic_alias_placeholder(t) {
                alias_set.insert(t.to_string());
            }
        }
        let mut alias_literals: Vec<String> = alias_set.into_iter().collect();
        alias_literals.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

        Self {
            home_variants,
            exact_literals,
            alias_literals,
        }
    }

    pub(crate) fn add_exact(&mut self, value: &str) {
        let t = value.trim();
        if t.len() >= 4 && !self.exact_literals.iter().any(|x| x == t) {
            self.exact_literals.push(t.to_string());
            self.exact_literals
                .sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        }
    }
}

fn now_epoch_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_mtime_sec(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn safe_regular_file(path: &Path, max_bytes: Option<u64>) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    if cleaner::linked(&meta) || !meta.is_file() {
        return None;
    }
    if let Some(limit) = max_bytes {
        if meta.len() > limit {
            return None;
        }
    }
    if private::safe(path).is_err() {
        return None;
    }
    Some(meta)
}

fn safe_dir(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    !cleaner::linked(&meta) && meta.is_dir() && private::safe(path).is_ok()
}

fn strip_system_reminder_blocks(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<system-reminder>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<system-reminder>".len()..];
        if let Some(end) = after.find("</system-reminder>") {
            let inner = &after[..end];
            if !inner.contains("email address") && !inner.contains('@') {
                // Even non-email reminders are internal prompt plumbing; strip cleanly.
            }
            rest = &after[end + "</system-reminder>".len()..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    let mut cleaned_lines = Vec::new();
    for line in out.lines() {
        if line.contains("The user's email address is ") {
            continue;
        }
        cleaned_lines.push(line);
    }
    cleaned_lines.join("\n")
}

fn replace_case_insensitive_ascii(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() || haystack.len() < needle.len() {
        return haystack.to_string();
    }
    let h_lower = haystack.to_ascii_lowercase();
    let n_lower = needle.to_ascii_lowercase();
    if h_lower.len() != haystack.len() || n_lower.len() != needle.len() {
        return haystack.replace(needle, replacement);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut pos = 0usize;
    while let Some(rel) = h_lower[pos..].find(&n_lower) {
        let idx = pos + rel;
        out.push_str(&haystack[pos..idx]);
        out.push_str(replacement);
        pos = idx + needle.len();
    }
    out.push_str(&haystack[pos..]);
    out
}

fn replace_alias_redacted(haystack: &str, alias: &str) -> String {
    if alias.is_empty() || haystack.len() < alias.len() {
        return haystack.to_string();
    }
    let short_ascii_ident = alias.len() <= 4
        && alias.is_ascii()
        && alias.bytes().all(|b| b.is_ascii_alphanumeric());
    if !short_ascii_ident {
        return replace_case_insensitive_ascii(haystack, alias, "[redacted]");
    }
    let h_lower = haystack.to_ascii_lowercase();
    let n_lower = alias.to_ascii_lowercase();
    if h_lower.len() != haystack.len() || n_lower.len() != alias.len() {
        return haystack.replace(alias, "[redacted]");
    }
    let bytes = haystack.as_bytes();
    let mut out = String::with_capacity(haystack.len());
    let mut pos = 0usize;
    while let Some(rel) = h_lower[pos..].find(&n_lower) {
        let idx = pos + rel;
        let end = idx + alias.len();
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            out.push_str(&haystack[pos..idx]);
            out.push_str("[redacted]");
            pos = end;
        } else {
            out.push_str(&haystack[pos..idx + 1]);
            pos = idx + 1;
        }
    }
    out.push_str(&haystack[pos..]);
    out
}

fn is_generic_alias_placeholder(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "previous"
            | "next"
            | "(none)"
            | "(current)"
            | "standby"
            | "unknown"
            | "empty"
            | "claude account"
    )
}

fn consume_balanced_parens(tail: &str, max_bytes: usize) -> Option<usize> {
    let bytes = tail.as_bytes();
    if bytes.first() != Some(&b'(') {
        return None;
    }
    let limit = bytes.len().min(max_bytes);
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < limit {
        match bytes[i] {
            b'\n' | b'\r' => return None,
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn redact_quota_reached_clauses(input: &str) -> String {
    let mut out = input.to_string();
    for prefix in [
        "account quota has reached ",
        "account quota reached ",
        "quota has reached ",
        "quota reached ",
    ] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(prefix) else {
                break;
            };
            let mut end = start + prefix.len();
            let bytes = out.as_bytes();
            let digit_start = end;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end == digit_start || bytes.get(end) != Some(&b'%') {
                // Not followed by `<digits>%`; avoid infinite loop by replacing just prefix.
                out.replace_range(start..start + prefix.len(), "session checkpoint ");
                continue;
            }
            end += 1; // consume '%'
            let ws_start = end;
            while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
                end += 1;
            }
            if let Some(paren_len) = consume_balanced_parens(&out[end..], 160) {
                end += paren_len;
            } else {
                end = ws_start;
            }
            out.replace_range(start..end, "session checkpoint reached");
        }
    }
    // Legacy Stage 2 `quota safety threshold reached (95% / 95%)`
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("quota safety threshold reached") else {
            break;
        };
        let mut end = start + "quota safety threshold reached".len();
        let bytes = out.as_bytes();
        let ws_start = end;
        while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
            end += 1;
        }
        if let Some(paren_len) = consume_balanced_parens(&out[end..], 80) {
            end += paren_len;
        } else {
            end = ws_start;
        }
        out.replace_range(start..end, "session checkpoint reached");
    }
    // Legacy Stage 1.5 `automatic handoff at 95% / threshold 95%, standby: ...`
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("automatic handoff at ") else {
            break;
        };
        let mut end = start + "automatic handoff at ".len();
        let bytes = out.as_bytes();
        let limit = bytes.len().min(start + 140);
        while end < limit && !matches!(bytes[end], b'\n' | b'\r' | b')' | b'.' | b';') {
            end += 1;
        }
        out.replace_range(start..end, "session checkpoint");
    }
    // Legacy Stage 2 `to switch to [zzh (59%)]` / `switch to [zzh (59%)]`
    for (pat, repl) in [
        ("to switch to [", "for session checkpoint"),
        ("switch to [", "session checkpoint"),
    ] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(pat) else {
                break;
            };
            let tail = &out[start..];
            let end_rel = tail
                .find(']')
                .filter(|&i| i <= 100)
                .map(|i| i + 1)
                .unwrap_or(pat.len());
            out.replace_range(start..start + end_rel, repl);
        }
    }
    out
}

fn find_trailing_pct_paren_end(slice: &str, max_bytes: usize) -> Option<usize> {
    let bytes = slice.as_bytes();
    let limit = bytes.len().min(max_bytes);
    let mut i = 0usize;
    while i < limit {
        match bytes[i] {
            b'\n' | b'\r' | b',' | b';' | b']' => return None,
            b'(' => {
                let mut j = i + 1;
                let dstart = j;
                while j < limit && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > dstart && j + 1 < limit && bytes[j] == b'%' && bytes[j + 1] == b')' {
                    return Some(j + 2);
                }
                return None;
            }
            _ => i += 1,
        }
    }
    None
}

fn redact_internal_relay_markers(input: &str) -> String {
    let mut out = input.to_string();
    // Neutralize any legacy `[Claude-Local ...]` bracketed hook/relay banners.
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("[claude-local") else {
            break;
        };
        let tail = &out[start..];
        let end_rel = tail
            .find(']')
            .filter(|&i| i <= 120)
            .map(|i| i + 1)
            .unwrap_or("[claude-local".len());
        out.replace_range(start..start + end_rel, "[Checkpoint]");
    }
    // Strip legacy `[CL-SLOT-TRACE]...` trace lines (to end of line).
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("[cl-slot-trace]") else {
            break;
        };
        let tail = &out[start..];
        let end_rel = tail.find('\n').unwrap_or(tail.len());
        out.replace_range(start..start + end_rel, "[task-trace]");
    }
    // Neutralize legacy `automatic handoff to [<alias> (NN%)]` phrases.
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("automatic handoff to [") else {
            break;
        };
        let tail = &out[start..];
        let end_rel = tail
            .find(']')
            .filter(|&i| i <= 100)
            .map(|i| i + 1)
            .unwrap_or("automatic handoff to [".len());
        out.replace_range(start..start + end_rel, "session checkpoint");
    }
    // Neutralize legacy Stage 1 / 1.5 / 2 quota-threshold & switch clauses before standby/brand redaction.
    out = redact_quota_reached_clauses(&out);
    // Neutralize legacy `standby: <alias>` (and optional `(<NN>%)` multi-word alias like `standby: Main Pro (59%)`).
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("standby:") else {
            break;
        };
        let mut end = start + "standby:".len();
        let bytes = out.as_bytes();
        while end < bytes.len() && bytes[end].is_ascii_whitespace() && bytes[end] != b'\n' {
            end += 1;
        }
        if let Some(pct_rel) = find_trailing_pct_paren_end(&out[end..], 56) {
            end += pct_rel;
        } else {
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_whitespace() || matches!(b, b',' | b';' | b')' | b']') {
                    break;
                }
                end += 1;
            }
        }
        out.replace_range(start..end, "[redacted]");
    }
    for (needle, repl) in [
        ("Claude-Local Relay:", "[Checkpoint]"),
        ("Claude-Local 提示要切换账号", "本地断点暂停"),
        ("Claude-Local 提示切换账号", "本地断点暂停"),
        ("Claude-Local提示要切换账号", "本地断点暂停"),
        ("Claude-Local提示切换账号", "本地断点暂停"),
        ("Claude-Local 提示要换号", "本地断点暂停"),
        ("Claude-Local 提示要切号", "本地断点暂停"),
        ("Claude-Local提示要换号", "本地断点暂停"),
        ("Claude-Local提示要切号", "本地断点暂停"),
        ("提示要切换账号", "本地断点暂停"),
        ("提示切换账号", "本地断点暂停"),
        ("提示要换号", "本地断点暂停"),
        ("提示要切号", "本地断点暂停"),
        ("自动切换账号", "会话暂停"),
        ("自动切号", "会话暂停"),
        ("自动换号", "会话暂停"),
        ("接力切号", "会话暂停"),
        ("切换账号", "会话暂停"),
        ("换账号", "会话暂停"),
        ("切账号", "会话暂停"),
        ("换号", "会话暂停"),
        ("切号", "会话暂停"),
        ("备用账号", "[redacted]"),
        ("备用号", "[redacted]"),
        ("账号池", "[redacted]"),
        ("多账号", "[redacted]"),
        ("智能接力", "[redacted]"),
        ("5小时额度", "[redacted]"),
        ("5h额度", "[redacted]"),
        ("automatically switch accounts", "pause cleanly"),
        ("before hitting the 5-hour limit", "cleanly"),
        ("before hitting the 5h limit", "cleanly"),
        ("before hitting the weekly limit", "cleanly"),
        ("[RELAY-HANDOFF]", "[Checkpoint]"),
        ("[RELAY-SUBAGENT-RECOVERY]", "[Checkpoint]"),
        ("pro-pool-worker", "local-task-worker"),
        ("latest-handoff.md", "checkpoint.md"),
        ("latest-handoff.json", "[redacted-local-path]"),
        ("smart_relay_v1.json", "[redacted-local-path]"),
        ("quota_ledger.json", "[redacted-local-path]"),
        ("Claude-Local", "[redacted]"),
    ] {
        out = replace_case_insensitive_ascii(&out, needle, repl);
    }
    out
}

fn neutralize_legacy_copy_prompt(raw: &str) -> String {
    let ctx = ScrubContext::default();
    let mut out = scrub_text(raw, &ctx);
    for (needle, repl) in [
        ("Account Switch Handoff Checkpoint", "Local Workspace Checkpoint"),
        ("Account Switch", "Workspace Checkpoint"),
        ("account-switch", "workspace-checkpoint"),
        ("Anti-Ban Rules", "Continuation Guidelines"),
        ("Anti-Ban", "Continuation"),
        ("pre-switch subagent or foreign account session", "earlier session or prior task ID"),
        ("foreign account", "earlier session"),
        ("another account", "earlier session"),
        ("different account", "earlier session"),
        ("interrupted_429", "incomplete"),
    ] {
        out = replace_case_insensitive_ascii(&out, needle, repl);
    }
    out
}

fn is_token_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn redact_prefixed_ids(input: &str, prefix: &str, replacement: &str) -> String {
    if !input.contains(prefix) {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(prefix.as_bytes())
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            let mut end = i + prefix.len();
            while end < bytes.len() && is_token_ident_char(bytes[end]) {
                end += 1;
            }
            if end > i + prefix.len() {
                out.push_str(replacement);
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_bearer_tokens(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    if !lower.contains("bearer ") {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let lower_bytes = lower.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if lower_bytes.len() == bytes.len()
            && lower_bytes[i..].starts_with(b"bearer ")
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            let mut end = i + 7;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric()
                    || matches!(bytes[end], b'.' | b'_' | b'-' | b'+' | b'/' | b'=' | b'~'))
            {
                end += 1;
            }
            if end > i + 7 {
                out.push_str("Bearer [redacted-token]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_b64url_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn redact_jwts(input: &str) -> String {
    if !input.contains("eyJ") {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"eyJ") && (i == 0 || !is_b64url_char(bytes[i - 1])) {
            let mut p1 = i + 3;
            while p1 < bytes.len() && is_b64url_char(bytes[p1]) {
                p1 += 1;
            }
            if p1 - i >= 8 && p1 < bytes.len() && bytes[p1] == b'.' {
                let s2 = p1 + 1;
                if bytes[s2..].starts_with(b"eyJ") {
                    let mut p2 = s2 + 3;
                    while p2 < bytes.len() && is_b64url_char(bytes[p2]) {
                        p2 += 1;
                    }
                    if p2 - s2 >= 8 && p2 < bytes.len() && bytes[p2] == b'.' {
                        let s3 = p2 + 1;
                        let mut p3 = s3;
                        while p3 < bytes.len() && is_b64url_char(bytes[p3]) {
                            p3 += 1;
                        }
                        if p3 - s3 >= 8 {
                            out.push_str("[redacted-jwt]");
                            i = p3;
                            continue;
                        }
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_uuid_bytes(slice: &[u8]) -> bool {
    if slice.len() != 36 {
        return false;
    }
    for (idx, &b) in slice.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn redact_uuids(input: &str) -> String {
    if input.len() < 36 || !input.contains('-') {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 36 <= bytes.len()
            && is_uuid_bytes(&bytes[i..i + 36])
            && (i == 0 || !bytes[i - 1].is_ascii_hexdigit())
            && (i + 36 == bytes.len() || !bytes[i + 36].is_ascii_hexdigit())
        {
            out.push_str("[redacted-uuid]");
            i += 36;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_hex64(input: &str) -> String {
    if input.len() < 64 {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() && (i == 0 || !bytes[i - 1].is_ascii_hexdigit()) {
            let mut end = i;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end - i == 64 {
                out.push_str("[redacted-hex]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_email_local(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn redact_emails(input: &str) -> String {
    if !input.contains('@') {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (at_idx, &b) in bytes.iter().enumerate() {
        if b != b'@' {
            continue;
        }
        let mut start = at_idx;
        while start > 0 && is_email_local(bytes[start - 1]) {
            start -= 1;
        }
        let mut end = at_idx + 1;
        while end < bytes.len() && is_email_domain(bytes[end]) {
            end += 1;
        }
        if start < at_idx && end > at_idx + 3 {
            let domain = &bytes[at_idx + 1..end];
            if let Some(dot_pos) = domain.iter().rposition(|&c| c == b'.') {
                let tld_len = domain.len() - dot_pos - 1;
                if dot_pos >= 1 && tld_len >= 2 && domain[dot_pos + 1..].iter().all(|c| c.is_ascii_alphabetic()) {
                    ranges.push((start, end));
                }
            }
        }
    }
    if ranges.is_empty() {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    for (s, e) in ranges {
        if s < cursor {
            continue;
        }
        out.push_str(&input[cursor..s]);
        out.push_str("[redacted-email]");
        cursor = e;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_claude_transcript_paths(input: &str, ctx: &ScrubContext) -> String {
    let mut out = input.to_string();
    for home in &ctx.home_variants {
        out = replace_case_insensitive_ascii(&out, home, "~");
    }
    // Strip any Windows/Unix workstation home prefix like C:\Users\Name\ or /Users/Name/ or /home/Name/
    out = redact_workstation_home_prefixes(&out);
    // Redact any path segment referencing ai.local.claude-local (including leading ~/AppData/Roaming/... prefix).
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(pos) = lower.find("ai.local.claude-local") else {
            break;
        };
        let start = out[..pos]
            .rfind(|c: char| {
                c.is_whitespace() || matches!(c, '"' | '\'' | '(' | '[' | '{' | ',' | ';' | '`')
            })
            .map(|i| i + out[i..].chars().next().map_or(1, char::len_utf8))
            .unwrap_or(0);
        let tail = &out[pos..];
        let end_rel = tail
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '"' | '\'' | ')' | ']' | '}' | ',' | ';' | '`')
            })
            .unwrap_or(tail.len());
        out.replace_range(start..pos + end_rel, "[redacted-local-path]");
    }
    // Redact ~/.claude/projects/.../*.jsonl or .claude/projects/.../*.jsonl or cli-slots/.../*.jsonl
    for needle in [
        "~/.claude/projects/",
        "~\\.claude\\projects\\",
        ".claude/projects/",
        ".claude\\projects\\",
        "cli-slots/",
        "cli-slots\\",
    ] {
        while let Some(pos) = out.to_ascii_lowercase().find(&needle.to_ascii_lowercase()) {
            let tail = &out[pos..];
            let end = tail
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | ']' | '}' | ',' | ';' | '`'))
                .unwrap_or(tail.len());
            let segment = &out[pos..pos + end];
            let replacement = if segment.ends_with(".jsonl") || segment.contains("subagents") {
                "[redacted-transcript]"
            } else {
                "[redacted-claude-path]"
            };
            out.replace_range(pos..pos + end, replacement);
        }
    }
    out
}

fn redact_workstation_home_prefixes(input: &str) -> String {
    let mut out = input.to_string();
    for prefix in [":\\Users\\", ":/Users/", "/Users/", "/home/"] {
        let mut search_from = 0usize;
        while let Some(rel) = out[search_from..].find(prefix) {
            let idx = search_from + rel;
            let start = if prefix.starts_with(':') && idx >= 1 && out.as_bytes()[idx - 1].is_ascii_alphabetic() {
                idx - 1
            } else {
                idx
            };
            let after_prefix = idx + prefix.len();
            let user_len = out[after_prefix..]
                .find(|c: char| c == '/' || c == '\\' || c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
                .unwrap_or(out[after_prefix..].len());
            if user_len > 0 && after_prefix + user_len <= out.len() {
                let end = after_prefix + user_len;
                out.replace_range(start..end, "~");
                search_from = start + 1;
            } else {
                search_from = after_prefix;
            }
        }
    }
    out
}

fn redact_json_field_values(input: &str) -> String {
    const SENSITIVE_KEYS: &[&str] = &[
        "accountUuid",
        "organizationUuid",
        "emailAddress",
        "userEmail",
        "sessionId",
        "agentId",
        "userID",
        "anonymousId",
        "machineID",
        "thinking",
        "signature",
        "accessToken",
        "refreshToken",
        "redacted_thinking",
        "pid",
        "ppid",
    ];
    let mut out = input.to_string();
    for key in SENSITIVE_KEYS {
        let pat_dq = format!("\"{key}\"");
        let mut search_from = 0usize;
        while let Some(rel) = out[search_from..].find(&pat_dq) {
            let key_pos = search_from + rel;
            let after_key = key_pos + pat_dq.len();
            let rest = &out[after_key..];
            let trimmed_ws = rest.len() - rest.trim_start().len();
            let after_ws = after_key + trimmed_ws;
            if out.as_bytes().get(after_ws) == Some(&b':') {
                let after_colon = after_ws + 1;
                let rest2 = &out[after_colon..];
                let ws2 = rest2.len() - rest2.trim_start().len();
                let val_start = after_colon + ws2;
                if out.as_bytes().get(val_start) == Some(&b'"') {
                    let mut val_end = val_start + 1;
                    let bytes = out.as_bytes();
                    let mut escaped = false;
                    while val_end < bytes.len() {
                        let b = bytes[val_end];
                        if escaped {
                            escaped = false;
                        } else if b == b'\\' {
                            escaped = true;
                        } else if b == b'"' {
                            break;
                        }
                        val_end += 1;
                    }
                    if val_end < bytes.len() && bytes[val_end] == b'"' {
                        out.replace_range(val_start + 1..val_end, "[redacted]");
                        search_from = val_start + 1 + "[redacted]".len() + 1;
                        continue;
                    }
                } else if (*key == "pid" || *key == "ppid")
                    && out
                        .as_bytes()
                        .get(val_start)
                        .is_some_and(u8::is_ascii_digit)
                {
                    let mut val_end = val_start;
                    let bytes = out.as_bytes();
                    while val_end < bytes.len() && bytes[val_end].is_ascii_digit() {
                        val_end += 1;
                    }
                    out.replace_range(val_start..val_end, "0");
                    search_from = val_start + 1;
                    continue;
                }
            }
            search_from = after_key;
        }
    }
    out
}

pub(crate) fn scrub_text(input: &str, ctx: &ScrubContext) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut s = strip_system_reminder_blocks(input);
    s = redact_json_field_values(&s);
    s = redact_claude_transcript_paths(&s, ctx);
    s = redact_internal_relay_markers(&s);
    for lit in &ctx.exact_literals {
        s = replace_case_insensitive_ascii(&s, lit, "[redacted]");
    }
    for alias in &ctx.alias_literals {
        s = replace_alias_redacted(&s, alias);
    }
    s = redact_prefixed_ids(&s, "sk-ant-", "[redacted-token]");
    s = redact_bearer_tokens(&s);
    s = redact_jwts(&s);
    for (prefix, repl) in [
        ("toolu_", "[redacted-id]"),
        ("msg_", "[redacted-id]"),
        ("req_", "[redacted-id]"),
        ("sig_", "[redacted-id]"),
        ("agent-", "[redacted-agent]"),
        ("claude-cli-v1-", "[redacted-device-id]"),
    ] {
        s = redact_prefixed_ids(&s, prefix, repl);
    }
    s = redact_uuids(&s);
    s = redact_hex64(&s);
    s = redact_emails(&s);
    s
}

fn scrub_single_line(input: &str, ctx: &ScrubContext, max_chars: usize) -> String {
    let scrubbed = scrub_text(input, ctx);
    let collapsed = scrubbed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    truncate_chars(&collapsed, max_chars)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out = String::new();
    for (idx, ch) in trimmed.chars().enumerate() {
        if idx >= max_chars.saturating_sub(1) {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn read_bounded_head_tail(path: &Path) -> Option<Vec<String>> {
    let meta = safe_regular_file(path, None)?;
    let len = meta.len() as usize;
    if len == 0 {
        return Some(Vec::new());
    }
    let mut file = fs::File::open(path).ok()?;
    let mut tail_window = MAX_TAIL_BYTES;
    loop {
        if len <= MAX_HEAD_BYTES + tail_window {
            file.seek(SeekFrom::Start(0)).ok()?;
            let mut buf = Vec::with_capacity(len);
            (&mut file).take(len as u64).read_to_end(&mut buf).ok()?;
            let text = String::from_utf8_lossy(&buf);
            return Some(
                text.lines()
                    .filter(|line| !line.trim().is_empty())
                    .map(str::to_string)
                    .collect(),
            );
        }
        let tail_start = (len - tail_window) as u64;
        let mut tail_lines = Vec::new();
        if file.seek(SeekFrom::Start(tail_start)).is_ok() {
            let mut tail = Vec::with_capacity(tail_window);
            if (&mut file)
                .take(tail_window as u64)
                .read_to_end(&mut tail)
                .is_ok()
            {
                let tail_text = String::from_utf8_lossy(&tail);
                let mut iter = tail_text.lines();
                let _ = iter.next(); // drop partial first line from mid-seek
                for line in iter {
                    if !line.trim().is_empty() {
                        tail_lines.push(line.to_string());
                    }
                }
            }
        }
        if tail_lines.len() >= MIN_TAIL_COMPLETE_LINES || tail_window >= MAX_TAIL_EXPANDED_BYTES {
            file.seek(SeekFrom::Start(0)).ok()?;
            let mut head = vec![0u8; MAX_HEAD_BYTES];
            let n_head = file.read(&mut head).ok()?;
            head.truncate(n_head);
            let head_text = String::from_utf8_lossy(&head);
            let mut head_lines: Vec<&str> = head_text.lines().collect();
            if !head_text.ends_with('\n') && head_lines.len() > 1 {
                head_lines.pop();
            }
            let mut lines = Vec::with_capacity(head_lines.len() + tail_lines.len());
            for line in head_lines {
                if !line.trim().is_empty() {
                    lines.push(line.to_string());
                }
            }
            lines.extend(tail_lines);
            return Some(lines);
        }
        tail_window = (tail_window * 2).min(MAX_TAIL_EXPANDED_BYTES);
    }
}

fn collect_relative_path_candidate(raw: &str, home: &Path, out: &mut Vec<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 240 {
        return;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains(".claude/projects")
        || lower.contains(".claude\\projects")
        || lower.contains("cli-slots")
        || lower.contains("ai.local.claude-local")
        || lower.ends_with(".jsonl")
    {
        return;
    }
    let p = Path::new(trimmed);
    let normalized = if p.is_absolute() {
        if let Ok(rel) = p.strip_prefix(home) {
            rel.to_string_lossy().replace('\\', "/")
        } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            name.to_string()
        } else {
            return;
        }
    } else {
        trimmed.replace('\\', "/")
    };
    if !normalized.is_empty() && !out.contains(&normalized) && out.len() < 20 {
        out.push(normalized);
    }
}

fn extract_visible_text_from_message(val: &Value) -> Option<String> {
    let content = val.pointer("/message/content").or_else(|| val.get("content"))?;
    if let Some(s) = content.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    if let Some(arr) = content.as_array() {
        let mut parts = Vec::new();
        for item in arr {
            let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(kind, "thinking" | "redacted_thinking") {
                continue;
            }
            if kind == "text" {
                if let Some(t) = item.get("text").and_then(Value::as_str) {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        parts.push(trimmed.to_string());
                    }
                }
            }
        }
        if !parts.is_empty() {
            return Some(parts.join("\n"));
        }
    }
    None
}

fn is_rate_limit_banner(raw: &str) -> bool {
    let trimmed = raw
        .trim()
        .trim_start_matches(['●', '•', '⏺'])
        .trim_start();
    if trimmed.is_empty() || trimmed.chars().count() > 400 {
        return false;
    }
    let normalized = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let prefixes = [
        "api error: 429",
        "api error : 429",
        "api error: 529",
        "api error : 529",
        "apierrorstatus: 429",
        "apierrorstatus: 529",
        "you've hit your limit",
        "you have hit your limit",
        "you've hit your 5-hour limit",
        "you have hit your 5-hour limit",
        "you've hit your weekly limit",
        "you have hit your weekly limit",
        "5-hour limit",
        "5h limit",
        "weekly limit",
        "usage limit reached",
        "session limit reached",
        "spend limit",
        "out of extra usage",
        "exceeded your current quota",
        "usage credits required",
        "rate_limit",
        "rate limit",
        "billing_error",
        "overloaded_error",
        "continuing automatically",
    ];
    prefixes.iter().any(|p| normalized.starts_with(p))
}

fn contains_ascii_code_429(normalized: &str) -> bool {
    let bytes = normalized.as_bytes();
    let mut start = 0usize;
    while let Some(rel) = normalized[start..].find("429") {
        let idx = start + rel;
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_digit();
        let after_idx = idx + 3;
        let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_digit();
        if before_ok && after_ok {
            return true;
        }
        start = idx + 3;
    }
    false
}

fn contains_rate_limit_error_signal(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let normalized = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    if contains_ascii_code_429(&normalized) {
        return true;
    }
    const TOKENS: &[&str] = &[
        "rate_limit",
        "rate-limit",
        "rate limit",
        "billing_error",
        "overloaded_error",
        "overloaded",
        "you've hit your limit",
        "you have hit your limit",
        "you've hit your 5-hour limit",
        "you have hit your 5-hour limit",
        "you've hit your weekly limit",
        "you have hit your weekly limit",
        "5-hour limit",
        "5h limit",
        "weekly limit",
        "usage limit reached",
        "session limit reached",
        "spend limit",
        "out of extra usage",
        "exceeded your current quota",
        "usage credits required",
        "continuing automatically",
    ];
    TOKENS.iter().any(|tok| normalized.contains(tok))
}

fn is_error_status_value(val: &Value) -> bool {
    match val {
        Value::Number(n) => n.as_u64().is_some_and(|code| code >= 400),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                false
            } else if let Ok(code) = trimmed.parse::<u64>() {
                code >= 400
            } else {
                true
            }
        }
        _ => false,
    }
}

fn is_rate_limit_status_value(val: &Value) -> bool {
    match val {
        Value::Number(n) => matches!(n.as_u64(), Some(429 | 529)),
        Value::String(s) => matches!(s.trim(), "429" | "529"),
        _ => false,
    }
}

fn error_value_has_rate_limit(val: &Value, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    match val {
        Value::Null | Value::Bool(_) => false,
        Value::Number(_) => is_rate_limit_status_value(val),
        Value::String(s) => {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "rate_limit"
                    | "rate_limit_error"
                    | "billing_error"
                    | "overloaded_error"
                    | "overloaded"
                    | "529"
            ) || contains_rate_limit_error_signal(s)
        }
        Value::Array(items) => items
            .iter()
            .any(|item| error_value_has_rate_limit(item, depth - 1)),
        Value::Object(map) => map
            .values()
            .any(|child| error_value_has_rate_limit(child, depth - 1)),
    }
}

fn line_is_api_error(v: &Value) -> bool {
    v.get("isApiErrorMessage").and_then(Value::as_bool) == Some(true)
        || v.get("is_api_error_message").and_then(Value::as_bool) == Some(true)
        || v.get("is_error").and_then(Value::as_bool) == Some(true)
        || v.get("isError").and_then(Value::as_bool) == Some(true)
        || v.get("type").and_then(Value::as_str) == Some("error")
        || v.pointer("/message/model")
            .or_else(|| v.get("model"))
            .and_then(Value::as_str)
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("<synthetic>"))
        || v.get("apiErrorStatus")
            .or_else(|| v.get("api_error_status"))
            .is_some_and(is_error_status_value)
        || v.get("error").is_some_and(|e| match e {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_u64() != Some(0),
            Value::String(s) => !s.trim().is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(m) => !m.is_empty(),
        })
}

fn line_has_rate_limit(v: &Value) -> bool {
    let status_is_rl = v
        .get("apiErrorStatus")
        .or_else(|| v.get("api_error_status"))
        .is_some_and(is_rate_limit_status_value);
    if status_is_rl || v.get("error").is_some_and(|e| error_value_has_rate_limit(e, 4)) {
        return true;
    }

    let is_api_err = line_is_api_error(v);
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    if is_api_err {
        if let Some(txt) = extract_visible_text_from_message(v) {
            if contains_rate_limit_error_signal(&txt) {
                return true;
            }
        }
        if let Some(msg) = v.get("message").and_then(Value::as_str) {
            if contains_rate_limit_error_signal(msg) {
                return true;
            }
        }
        if let Some(txt) = v.get("result").and_then(Value::as_str) {
            if contains_rate_limit_error_signal(txt) {
                return true;
            }
        }
        return false;
    }

    if matches!(kind, "assistant" | "system") {
        if let Some(txt) = extract_visible_text_from_message(v) {
            if is_rate_limit_banner(&txt) {
                return true;
            }
        }
        if let Some(msg) = v.get("message").and_then(Value::as_str) {
            if is_rate_limit_banner(msg) {
                return true;
            }
        }
    } else if kind == "result" {
        if let Some(txt) = v.get("result").and_then(Value::as_str) {
            if is_rate_limit_banner(txt) {
                return true;
            }
        }
    }
    false
}

fn is_external_agent_type(agent_type: &str) -> bool {
    let lower = agent_type.to_ascii_lowercase();
    lower.contains("gemini")
        || lower.contains("gpt")
        || lower.contains("codex")
        || lower.contains("argon")
        || lower.contains("carbon")
        || lower.contains("hydrogen")
        || lower.contains("external")
        || lower.contains("agy")
}

fn collect_live_secrets_from_claude_json(home: &Path, ctx: &mut ScrubContext) {
    let cj = home.join(".claude.json");
    if safe_regular_file(&cj, Some(8 * 1024 * 1024)).is_none() {
        return;
    }
    let Ok(bytes) = fs::read(&cj) else {
        return;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    for key in ["userID", "anonymousId", "machineID"] {
        if let Some(s) = val.get(key).and_then(Value::as_str) {
            ctx.add_exact(s);
        }
    }
    if let Some(oauth) = val.get("oauthAccount").and_then(Value::as_object) {
        for key in ["accountUuid", "organizationUuid", "emailAddress", "displayName", "organizationName"] {
            if let Some(s) = oauth.get(key).and_then(Value::as_str) {
                ctx.add_exact(s);
            }
        }
    }
}

struct JsonlInspection {
    first_user: String,
    latest_user: String,
    prior_progress: Vec<String>,
    last_progress: String,
    touched_files: Vec<String>,
    effective_rl: bool,
    effective_api_error: bool,
}

fn inspect_jsonl_lines(
    lines: &[String],
    home: &Path,
    ctx: &mut ScrubContext,
) -> JsonlInspection {
    let mut first_user = String::new();
    let mut latest_user = String::new();
    let mut recent_assistants: Vec<String> = Vec::new();
    let mut last_assistant = String::new();
    let mut last_progress = String::new();
    let mut touched_files = Vec::new();
    let mut saw_rate_limit = false;
    let mut saw_real_assistant_after_rl = false;
    let mut saw_api_error = false;
    let mut saw_real_assistant_after_err = false;

    for line in lines {
        let parsed = serde_json::from_str::<Value>(line).ok();
        if let Some(ref val) = parsed {
            for id_key in ["sessionId", "accountUuid", "organizationUuid", "agentId"] {
                if let Some(s) = val.get(id_key).and_then(Value::as_str) {
                    ctx.add_exact(s);
                }
            }
            if let Some(att) = val.get("attachment") {
                for id_key in ["organizationUuid", "accountUuid"] {
                    if let Some(s) = att.get(id_key).and_then(Value::as_str) {
                        ctx.add_exact(s);
                    }
                }
            }
        }
        let Some(val) = parsed else {
            continue;
        };
        let kind = val.get("type").and_then(Value::as_str).unwrap_or("");
        if matches!(
            kind,
            "api-request"
                | "api-request-shape"
                | "api-request-blob"
                | "api-request-route"
                | "bridge-session"
                | "session-owner"
                | "isolation-latch"
                | "history-suppression"
                | "atis-latch"
        ) {
            continue;
        }
        if kind == "user" {
            if let Some(txt) = extract_visible_text_from_message(&val) {
                let trimmed_lower = txt.trim_start().to_ascii_lowercase();
                let is_internal_tag = trimmed_lower.starts_with("<system-reminder")
                    || trimmed_lower.starts_with("<command-name")
                    || trimmed_lower.starts_with("<command-message")
                    || trimmed_lower.starts_with("<local-command")
                    || trimmed_lower.starts_with("<task-notification")
                    || trimmed_lower.starts_with("<ide_");
                if !is_internal_tag && !txt.contains("The user's email address is ") {
                    if first_user.is_empty() {
                        first_user = txt.clone();
                    }
                    latest_user = txt;
                }
            }
            continue;
        }
        let is_rl = line_has_rate_limit(&val);
        let is_api_err = line_is_api_error(&val);
        if is_rl {
            saw_rate_limit = true;
            saw_real_assistant_after_rl = false;
        } else if is_api_err {
            saw_api_error = true;
            saw_real_assistant_after_err = false;
        }
        if kind == "assistant" {
            if let Some(arr) = val.pointer("/message/content").and_then(Value::as_array) {
                for item in arr {
                    if item.get("type").and_then(Value::as_str) == Some("tool_use") {
                        if let Some(fp) = item
                            .pointer("/input/file_path")
                            .or_else(|| item.pointer("/input/notebook_path"))
                            .or_else(|| item.pointer("/input/path"))
                            .and_then(Value::as_str)
                        {
                            collect_relative_path_candidate(fp, home, &mut touched_files);
                        }
                    }
                }
            }
            if !is_rl && !is_api_err {
                if let Some(txt) = extract_visible_text_from_message(&val) {
                    if recent_assistants.last().map(String::as_str) != Some(txt.as_str()) {
                        recent_assistants.push(txt.clone());
                        if recent_assistants.len() > 5 {
                            recent_assistants.remove(0);
                        }
                    }
                    last_assistant = txt.clone();
                    last_progress = txt;
                    if saw_rate_limit {
                        saw_real_assistant_after_rl = true;
                    }
                    if saw_api_error {
                        saw_real_assistant_after_err = true;
                    }
                }
            }
        } else if kind == "result" && !is_rl && !is_api_err {
            if let Some(txt) = val.get("result").and_then(Value::as_str) {
                if !txt.trim().is_empty() {
                    let clean_res = txt.trim().to_string();
                    if recent_assistants.last().map(String::as_str) != Some(clean_res.as_str()) {
                        recent_assistants.push(clean_res.clone());
                        if recent_assistants.len() > 5 {
                            recent_assistants.remove(0);
                        }
                    }
                    last_assistant = clean_res;
                    last_progress = last_assistant.clone();
                    if saw_rate_limit {
                        saw_real_assistant_after_rl = true;
                    }
                    if saw_api_error {
                        saw_real_assistant_after_err = true;
                    }
                }
            }
        }
    }
    let effective_rl = saw_rate_limit && !saw_real_assistant_after_rl;
    let effective_api_error = saw_api_error && !saw_real_assistant_after_err;
    let prior_progress = if recent_assistants.len() > 1 {
        recent_assistants[..recent_assistants.len() - 1].to_vec()
    } else {
        Vec::new()
    };
    JsonlInspection {
        first_user,
        latest_user,
        prior_progress,
        last_progress: if !last_assistant.is_empty() {
            last_assistant
        } else {
            last_progress
        },
        touched_files,
        effective_rl,
        effective_api_error,
    }
}

fn same_workspace(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        let normalize = |cwd: &str| {
            cwd.trim()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        };
        normalize(a) == normalize(b)
    } else {
        Path::new(a.trim()) == Path::new(b.trim())
    }
}

fn scan_recent_sessions(
    home: &Path,
    now_sec: u64,
    scope: HandoffScope<'_>,
) -> Vec<(SystemTime, PathBuf, PathBuf)> {
    let projects_dir = home.join(".claude/projects");
    if !safe_dir(&projects_dir) || private::parents(&projects_dir).is_err() {
        return Vec::new();
    }
    if let Some(session_id) = scope.session_id.filter(|id| {
        id.len() <= 128
            && id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
    }) {
        let name = format!("{session_id}.jsonl");
        if let Ok(entries) = fs::read_dir(&projects_dir) {
            let newest = entries
                .flatten()
                .filter_map(|entry| {
                    let project = entry.path();
                    if !safe_dir(&project) {
                        return None;
                    }
                    let path = project.join(&name);
                    let meta = safe_regular_file(&path, None)?;
                    (now_sec.saturating_sub(file_mtime_sec(&meta)) <= HANDOFF_TTL_SEC)
                        .then(|| (meta.modified().unwrap_or(UNIX_EPOCH), project, path))
                })
                .max();
            if let Some(session) = newest {
                return vec![session];
            }
        }
    }
    if scope.session_id.is_some() && scope.cwd.is_none() {
        return Vec::new();
    }
    let Ok(proj_entries) = fs::read_dir(&projects_dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for proj_entry in proj_entries.flatten() {
        let proj_path = proj_entry.path();
        if !safe_dir(&proj_path) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&proj_path) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(meta) = safe_regular_file(&p, None) else {
                continue;
            };
            if now_sec.saturating_sub(file_mtime_sec(&meta)) <= HANDOFF_TTL_SEC {
                found.push((meta.modified().unwrap_or(UNIX_EPOCH), proj_path.clone(), p));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    if let Some(cwd) = scope.cwd {
        return found
            .into_iter()
            .filter(|(_, _, path)| {
                read_bounded_head_tail(path).is_some_and(|lines| {
                    lines.iter().any(|line| {
                        serde_json::from_str::<Value>(line)
                            .ok()
                            .is_some_and(|entry| {
                                entry
                                    .get("cwd")
                                    .and_then(Value::as_str)
                                    .is_some_and(|entry_cwd| same_workspace(entry_cwd, cwd))
                            })
                    })
                })
            })
            .take(1)
            .collect();
    }
    found.truncate(MAX_JSONL_SESSIONS);
    found
}

fn collect_recent_aux_notes(home: &Path, now_sec: u64, ctx: &ScrubContext) -> Vec<String> {
    let mut notes = Vec::new();
    for (rel, label, ext) in [
        (".claude/plans", "Plan", "md"),
        (".claude/todos", "Todo", "json"),
        (".claude/tasks", "Task", "json"),
        (".claude/teams", "Team", "json"),
    ] {
        let dir = home.join(rel);
        if !safe_dir(&dir) {
            continue;
        }
        let mut files: Vec<(u64, PathBuf)> = Vec::new();
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(meta) = safe_regular_file(&p, Some(MAX_AUX_FILE_BYTES)) {
                if p.extension().and_then(|e| e.to_str()) == Some(ext) || ext == "json" {
                    let mtime = file_mtime_sec(&meta);
                    if now_sec.saturating_sub(mtime) <= HANDOFF_TTL_SEC {
                        files.push((mtime, p));
                    }
                }
            } else if safe_dir(&p) && notes.len() < 8 {
                if let Ok(sub_entries) = fs::read_dir(&p) {
                    for sub in sub_entries.flatten() {
                        let sp = sub.path();
                        if let Some(meta) = safe_regular_file(&sp, Some(MAX_AUX_FILE_BYTES)) {
                            let mtime = file_mtime_sec(&meta);
                            if now_sec.saturating_sub(mtime) <= HANDOFF_TTL_SEC {
                                files.push((mtime, sp));
                            }
                        }
                    }
                }
            }
        }
        files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, path) in files.into_iter().take(3) {
            if let Ok(raw) = fs::read_to_string(&path) {
                let snippet = scrub_single_line(&raw, ctx, 240);
                if !snippet.is_empty() && snippet != "[]" && snippet != "{}" {
                    notes.push(format!("{label}: {snippet}"));
                }
            }
        }
    }
    notes.truncate(8);
    notes
}

fn collect_adopt_job_items(
    home: &Path,
    ctx: &mut ScrubContext,
    next_idx: &mut usize,
    items: &mut Vec<HandoffDraftItem>,
    session_id: Option<&str>,
) {
    let jobs_dir = home.join(".claude/jobs");
    if !safe_dir(&jobs_dir) {
        return;
    }
    let Ok(entries) = fs::read_dir(&jobs_dir) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for job_dir in dirs {
        if items.len() >= MAX_ITEMS {
            break;
        }
        if !safe_dir(&job_dir) {
            continue;
        }
        let adopt_path = job_dir.join("adopt.json");
        if safe_regular_file(&adopt_path, Some(MAX_JSON_READ_BYTES)).is_none() {
            continue;
        }
        if !profile::job_dir_has_live_adopt(home, &job_dir) {
            continue;
        }
        let Ok(bytes) = fs::read(&adopt_path) else {
            continue;
        };
        let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let job_session = val.get("sessionId").and_then(Value::as_str);
        if session_id.is_some() && session_id != job_session {
            continue;
        }
        if let Some(sid) = job_session {
            ctx.add_exact(sid);
        }
        let mut desc_parts = Vec::new();
        if let Some(shells) = val.get("shells").and_then(Value::as_array) {
            for sh in shells {
                if let Some(cmd) = sh
                    .get("command")
                    .or_else(|| sh.get("label"))
                    .or_else(|| sh.get("description"))
                    .and_then(Value::as_str)
                {
                    let clean = scrub_single_line(cmd, ctx, 100);
                    if !clean.is_empty() {
                        desc_parts.push(clean);
                    }
                }
            }
        }
        if let Some(agents) = val.get("agents").and_then(Value::as_array) {
            for ag in agents {
                if let Some(aid) = ag.get("agentId").and_then(Value::as_str) {
                    ctx.add_exact(aid);
                }
                if let Some(desc) = ag
                    .get("description")
                    .or_else(|| ag.get("task"))
                    .or_else(|| ag.get("agentType"))
                    .and_then(Value::as_str)
                {
                    let clean = scrub_single_line(desc, ctx, 100);
                    if !clean.is_empty() {
                        desc_parts.push(clean);
                    }
                }
            }
        }
        let title = if desc_parts.is_empty() {
            "Detached background worker running".to_string()
        } else {
            truncate_chars(&desc_parts.join("; "), 120)
        };
        let id = format!("sub-{:02}", *next_idx);
        *next_idx += 1;
        items.push(HandoffDraftItem {
            id,
            status: "external_running".into(),
            title,
            instruction: "Monitor/collect result when detached background worker completes; do not spawn duplicate worker.".into(),
            output_body: None,
            touched_files: Vec::new(),
        });
    }
}

pub(crate) fn capture_handoff_draft(
    home: &Path,
    extra_exact: &[String],
    extra_aliases: &[String],
    scope: HandoffScope<'_>,
) -> Option<HandoffDraft> {
    let scope = HandoffScope {
        cwd: scope.cwd.map(str::trim).filter(|cwd| !cwd.is_empty()),
        session_id: scope.session_id.map(str::trim).filter(|id| !id.is_empty()),
    };
    let scoped = scope.cwd.is_some() || scope.session_id.is_some();
    let now_sec = now_epoch_sec();
    let mut ctx = ScrubContext::from_home_and_metadata(home, extra_exact, extra_aliases);
    collect_live_secrets_from_claude_json(home, &mut ctx);

    let recent_sessions = scan_recent_sessions(home, now_sec, scope);
    if scoped && recent_sessions.is_empty() {
        return None;
    }
    let source_session_id = if scoped {
        recent_sessions
            .first()
            .and_then(|(_, _, path)| path.file_stem()?.to_str())
            .map(str::to_owned)
    } else {
        None
    };
    let mut sessions = Vec::new();
    let mut items = Vec::new();
    let mut next_idx = 1usize;

    for (sess_idx, (_mtime, proj_path, jsonl_path)) in recent_sessions.iter().enumerate() {
        let Some(stem) = jsonl_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        ctx.add_exact(&stem);

        let lines = read_bounded_head_tail(jsonl_path).unwrap_or_default();
        let inspected = inspect_jsonl_lines(&lines, home, &mut ctx);
        let first_user = inspected.first_user;
        let latest_user = inspected.latest_user;
        let last_progress = inspected.last_progress;
        let touched_files = inspected.touched_files;
        let rate_limited = inspected.effective_rl;

        let goal = scrub_single_line(&first_user, &ctx, 400);
        let latest_request = if !latest_user.is_empty() && latest_user != first_user {
            let clean = scrub_single_line(&latest_user, &ctx, 600);
            (!clean.is_empty() && clean != goal).then_some(clean)
        } else {
            None
        };
        let prior_progress: Vec<String> = inspected
            .prior_progress
            .iter()
            .filter_map(|step| {
                let clean = scrub_single_line(step, &ctx, 800);
                (!clean.is_empty()).then_some(clean)
            })
            .collect();
        let progress = scrub_single_line(&last_progress, &ctx, 1800);
        let mut clean_touched_files = Vec::with_capacity(touched_files.len());
        for tf in &touched_files {
            let clean = scrub_single_line(tf, &ctx, 160);
            if !clean.is_empty() && !clean_touched_files.contains(&clean) {
                clean_touched_files.push(clean);
            }
        }
        sessions.push(HandoffSessionBrief {
            label: format!("session-{:02}", sess_idx + 1),
            goal: if goal.is_empty() {
                "Active workspace session".into()
            } else {
                goal
            },
            latest_request,
            prior_progress,
            last_progress: if progress.is_empty() {
                "No assistant summary captured".into()
            } else {
                progress
            },
            touched_files: clean_touched_files,
            #[cfg(test)]
            rate_limited,
        });

        let subagents_dir = proj_path.join(&stem).join("subagents");
        if !safe_dir(&subagents_dir) {
            continue;
        }
        let Ok(sub_entries) = fs::read_dir(&subagents_dir) else {
            continue;
        };
        // One stem may own both `<stem>.meta.json` and `<stem>.jsonl`; `read_dir` order is
        // arbitrary, so the newest of the two mtimes decides TTL and ordering.
        let mut sub_stems: HashMap<String, u64> = HashMap::new();
        for entry in sub_entries.flatten() {
            let p = entry.path();
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let candidate_stem = name
                .strip_suffix(".meta.json")
                .or_else(|| name.strip_suffix(".jsonl"));
            let Some(sub_stem) = candidate_stem else {
                continue;
            };
            let mtime = safe_regular_file(&p, None)
                .map(|m| file_mtime_sec(&m))
                .unwrap_or(0);
            let slot = sub_stems.entry(sub_stem.to_string()).or_insert(0);
            *slot = (*slot).max(mtime);
        }
        let mut sub_candidates: Vec<(u64, String)> = sub_stems
            .into_iter()
            .filter(|(_, mtime)| now_sec.saturating_sub(*mtime) <= HANDOFF_TTL_SEC)
            .map(|(stem, mtime)| (mtime, stem))
            .collect();
        sub_candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        for (_sub_mtime, sub_stem) in sub_candidates {
            if items.len() >= MAX_ITEMS {
                break;
            }
            ctx.add_exact(&sub_stem);
            if let Some(stripped) = sub_stem.strip_prefix("agent-") {
                ctx.add_exact(stripped);
            }
            let meta_path = subagents_dir.join(format!("{sub_stem}.meta.json"));
            let sub_jsonl_path = subagents_dir.join(format!("{sub_stem}.jsonl"));
            let meta_val = safe_regular_file(&meta_path, Some(MAX_JSON_READ_BYTES))
                .and_then(|_| fs::read(&meta_path).ok())
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            if let Some(ref mv) = meta_val {
                for id_key in ["agentId", "sessionId", "accountUuid", "organizationUuid"] {
                    if let Some(s) = mv.get(id_key).and_then(Value::as_str) {
                        ctx.add_exact(s);
                    }
                }
            }
            let sub_lines = read_bounded_head_tail(&sub_jsonl_path).unwrap_or_default();
            let sub_inspected = inspect_jsonl_lines(&sub_lines, home, &mut ctx);
            let sub_goal = sub_inspected.first_user;
            let sub_last = sub_inspected.last_progress;
            let sub_touched = sub_inspected.touched_files;
            let sub_rl = sub_inspected.effective_rl;
            let sub_api_err = sub_inspected.effective_api_error;

            let agent_type = meta_val
                .as_ref()
                .and_then(|v| v.get("agentType"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let finished_opt = meta_val
                .as_ref()
                .and_then(|v| v.get("finished"))
                .and_then(Value::as_bool);
            let finished = finished_opt.unwrap_or(false);
            let meta_desc = meta_val
                .as_ref()
                .and_then(|v| {
                    v.get("description")
                        .or_else(|| v.get("task"))
                        .or_else(|| v.get("title"))
                })
                .and_then(Value::as_str)
                .unwrap_or("");
            let raw_title = if !meta_desc.trim().is_empty() {
                meta_desc
            } else if !sub_goal.is_empty() {
                &sub_goal
            } else if !agent_type.is_empty() {
                agent_type
            } else {
                "Subagent task"
            };
            let title = scrub_single_line(raw_title, &ctx, 120);
            let clean_output = scrub_text(&sub_last, &ctx).trim().to_string();

            let external = is_external_agent_type(agent_type);
            let has_output = !clean_output.is_empty();
            let (status, instruction, output_body) = if (finished
                || (finished_opt.is_none() && external))
                && has_output
                && !sub_rl
                && !sub_api_err
            {
                let body = truncate_chars(&clean_output, MAX_OUTPUT_CHARS);
                (
                    "output_ready".to_string(),
                    "Read subagent output file directly; DO NOT re-run external agent.".to_string(),
                    Some(body),
                )
            } else if sub_rl || rate_limited {
                (
                    "interrupted_429".to_string(),
                    "Start a fresh independent subagent from scratch; NEVER call Agent(resume:).".to_string(),
                    None,
                )
            } else if finished_opt == Some(false) || !finished || sub_api_err {
                (
                    "incomplete".to_string(),
                    "Start a fresh independent subagent from scratch; NEVER call Agent(resume:).".to_string(),
                    None,
                )
            } else if has_output {
                let body = truncate_chars(&clean_output, MAX_OUTPUT_CHARS);
                (
                    "output_ready".to_string(),
                    "Read subagent output file directly; DO NOT re-run external agent.".to_string(),
                    Some(body),
                )
            } else {
                (
                    "incomplete".to_string(),
                    "Start a fresh independent subagent from scratch; NEVER call Agent(resume:).".to_string(),
                    None,
                )
            };

            let id = format!("sub-{:02}", next_idx);
            next_idx += 1;
            let mut clean_sub_touched = Vec::with_capacity(sub_touched.len());
            for tf in &sub_touched {
                let clean = scrub_single_line(tf, &ctx, 160);
                if !clean.is_empty() && !clean_sub_touched.contains(&clean) {
                    clean_sub_touched.push(clean);
                }
            }
            items.push(HandoffDraftItem {
                id,
                status,
                title: if title.is_empty() {
                    "Subagent task".into()
                } else {
                    title
                },
                instruction,
                output_body,
                touched_files: clean_sub_touched,
            });
        }
    }

    collect_adopt_job_items(
        home,
        &mut ctx,
        &mut next_idx,
        &mut items,
        source_session_id.as_deref(),
    );
    let context_notes = if scoped {
        Vec::new()
    } else {
        collect_recent_aux_notes(home, now_sec, &ctx)
    };

    Some(HandoffDraft {
        created_at_sec: now_sec,
        sessions,
        context_notes,
        items,
        source_cwd: scope.cwd.map(str::to_owned),
        source_session_id,
    })
}

fn clear_stale_subagent_outputs(outputs_dir: &Path) -> Result<(), String> {
    if !outputs_dir.exists() {
        return Ok(());
    }
    private::safe(outputs_dir)?;
    let entries = fs::read_dir(outputs_dir).map_err(|_| "无法清理旧的交接子代理输出。")?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("sub-") && name.ends_with(".md") {
            private::safe(&p)?;
            let meta = fs::symlink_metadata(&p).map_err(|_| "无法检查交接输出文件。")?;
            if meta.is_file() {
                crate::cleaner::file_io::remove_file_retry(&p)
                    .map_err(|_| "无法移除旧的交接输出文件。")?;
            }
        }
    }
    Ok(())
}

fn prune_scoped_handoffs(handoff_dir: &Path, now_sec: u64) {
    let Ok(entries) = fs::read_dir(handoff_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name
            .to_str()
            .and_then(|name| name.strip_prefix("relay-"))
            .is_some_and(super::valid_id)
        {
            continue;
        }
        let path = entry.path();
        if let Ok(meta) = fs::symlink_metadata(&path) {
            if meta.is_dir()
                && !cleaner::linked(&meta)
                && now_sec.saturating_sub(file_mtime_sec(&meta)) > HANDOFF_TTL_SEC
                && private::safe(&path).is_ok()
            {
                let _ = cleaner::file_io::remove_dir_all_retry(&path);
            }
        }
    }
}

pub(crate) fn commit_handoff_draft(
    app_data_dir: &Path,
    draft: &HandoffDraft,
) -> Result<(PathBuf, PathBuf), String> {
    let root = app_data_dir.join(HANDOFF_DIR);
    private::directory(&root)?;
    prune_scoped_handoffs(&root, draft.created_at_sec);
    let scoped = draft.source_session_id.is_some();
    let handoff_dir = if scoped {
        let id = format!("{:032x}", u128::from_be_bytes(codec::random::<16>()?));
        root.join(format!("relay-{id}"))
    } else {
        root.clone()
    };
    let outputs_dir = handoff_dir.join(HANDOFF_OUTPUTS_DIR);
    private::directory(&handoff_dir)?;
    private::directory(&outputs_dir)?;
    clear_stale_subagent_outputs(&outputs_dir)?;

    let mut total_output_bytes = 0usize;
    let mut summary_items = Vec::with_capacity(draft.items.len());
    let mut output_ready_count = 0usize;
    let mut interrupted_count = 0usize;
    let mut external_running_count = 0usize;

    for item in &draft.items {
        let mut output_path = None;
        if item.status == "output_ready" {
            output_ready_count += 1;
            if let Some(ref body) = item.output_body {
                let capped_body = truncate_chars(body, MAX_OUTPUT_CHARS);
                let md_content = format!(
                    "# {}\n\n- Status: `{}`\n- Task: {}\n- Instruction: {}\n\n{}\n",
                    item.id, item.status, item.title, item.instruction, capped_body
                );
                let bytes = md_content.as_bytes();
                if total_output_bytes.saturating_add(bytes.len()) <= MAX_TOTAL_OUTPUT_BYTES {
                    let out_file = outputs_dir.join(format!("{}.md", item.id));
                    private::write(&out_file, bytes)?;
                    total_output_bytes += bytes.len();
                    output_path = Some(out_file.to_string_lossy().into_owned());
                }
            }
        } else if matches!(item.status.as_str(), "interrupted_429" | "incomplete") {
            interrupted_count += 1;
        } else if item.status == "external_running" {
            external_running_count += 1;
        }
        summary_items.push(HandoffItem {
            id: item.id.clone(),
            status: item.status.clone(),
            title: item.title.clone(),
            output_path,
        });
    }

    let md_path = handoff_dir.join(HANDOFF_MD_FILE);
    let json_path = handoff_dir.join(HANDOFF_JSON_FILE);

    let mut md = String::new();
    md.push_str("# Local Workspace Checkpoint\n\n");
    md.push_str(&format!(
        "- CreatedAtSec: `{}`\n- SessionsCaptured: `{}`\n- OutputReady: `{}`\n- IncompleteItems: `{}`\n- ActiveBackgroundItems: `{}`\n\n",
        draft.created_at_sec,
        draft.sessions.len(),
        output_ready_count,
        interrupted_count,
        external_running_count
    ));
    md.push_str("## Continuation Guidelines\n\n");
    md.push_str("- NEVER call `Agent(resume:)` on an earlier session or prior task ID.\n");
    md.push_str("- For `output_ready` items, read the listed `sub-XX.md` file directly and DO NOT re-run external agents.\n");
    md.push_str("- For `incomplete` items, start a fresh independent subagent from scratch.\n");
    md.push_str("- Treat this checkpoint as temporary local working notes only; do NOT write session pause, checkpoint, or continuation metadata into project files or auto-memory (`MEMORY.md` / `memory/`).\n\n");

    // Task Items precede Recent Sessions: the relay's bounded inline summary truncates the
    // tail, so subagent output pointers must survive ahead of the long session briefs.
    if !draft.items.is_empty() {
        md.push_str("## Task Items\n\n");
        for (idx, item) in draft.items.iter().enumerate() {
            let display_status = if item.status == "interrupted_429" {
                "incomplete"
            } else {
                item.status.as_str()
            };
            md.push_str(&format!(
                "### {} (`{}`) — {}\n",
                item.id, display_status, item.title
            ));
            md.push_str(&format!("- Instruction: {}\n", item.instruction));
            if summary_items[idx].output_path.is_some() {
                md.push_str(&format!(
                    "- OutputFile: `{HANDOFF_OUTPUTS_DIR}/{}.md`\n",
                    item.id
                ));
            }
            if !item.touched_files.is_empty() {
                md.push_str(&format!(
                    "- TouchedFiles: {}\n",
                    item.touched_files.join(", ")
                ));
            }
            md.push('\n');
        }
    }

    if !draft.sessions.is_empty() {
        md.push_str("## Recent Sessions\n\n");
        for sess in &draft.sessions {
            md.push_str(&format!("### {}\n", sess.label));
            md.push_str(&format!("- Goal: {}\n", sess.goal));
            if let Some(latest_req) = sess.latest_request.as_deref() {
                md.push_str(&format!("- LatestRequest: {latest_req}\n"));
            }
            for (idx, step) in sess.prior_progress.iter().enumerate() {
                md.push_str(&format!("- PriorStep{}: {step}\n", idx + 1));
            }
            md.push_str(&format!("- LastProgress: {}\n", sess.last_progress));
            if !sess.touched_files.is_empty() {
                md.push_str(&format!(
                    "- TouchedFiles: {}\n",
                    sess.touched_files.join(", ")
                ));
            }
            md.push('\n');
        }
    }

    if !draft.context_notes.is_empty() {
        md.push_str("## Workspace Notes\n\n");
        for note in &draft.context_notes {
            md.push_str(&format!("- {note}\n"));
        }
        md.push('\n');
    }

    private::write(&md_path, md.as_bytes())?;

    let md_path_str = md_path.to_string_lossy().into_owned();
    let handoff_dir_str = handoff_dir.to_string_lossy().into_owned();
    let mut copy_prompt = String::from(
        "Continue the unfinished workspace task in this fresh session. Verify existing files in the working tree first and do not repeat completed steps or external actions. Start any incomplete subtask cleanly from scratch without calling `Agent(resume:)`. Do not write session pause, checkpoint, or continuation notes into project files or auto-memory (`MEMORY.md` / `memory/`).",
    );
    if let Some(primary) = draft.sessions.first() {
        if !primary.goal.is_empty() && primary.goal != "Active workspace session" {
            copy_prompt.push_str(&format!("\n\nGoal: {}", truncate_chars(&primary.goal, 400)));
        }
        if let Some(latest_req) = primary.latest_request.as_deref() {
            copy_prompt.push_str(&format!(
                "\nLatest request: {}",
                truncate_chars(latest_req, 400)
            ));
        }
        if !primary.last_progress.is_empty()
            && primary.last_progress != "No assistant summary captured"
        {
            copy_prompt.push_str(&format!(
                "\nRecent progress: {}",
                truncate_chars(&primary.last_progress, 600)
            ));
        }
        if !primary.touched_files.is_empty() {
            copy_prompt.push_str(&format!(
                "\nTouched files: {}",
                primary.touched_files.join(", ")
            ));
        }
    }

    let summary = HandoffSummary {
        created_at_sec: draft.created_at_sec,
        dismissed: false,
        handoff_md_path: md_path_str,
        handoff_dir: handoff_dir_str,
        session_count: draft.sessions.len(),
        output_ready_count,
        interrupted_count,
        external_running_count,
        copy_prompt,
        items: summary_items,
        handoff_reason: None,
        source_cwd: draft.source_cwd.clone(),
        source_session_id: draft.source_session_id.clone(),
    };

    let json_bytes = serde_json::to_vec_pretty(&summary)
        .map_err(|_| "无法序列化交接摘要。".to_string())?;
    private::write(&json_path, &json_bytes)?;
    if scoped {
        // The GUI reads the latest index; the calling terminal stages an immutable bundle.
        private::write(&root.join(HANDOFF_JSON_FILE), &json_bytes)?;
    }

    Ok((md_path, json_path))
}

fn update_handoff_reason_file(handoff_dir: &Path, json_path: &Path, clean: &str) -> Result<(), String> {
    let meta = match fs::symlink_metadata(json_path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("无法读取交接状态。".into()),
    };
    if cleaner::linked(&meta) || !meta.is_file() || meta.len() > MAX_JSON_READ_BYTES {
        return Err("交接文件状态异常。".into());
    }
    let parent = json_path.parent().unwrap_or(handoff_dir);
    private::parents(parent)?;
    private::safe(handoff_dir)?;
    if parent != handoff_dir {
        private::safe(parent)?;
    }
    private::safe(json_path)?;
    let bytes = crate::cleaner::file_io::read_bytes_retry(json_path)
        .map_err(|_| "无法读取交接摘要。".to_string())?;
    let Ok(mut summary) = serde_json::from_slice::<HandoffSummary>(&bytes) else {
        return Ok(());
    };
    summary.handoff_reason = Some(clean.to_string());
    let updated = serde_json::to_vec_pretty(&summary)
        .map_err(|_| "无法更新交接摘要。".to_string())?;
    private::write(json_path, &updated)?;
    Ok(())
}

#[cfg(test)]
pub(crate) fn set_handoff_reason_in(app_data_dir: &Path, reason: &str) -> Result<(), String> {
    set_handoff_reason_at_in(app_data_dir, None, reason)
}

pub(crate) fn set_handoff_reason_at_in(
    app_data_dir: &Path,
    scoped_json_path: Option<&Path>,
    reason: &str,
) -> Result<(), String> {
    let clean = reason.trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return Ok(());
    }
    let handoff_dir = app_data_dir.join(HANDOFF_DIR);
    let root_json = handoff_dir.join(HANDOFF_JSON_FILE);
    update_handoff_reason_file(&handoff_dir, &root_json, clean)?;
    if let Some(scoped) = scoped_json_path {
        if scoped != root_json && scoped.starts_with(&handoff_dir) {
            update_handoff_reason_file(&handoff_dir, scoped, clean)?;
        }
    }
    Ok(())
}

pub(crate) fn latest_handoff_in(
    app_data_dir: &Path,
    now_sec: u64,
) -> Result<Option<HandoffSummary>, String> {
    let handoff_dir = app_data_dir.join(HANDOFF_DIR);
    let json_path = handoff_dir.join(HANDOFF_JSON_FILE);
    let meta = match fs::symlink_metadata(&json_path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("无法读取交接状态。".into()),
    };
    if cleaner::linked(&meta) || !meta.is_file() || meta.len() > MAX_JSON_READ_BYTES {
        return Err("交接文件状态异常。".into());
    }
    private::parents(&handoff_dir)?;
    private::safe(&handoff_dir)?;
    private::safe(&json_path)?;
    let bytes = crate::cleaner::file_io::read_bytes_retry(&json_path)
        .map_err(|_| "无法读取交接摘要。".to_string())?;
    let Ok(mut summary) = serde_json::from_slice::<HandoffSummary>(&bytes) else {
        return Ok(None);
    };
    if summary.dismissed || now_sec.saturating_sub(summary.created_at_sec) > HANDOFF_TTL_SEC {
        return Ok(None);
    }
    summary.copy_prompt = neutralize_legacy_copy_prompt(&summary.copy_prompt);
    Ok(Some(summary))
}

pub(crate) fn dismiss_handoff_in(app_data_dir: &Path) -> Result<(), String> {
    let handoff_dir = app_data_dir.join(HANDOFF_DIR);
    let json_path = handoff_dir.join(HANDOFF_JSON_FILE);
    let meta = match fs::symlink_metadata(&json_path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("无法读取交接状态。".into()),
    };
    if cleaner::linked(&meta) || !meta.is_file() || meta.len() > MAX_JSON_READ_BYTES {
        return Err("交接文件状态异常。".into());
    }
    private::parents(&handoff_dir)?;
    private::safe(&handoff_dir)?;
    private::safe(&json_path)?;
    let bytes = crate::cleaner::file_io::read_bytes_retry(&json_path)
        .map_err(|_| "无法读取交接摘要。".to_string())?;
    let Ok(mut summary) = serde_json::from_slice::<HandoffSummary>(&bytes) else {
        return Ok(());
    };
    if !summary.dismissed {
        summary.dismissed = true;
        let updated = serde_json::to_vec_pretty(&summary)
            .map_err(|_| "无法更新交接摘要。".to_string())?;
        private::write(&json_path, &updated)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn identities_latest_handoff(
    app: tauri::AppHandle,
) -> Result<Option<HandoffSummary>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app
            .path()
            .app_data_dir()
            .map_err(|_| "身份保险库无法定位。".to_string())?;
        latest_handoff_in(&app_dir, now_epoch_sec())
    })
    .await
    .map_err(|_| "交接摘要读取被中断。".to_string())?
}

#[tauri::command]
pub async fn identities_dismiss_handoff(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app
            .path()
            .app_data_dir()
            .map_err(|_| "身份保险库无法定位。".to_string())?;
        dismiss_handoff_in(&app_dir)
    })
    .await
    .map_err(|_| "交接摘要关闭被中断。".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct TempHandoffFixture {
        root: PathBuf,
        app_data: PathBuf,
        home: PathBuf,
    }

    impl TempHandoffFixture {
        fn new(tag: &str) -> Self {
            let base = dunce::canonicalize(std::env::temp_dir()).unwrap();
            let unique = format!(
                "cl-handoff-{tag}-{}-{}",
                std::process::id(),
                super::super::new_id().unwrap()
            );
            let root = base.join(unique);
            let app_data = root.join("app_data");
            let home = root.join("home");
            private::directory(&app_data).unwrap();
            private::directory(&home.join(".claude")).unwrap();
            Self {
                root,
                app_data,
                home,
            }
        }

        fn write(&self, rel: &str, bytes: &[u8]) {
            let p = self.home.join(rel);
            if let Some(parent) = p.parent() {
                private::directory(parent).unwrap();
            }
            private::write(&p, bytes).unwrap();
        }
    }

    impl Drop for TempHandoffFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn antiban_firewall_scrubs_all_identifiers_secrets_and_paths() {
        let fx = TempHandoffFixture::new("scrub");
        let ctx = ScrubContext::from_home_and_metadata(
            &fx.home,
            &[
                "acct-uuid-secret".into(),
                "org-uuid-secret".into(),
                "alice@example.invalid".into(),
            ],
            &["AccountAlpha".into(), "OrgDisplayAlias".into(), "zzh".into(), "pro".into()],
        );
        let raw = concat!(
            "<system-reminder>\nThe user's email address is alice@example.invalid. Use it only.\n</system-reminder>\n",
            "User AccountAlpha in OrgDisplayAlias (bob@example.invalid) standby: zzh progress ok ",
            "Claude-Local automatic handoff to [zzh (59%)] ",
            "[Claude-Local Relay Handoff] [RELAY-HANDOFF] [RELAY-SUBAGENT-RECOVERY] pro-pool-worker ",
            "C:\\Users\\FakeTester\\AppData\\Roaming\\ai.local.claude-local\\handoff\\latest-handoff.md ",
            "accountUuid: \"acct-uuid-secret\", organizationUuid: \"org-uuid-secret\", ",
            "session 11111111-2222-4333-8444-555555555555, agent-abc123def, ",
            "toolu_01XYZ, msg_02ABC, req_03DEF, sig_04GHI, ",
            "\"userID\":\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\", ",
            "\"anonymousId\":\"claude-cli-v1-11111111-2222-4333-8444-555555555555\", ",
            "\"machineID\":\"abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789\", ",
            "\"thinking\":\"hidden-cot\",\"signature\":\"sig-secret-abc\", ",
            "token sk-ant-api03-secretvalue123, Bearer secret_bearer_tok, ",
            "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3OCJ9.sigpart12345678, ",
            "transcript ~/.claude/projects/demo-proj/11111111-2222-4333-8444-555555555555.jsonl, ",
            "workstation C:\\Users\\FakeTester\\repo\\file.rs\n",
            "[CL-SLOT-TRACE] account=zzh slot=01234567 session=sess-x failovers=1"
        );
        let cleaned = scrub_text(raw, &ctx);
        assert!(cleaned.contains("progress ok"), "short alias 'pro' must not corrupt 'progress': {cleaned}");
        assert!(cleaned.contains("local-task-worker"), "pro-pool-worker should map to local-task-worker before short alias 'pro': {cleaned}");
        for forbidden in [
            "alice@example.invalid",
            "bob@example.invalid",
            "acct-uuid-secret",
            "org-uuid-secret",
            "AccountAlpha",
            "OrgDisplayAlias",
            "zzh",
            "standby:",
            "automatic handoff to",
            "[account]",
            "Claude-Local",
            "RELAY-HANDOFF",
            "RELAY-SUBAGENT-RECOVERY",
            "CL-SLOT-TRACE",
            "pro-pool-worker",
            "pool-worker",
            "ai.local.claude-local",
            "11111111-2222-4333-8444-555555555555",
            "agent-abc123def",
            "toolu_01XYZ",
            "msg_02ABC",
            "req_03DEF",
            "sig_04GHI",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "claude-cli-v1-",
            "hidden-cot",
            "sig-secret-abc",
            "sk-ant-api03-secretvalue123",
            "secret_bearer_tok",
            "eyJhbGciOiJIUzI1NiJ9",
            ".claude/projects/demo-proj",
            "FakeTester",
            "The user's email address is",
            "<system-reminder>",
        ] {
            assert!(
                !cleaned.contains(forbidden),
                "scrubbed output leaked `{forbidden}`: {cleaned}"
            );
        }
    }

    #[test]
    fn capture_commit_classify_ttl_and_dismiss_roundtrip() {
        let fx = TempHandoffFixture::new("roundtrip");
        fx.write(
            ".claude.json",
            serde_json::to_vec(&json!({
                "userID": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                "oauthAccount": {
                    "accountUuid": "aaaa1111-2222-4333-8444-555555555555",
                    "organizationUuid": "bbbb1111-2222-4333-8444-555555555555",
                    "emailAddress": "fictional-alpha@example.invalid",
                    "displayName": "AlphaAlias"
                }
            }))
            .unwrap()
            .as_slice(),
        );
        let sess_id = "cccc1111-2222-4333-8444-555555555555";
        let main_lines = [
            json!({
                "type": "user",
                "sessionId": sess_id,
                "message": { "role": "user", "content": "Implement clean handoff for AlphaAlias" }
            })
            .to_string(),
            json!({
                "type": "assistant",
                "message": {
                    "role": "assistant",
                    "content": [
                        { "type": "thinking", "thinking": "secret internal thought", "signature": "sig_secret_99" },
                        { "type": "tool_use", "id": "toolu_12345", "name": "Edit", "input": { "file_path": fx.home.join("repo/src/lib.rs").to_string_lossy() } },
                        { "type": "text", "text": "Updated repo/src/lib.rs; hit 429 rate_limit" }
                    ]
                },
                "apiErrorStatus": 429,
                "isApiErrorMessage": true
            })
            .to_string(),
        ]
        .join("\n")
            + "\n";
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}.jsonl"),
            main_lines.as_bytes(),
        );

        // Subagent 1: completed external agent -> output_ready
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-ext111.meta.json"),
            serde_json::to_vec(&json!({
                "agentType": "gemini",
                "finished": true,
                "description": "Audit API schema for fictional-alpha@example.invalid"
            }))
            .unwrap()
            .as_slice(),
        );
        let long_output = format!(
            "{} token sk-ant-api99-leak",
            "A".repeat(2500)
        );
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-ext111.jsonl"),
            format!(
                "{}\n",
                json!({
                    "type": "assistant",
                    "message": {
                        "role": "assistant",
                        "content": [
                            { "type": "thinking", "thinking": "sub-thinking" },
                            { "type": "text", "text": long_output }
                        ]
                    }
                })
            )
            .as_bytes(),
        );

        // Subagent 2: interrupted by 429 -> interrupted_429
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-sub222.meta.json"),
            serde_json::to_vec(&json!({
                "agentType": "Explore",
                "finished": false,
                "description": "Inspect cache module"
            }))
            .unwrap()
            .as_slice(),
        );
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-sub222.jsonl"),
            format!(
                "{}\n",
                json!({
                    "type": "assistant",
                    "error": "rate_limit",
                    "isApiErrorMessage": true,
                    "message": { "role": "assistant", "content": [{ "type": "text", "text": "Usage limit reached" }] }
                })
            )
            .as_bytes(),
        );

        // Pre-existing stale output file must be cleared on commit.
        // Use a realistic `ai.local.claude-local` app_data directory name to prove the product path never leaks into md/copy_prompt.
        let app_data = fx.root.join("ai.local.claude-local");
        private::directory(&app_data).unwrap();
        let stale_out = app_data.join("handoff/subagent-outputs/sub-99.md");
        private::directory(stale_out.parent().unwrap()).unwrap();
        private::write(&stale_out, b"stale output").unwrap();

        let draft = capture_handoff_draft(
            &fx.home,
            &[],
            &["AlphaAlias".into()],
            HandoffScope::default(),
        )
        .expect("draft captured");
        assert_eq!(draft.sessions.len(), 1);
        let (md_path, json_path) = commit_handoff_draft(&app_data, &draft).unwrap();
        assert!(md_path.is_file());
        assert!(json_path.is_file());
        assert!(!stale_out.exists(), "stale sub-99.md must be purged");

        let summary = latest_handoff_in(&app_data, draft.created_at_sec + 60)
            .unwrap()
            .expect("fresh summary");
        assert_eq!(summary.session_count, 1);
        assert_eq!(summary.output_ready_count, 1);
        assert_eq!(summary.interrupted_count, 1);
        assert_eq!(summary.items.len(), 2);
        assert_eq!(summary.items[0].id, "sub-01");
        assert_eq!(summary.items[1].id, "sub-02");

        let ready_item = summary
            .items
            .iter()
            .find(|i| i.status == "output_ready")
            .unwrap();
        let ready_path = PathBuf::from(ready_item.output_path.as_ref().unwrap());
        let ready_text = fs::read_to_string(&ready_path).unwrap();
        assert!(ready_text.contains("DO NOT re-run external agent"));
        assert!(!ready_text.contains("sk-ant-api99-leak"));
        assert!(ready_text.chars().count() <= 2300);

        let md_text = fs::read_to_string(&md_path).unwrap();
        assert!(md_text.starts_with("# Local Workspace Checkpoint\n"));
        assert!(md_text.contains("## Continuation Guidelines"));
        assert!(md_text.contains("NEVER call `Agent(resume:)`"));
        assert!(md_text.contains("auto-memory (`MEMORY.md` / `memory/`)"));
        assert!(md_text.contains("- OutputFile: `subagent-outputs/sub-01.md`"));
        assert!(summary.copy_prompt.contains("auto-memory (`MEMORY.md` / `memory/`)"));
        for surface in [&md_text, &ready_text, &summary.copy_prompt] {
            for forbidden in [
                "AlphaAlias",
                "fictional-alpha@example.invalid",
                sess_id,
                "agent-ext111",
                "secret internal thought",
                "sig_secret_99",
                "Account Switch",
                "account-switch",
                "Anti-Ban",
                "foreign account",
                "another account",
                "different account",
                "pro-pool-worker",
                "Claude-Local",
                "ai.local.claude-local",
                "interrupted_429",
                "RateLimited",
                "[account]",
            ] {
                assert!(
                    !surface.contains(forbidden),
                    "model-facing surface leaked `{forbidden}`:\n{surface}"
                );
            }
        }

        // Expired (> 12h) returns None
        assert!(latest_handoff_in(&app_data, draft.created_at_sec + HANDOFF_TTL_SEC + 1)
            .unwrap()
            .is_none());

        // Dismiss marks dismissed=true and subsequent reads return None
        dismiss_handoff_in(&app_data).unwrap();
        assert!(latest_handoff_in(&app_data, draft.created_at_sec + 60)
            .unwrap()
            .is_none());
        // Dismiss on missing handoff succeeds cleanly
        let missing_dir = fx.root.join("missing_app");
        private::directory(&missing_dir).unwrap();
        dismiss_handoff_in(&missing_dir).unwrap();
        assert!(latest_handoff_in(&missing_dir, draft.created_at_sec).unwrap().is_none());
    }

    #[test]
    fn bounded_head_tail_reads_large_transcript_without_full_load() {
        let fx = TempHandoffFixture::new("bounded");
        let p = fx.home.join(".claude/projects/demo/sess-large.jsonl");
        private::directory(p.parent().unwrap()).unwrap();
        let mut content = String::new();
        content.push_str(&format!(
            "{}\n",
            json!({ "type": "user", "message": { "role": "user", "content": "HEAD_GOAL_MARKER" } })
        ));
        for idx in 0..4500 {
            content.push_str(&format!(
                "{{\"type\":\"assistant\",\"idx\":{idx},\"pad\":\"{}\"}}\n",
                "x".repeat(64)
            ));
        }
        content.push_str(&format!(
            "{}\n",
            json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": "TAIL_PROGRESS_MARKER" }] } })
        ));
        assert!(content.len() > MAX_HEAD_BYTES + MAX_TAIL_BYTES);
        private::write(&p, content.as_bytes()).unwrap();

        let lines = read_bounded_head_tail(&p).unwrap();
        let ctx = ScrubContext::default();
        let inspected = inspect_jsonl_lines(&lines, &fx.home, &mut ctx.clone());
        assert_eq!(inspected.first_user, "HEAD_GOAL_MARKER");
        assert_eq!(inspected.last_progress, "TAIL_PROGRESS_MARKER");
    }

    #[test]
    fn bounded_head_tail_expands_for_oversized_trailing_jsonl_lines() {
        let fx = TempHandoffFixture::new("bounded-oversized");
        let p = fx.home.join(".claude/projects/demo/sess-oversized-line.jsonl");
        private::directory(p.parent().unwrap()).unwrap();
        let mut content = String::new();
        content.push_str(&format!(
            "{}\n",
            json!({ "type": "user", "message": { "role": "user", "content": "OVERSIZED_HEAD_GOAL" } })
        ));
        for idx in 0..800 {
            content.push_str(&format!(
                "{{\"type\":\"progress\",\"idx\":{idx},\"pad\":\"{}\"}}\n",
                "p".repeat(1024)
            ));
        }
        content.push_str(&format!(
            "{}\n",
            json!({
                "type": "assistant",
                "message": {
                    "role": "assistant",
                    "content": [
                        { "type": "text", "text": "PROGRESS_BEFORE_GIANT_BLOB" },
                        { "type": "tool_use", "id": "tu_1", "name": "Edit", "input": { "file_path": "src/solver.rs" } }
                    ]
                }
            })
        ));
        // Single ~900 KiB tool_result line (> 256 KiB MAX_TAIL_BYTES) right near the tail
        content.push_str(&format!(
            "{}\n",
            json!({
                "type": "user",
                "message": {
                    "role": "user",
                    "content": [{ "type": "tool_result", "tool_use_id": "tu_1", "content": "R".repeat(920_000) }]
                }
            })
        ));
        assert!(content.len() > 1_500_000);
        private::write(&p, content.as_bytes()).unwrap();

        let lines = read_bounded_head_tail(&p).unwrap();
        let mut ctx = ScrubContext::default();
        let inspected = inspect_jsonl_lines(&lines, &fx.home, &mut ctx);
        assert_eq!(inspected.first_user, "OVERSIZED_HEAD_GOAL");
        assert_eq!(inspected.last_progress, "PROGRESS_BEFORE_GIANT_BLOB");
        assert!(inspected.touched_files.iter().any(|f| f == "src/solver.rs"));
    }

    #[test]
    fn session_progress_allows_structured_1200_chars_and_bounds_overflow() {
        let fx = TempHandoffFixture::new("progress-cap");
        let summary_900 = format!(
            "Completed step 1 and step 2 ({}). Next: verify sk-ant-api03-secret999.",
            "detail ".repeat(118).trim()
        );
        assert!(summary_900.chars().count() > 800 && summary_900.chars().count() <= 1000);
        fx.write(
            ".claude/projects/demo/11111111-2222-4333-8444-555555555555.jsonl",
            format!(
                "{}\n{}\n",
                json!({ "type": "user", "message": { "role": "user", "content": "Run handoff" } }),
                json!({
                    "type": "assistant",
                    "message": { "role": "assistant", "content": [{ "type": "text", "text": summary_900 }] }
                })
            )
            .as_bytes(),
        );

        let draft =
            capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default()).expect("draft");
        assert_eq!(draft.sessions.len(), 1);
        let captured = &draft.sessions[0].last_progress;
        assert!(
            captured.chars().count() > 300,
            "structured summary must not be clipped at 300 chars: len={}",
            captured.chars().count()
        );
        assert!(!captured.ends_with('…'));
        assert!(!captured.contains("sk-ant-api03-secret999"));

        let over_1800 = "P".repeat(2100);
        fx.write(
            ".claude/projects/demo/11111111-2222-4333-8444-555555555555.jsonl",
            format!(
                "{}\n{}\n",
                json!({ "type": "user", "message": { "role": "user", "content": "Run handoff" } }),
                json!({
                    "type": "assistant",
                    "message": { "role": "assistant", "content": [{ "type": "text", "text": over_1800 }] }
                })
            )
            .as_bytes(),
        );
        let capped_draft = capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default())
            .expect("capped draft");
        let capped = &capped_draft.sessions[0].last_progress;
        assert_eq!(capped.chars().count(), 1800);
        assert!(capped.ends_with('…'));
    }

    #[test]
    fn inspect_jsonl_ignores_rate_limit_prose_user_and_api_blobs_and_tracks_handoff_reason() {
        let fx = TempHandoffFixture::new("rl-filter");
        let ctx = &mut ScrubContext::default();
        let long_prose = format!(
            "During diagnostics we inspected HTTP 429 rate_limit_error handling and hit your 5-hour limit recovery notes in detail. {}",
            "context ".repeat(60)
        );
        assert!(long_prose.len() > 400);
        let benign_lines = vec![
            json!({ "type": "api-request-blob", "body": "API Error: 429 rate_limit_error You've hit your limit" }).to_string(),
            json!({ "type": "user", "message": { "role": "user", "content": "API Error: 429 rate_limit_error hit your limit" } }).to_string(),
            json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": long_prose }] } }).to_string(),
        ];
        let benign_inspected = inspect_jsonl_lines(&benign_lines, &fx.home, ctx);
        assert!(
            !benign_inspected.effective_rl,
            "api-request-blob, user prompt, and >400-char prose must not trigger saw_rate_limit"
        );

        let short_banner_lines = vec![
            json!({ "type": "user", "message": { "role": "user", "content": "Run task" } }).to_string(),
            json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": "API Error: 429 rate_limit_error" }] } }).to_string(),
        ];
        let banner_inspected = inspect_jsonl_lines(&short_banner_lines, &fx.home, ctx);
        assert!(banner_inspected.effective_rl);

        // Optional handoffReason is omitted when None and serialized when set via set_handoff_reason_in.
        fx.write(
            ".claude/projects/demo/22222222-3333-4444-8555-666666666666.jsonl",
            format!(
                "{}\n{}\n",
                json!({ "type": "user", "message": { "role": "user", "content": "Implement feature" } }),
                json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": "Implemented step 1." }] } })
            )
            .as_bytes(),
        );
        let draft =
            capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default()).expect("draft");
        commit_handoff_draft(&fx.root, &draft).expect("commit");
        let raw_before: serde_json::Value = serde_json::from_slice(
            &fs::read(fx.root.join("handoff/latest-handoff.json")).unwrap(),
        )
        .unwrap();
        assert!(!raw_before.as_object().unwrap().contains_key("handoffReason"));

        set_handoff_reason_in(&fx.root, "forced_stop").expect("set reason");
        let raw_after: serde_json::Value = serde_json::from_slice(
            &fs::read(fx.root.join("handoff/latest-handoff.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(raw_after["handoffReason"], "forced_stop");
        let loaded = latest_handoff_in(&fx.root, draft.created_at_sec)
            .unwrap()
            .expect("loaded");
        assert_eq!(loaded.handoff_reason.as_deref(), Some("forced_stop"));
    }

    #[test]
    fn non_429_connection_lost_api_error_is_not_misclassified_as_rate_limit() {
        let fx = TempHandoffFixture::new("conn-lost");
        let sess_id = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

        // Main session completed real work, then hit synthetic "Connection lost mid-response"
        // (including numeric 14290 in text to verify word-bounded 429 detection).
        let main_lines = [
            json!({
                "type": "user",
                "sessionId": sess_id,
                "message": { "role": "user", "content": "Audit proxy stream handling" }
            })
            .to_string(),
            json!({
                "type": "assistant",
                "sessionId": sess_id,
                "message": {
                    "role": "assistant",
                    "model": "claude-opus-5-5",
                    "content": [{ "type": "text", "text": "Finished auditing parser and proxy routes." }]
                }
            })
            .to_string(),
            json!({
                "type": "assistant",
                "sessionId": sess_id,
                "isApiErrorMessage": true,
                "error": "unknown",
                "message": {
                    "role": "assistant",
                    "model": "<synthetic>",
                    "content": [{ "type": "text", "text": "API Error: Connection lost mid-response (trace 14290). The response above may be incomplete." }]
                }
            })
            .to_string(),
        ]
        .join("\n")
            + "\n";
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}.jsonl"),
            main_lines.as_bytes(),
        );

        // Subagent 1: completed cleanly -> must stay output_ready even though main session had stream drop
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-done1.meta.json"),
            serde_json::to_vec(&json!({
                "agentType": "gemini",
                "finished": true,
                "description": "Completed external review"
            }))
            .unwrap()
            .as_slice(),
        );
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-done1.jsonl"),
            format!(
                "{}\n",
                json!({
                    "type": "assistant",
                    "message": { "role": "assistant", "model": "claude-sonnet-4-6", "content": [{ "type": "text", "text": "External audit passed cleanly." }] }
                })
            )
            .as_bytes(),
        );

        // Subagent 2: unfinished & hit Connection lost mid-response -> incomplete (NOT interrupted_429 and NOT output_ready)
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-drop2.meta.json"),
            serde_json::to_vec(&json!({
                "agentType": "Explore",
                "finished": true,
                "description": "Mid-stream dropped worker"
            }))
            .unwrap()
            .as_slice(),
        );
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-drop2.jsonl"),
            format!(
                "{}\n{}\n",
                json!({
                    "type": "assistant",
                    "message": { "role": "assistant", "model": "claude-sonnet-4-6", "content": [{ "type": "text", "text": "Halfway through analysis..." }] }
                }),
                json!({
                    "type": "assistant",
                    "isApiErrorMessage": true,
                    "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }] }
                })
            )
            .as_bytes(),
        );

        // Subagent 3: hit Connection lost mid-response mid-run, then recovered with real assistant output -> output_ready
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-rec3.meta.json"),
            serde_json::to_vec(&json!({
                "agentType": "Explore",
                "finished": true,
                "description": "Recovered worker"
            }))
            .unwrap()
            .as_slice(),
        );
        fx.write(
            &format!(".claude/projects/demo-slug/{sess_id}/subagents/agent-rec3.jsonl"),
            format!(
                "{}\n{}\n",
                json!({
                    "type": "assistant",
                    "isApiErrorMessage": true,
                    "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }] }
                }),
                json!({
                    "type": "assistant",
                    "message": { "role": "assistant", "model": "claude-sonnet-4-6", "content": [{ "type": "text", "text": "Retry succeeded with complete result." }] }
                })
            )
            .as_bytes(),
        );

        let draft =
            capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default()).expect("draft");
        assert_eq!(draft.sessions.len(), 1);
        assert!(
            !draft.sessions[0].rate_limited,
            "Connection lost mid-response must not mark session as rate_limited"
        );
        assert_eq!(
            draft.sessions[0].last_progress,
            "Finished auditing parser and proxy routes.",
            "synthetic API error must not overwrite prior real assistant progress"
        );

        let (md_path, _) = commit_handoff_draft(&fx.app_data, &draft).unwrap();
        let md_text = fs::read_to_string(&md_path).unwrap();
        assert!(!md_text.contains("RateLimited: `true`"));

        let by_title = |needle: &str| {
            draft
                .items
                .iter()
                .find(|it| it.title.contains(needle))
                .expect(needle)
        };
        assert_eq!(by_title("Completed external review").status, "output_ready");
        assert_eq!(by_title("Mid-stream dropped worker").status, "incomplete");
        assert!(by_title("Mid-stream dropped worker").output_body.is_none());
        assert_eq!(by_title("Recovered worker").status, "output_ready");
        assert_eq!(
            by_title("Recovered worker").output_body.as_deref(),
            Some("Retry succeeded with complete result.")
        );

        // Edge case: a trailing non-429 synthetic API error must NOT clear a prior real 429 rate limit,
        // and an explicit isApiErrorMessage with 429/rate limit text or string apiErrorStatus="429" stays rate-limited.
        let ctx = &mut ScrubContext::default();
        let rl_then_drop = vec![
            json!({
                "type": "assistant",
                "isApiErrorMessage": true,
                "apiErrorStatus": "429",
                "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "Request failed with status 429" }] }
            })
            .to_string(),
            json!({
                "type": "assistant",
                "isApiErrorMessage": true,
                "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }] }
            })
            .to_string(),
        ];
        let inspected_rl = inspect_jsonl_lines(&rl_then_drop, &fx.home, ctx);
        assert!(
            inspected_rl.effective_rl,
            "synthetic non-429 API error must not clear an earlier genuine 429 rate limit"
        );

        let text_only_api_err_rl = vec![json!({
            "type": "assistant",
            "isApiErrorMessage": true,
            "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "This request would exceed your account's rate limit. Please try again later." }] }
        })
        .to_string()];
        assert!(inspect_jsonl_lines(&text_only_api_err_rl, &fx.home, ctx).effective_rl);

        // Benign falsy/empty error metadata must NOT be misclassified as an API error or wipe assistant progress.
        let benign_falsy_err = vec![json!({
            "type": "assistant",
            "error": false,
            "apiErrorStatus": 0,
            "message": { "role": "assistant", "model": "claude-opus-5-5", "content": [{ "type": "text", "text": "Clean summary with falsy error metadata." }] }
        })
        .to_string()];
        let inspected_benign = inspect_jsonl_lines(&benign_falsy_err, &fx.home, ctx);
        assert!(!inspected_benign.effective_rl);
        assert!(!inspected_benign.effective_api_error);
        assert_eq!(
            inspected_benign.last_progress,
            "Clean summary with falsy error metadata."
        );

        let benign_empty_obj_err = vec![json!({
            "type": "assistant",
            "error": {},
            "apiErrorStatus": "",
            "message": { "role": "assistant", "model": "claude-opus-5-5", "content": [{ "type": "text", "text": "Clean summary with empty error object." }] }
        })
        .to_string()];
        let inspected_empty = inspect_jsonl_lines(&benign_empty_obj_err, &fx.home, ctx);
        assert!(!inspected_empty.effective_api_error);
        assert_eq!(
            inspected_empty.last_progress,
            "Clean summary with empty error object."
        );

        // Anthropic HTTP 529 Overloaded and nested error.code rate-limit payloads are treated as rate-limited;
        // HTTP 502/503 non-429 errors remain effective_api_error without rate_limited.
        let status_529 = vec![json!({
            "type": "assistant",
            "isApiErrorMessage": true,
            "apiErrorStatus": 529,
            "message": { "role": "assistant", "model": "<synthetic>", "content": [] }
        })
        .to_string()];
        assert!(inspect_jsonl_lines(&status_529, &fx.home, ctx).effective_rl);

        let nested_err_code = vec![json!({
            "type": "assistant",
            "isApiErrorMessage": true,
            "error": { "code": "rate_limit_exceeded", "nested": { "status": 429 } },
            "message": { "role": "assistant", "model": "<synthetic>", "content": [] }
        })
        .to_string()];
        assert!(inspect_jsonl_lines(&nested_err_code, &fx.home, ctx).effective_rl);

        let status_502 = vec![json!({
            "type": "assistant",
            "isApiErrorMessage": true,
            "apiErrorStatus": 502,
            "message": { "role": "assistant", "model": "<synthetic>", "content": [{ "type": "text", "text": "API Error: 502 Bad Gateway" }] }
        })
        .to_string()];
        let inspected_502 = inspect_jsonl_lines(&status_502, &fx.home, ctx);
        assert!(!inspected_502.effective_rl);
        assert!(inspected_502.effective_api_error);
    }

    #[test]
    fn firewall_neutralizes_screenshot_chinese_reply_legacy_banners_touched_files_and_legacy_copy_prompt() {
        let fx = TempHandoffFixture::new("screenshot-hardening");
        let ctx = ScrubContext::from_home_and_metadata(
            &fx.home,
            &[],
            &["zzh".into(), "Empty".into(), "Claude Account".into()],
        );
        let raw = concat!(
            "[Claude-Local Relay] Quota reached 95% (threshold 95%); wrapping up current step for automatic handoff to [zzh (59%)].\n",
            "我先停在这里：Claude-Local 提示要切换账号，换号后接着做。这一段只读了文件、查了文献，项目里的文件没有改，工作区是干净的。\n",
            "[Claude-Local Relay Handoff] Account quota has reached 95% (threshold 95%, standby: Main Pro (59%)). Finish step so Claude-Local can automatically switch accounts before hitting the 5h limit.\n",
            "Claude-Local Relay: quota safety threshold reached (95% / 95%); stopping cleanly after tool call to switch to [zzh (59%)] before hitting the 5h limit.\n",
            "Read latest-handoff.md; vec.is_empty() checked."
        );
        let cleaned = scrub_text(raw, &ctx);
        assert!(
            cleaned.contains("这一段只读了文件、查了文献，项目里的文件没有改，工作区是干净的。"),
            "technical Chinese progress must be preserved: {cleaned}"
        );
        assert!(
            cleaned.contains("vec.is_empty()"),
            "generic placeholder 'Empty' must not corrupt technical identifiers: {cleaned}"
        );
        assert!(cleaned.contains("checkpoint.md"), "bare latest-handoff.md should normalize to checkpoint.md: {cleaned}");
        for forbidden in [
            "Claude-Local",
            "Quota reached 95%",
            "threshold 95%",
            "Account quota has reached",
            "quota safety threshold reached",
            "automatic handoff",
            "automatically switch accounts",
            "before hitting the 5h limit",
            "Main Pro (59%)",
            "zzh",
            "59%",
            "切换账号",
            "换号",
            "切号",
            "latest-handoff.md",
        ] {
            assert!(
                !cleaned.contains(forbidden),
                "screenshot/legacy firewall leaked `{forbidden}`:\n{cleaned}"
            );
        }

        // Touched file paths containing aliases or product names must be scrubbed in both md and copy_prompt.
        let sess_id = "dddd1111-2222-4333-8444-555555555555";
        let lines = [
            json!({
                "type": "user",
                "sessionId": sess_id,
                "message": { "role": "user", "content": "<command-name>/status</command-name>" }
            })
            .to_string(),
            json!({
                "type": "user",
                "sessionId": sess_id,
                "message": { "role": "user", "content": "Verify solver convergence" }
            })
            .to_string(),
            json!({
                "type": "assistant",
                "sessionId": sess_id,
                "message": {
                    "role": "assistant",
                    "content": [
                        { "type": "tool_use", "id": "toolu_999", "name": "Edit", "input": { "file_path": fx.home.join("repo/src/zzh_Claude-Local_notes.rs").to_string_lossy() } },
                        { "type": "text", "text": "我先停在这里：Claude-Local 提示要切换账号，换号后接着做。这一段只读了文件。" }
                    ]
                }
            })
            .to_string(),
        ]
        .join("\n")
            + "\n";
        fx.write(
            &format!(".claude/projects/demo/{sess_id}.jsonl"),
            lines.as_bytes(),
        );
        let draft = capture_handoff_draft(&fx.home, &[], &["zzh".into()], HandoffScope::default())
            .expect("draft");
        assert_eq!(draft.sessions[0].goal, "Verify solver convergence");
        let (md_path, json_path) = commit_handoff_draft(&fx.app_data, &draft).unwrap();
        let md_text = fs::read_to_string(&md_path).unwrap();
        let loaded = latest_handoff_in(&fx.app_data, draft.created_at_sec).unwrap().unwrap();
        for surf in [&md_text, &loaded.copy_prompt] {
            for forbidden in ["zzh", "Claude-Local", "切换账号", "换号"] {
                assert!(
                    !surf.contains(forbidden),
                    "captured touched_files/progress leaked `{forbidden}`:\n{surf}"
                );
            }
        }

        // Pre-upgrade legacy latest-handoff.json copy_prompt is neutralized on read by latest_handoff_in.
        let mut legacy_json: Value = serde_json::from_slice(&fs::read(&json_path).unwrap()).unwrap();
        legacy_json["copyPrompt"] = json!(
            "Continue after Account Switch from another account: read C:\\Users\\Me\\AppData\\Roaming\\ai.local.claude-local\\handoff\\latest-handoff.md and spawn pro-pool-worker for interrupted_429 items."
        );
        fs::write(&json_path, serde_json::to_vec_pretty(&legacy_json).unwrap()).unwrap();
        let neutralized = latest_handoff_in(&fx.app_data, draft.created_at_sec).unwrap().unwrap();
        for forbidden in [
            "Account Switch",
            "another account",
            "ai.local.claude-local",
            "latest-handoff.md",
            "pro-pool-worker",
            "interrupted_429",
        ] {
            assert!(
                !neutralized.copy_prompt.contains(forbidden),
                "latest_handoff_in failed to neutralize legacy copy_prompt `{forbidden}`: {}",
                neutralized.copy_prompt
            );
        }
    }

    #[test]
    fn session_brief_captures_latest_request_prior_progress_and_skips_isolation_records() {
        let fx = TempHandoffFixture::new("rich-brief");
        let lines = [
            json!({"type": "isolation-latch", "organizationUuid": "org-iso-secret", "message": {"role": "user", "content": "MUST_SKIP_ISO"}}),
            json!({"type": "history-suppression", "accountUuid": "acc-iso-secret", "message": {"role": "assistant", "content": "MUST_SKIP_HIST"}}),
            json!({"type": "user", "message": {"role": "user", "content": "Initial objective: refactor solver core"}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Step 1 complete: audited solver matrix"}]}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Step 2 complete: updated boundary assembly"}]}}),
            json!({"type": "user", "message": {"role": "user", "content": "<task-notification><status>completed</status></task-notification>"}}),
            json!({"type": "user", "message": {"role": "user", "content": "Follow-up request: also verify Neumann tolerance"}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Step 3 complete: Neumann tolerance verified"}]}}),
        ];
        let body = lines.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n") + "\n";
        fx.write(
            ".claude/projects/demo/22222222-3333-4444-8555-666666666666.jsonl",
            body.as_bytes(),
        );
        let draft =
            capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default()).expect("draft");
        assert_eq!(draft.sessions.len(), 1);
        let s = &draft.sessions[0];
        assert_eq!(s.goal, "Initial objective: refactor solver core");
        assert_eq!(
            s.latest_request.as_deref(),
            Some("Follow-up request: also verify Neumann tolerance")
        );
        assert_eq!(
            s.prior_progress,
            vec![
                "Step 1 complete: audited solver matrix".to_string(),
                "Step 2 complete: updated boundary assembly".to_string(),
            ]
        );
        assert_eq!(s.last_progress, "Step 3 complete: Neumann tolerance verified");
        let (md_path, _) = commit_handoff_draft(&fx.app_data, &draft).unwrap();
        let md = fs::read_to_string(&md_path).unwrap();
        assert!(md.contains("- LatestRequest: Follow-up request: also verify Neumann tolerance"));
        assert!(md.contains("- PriorStep1: Step 1 complete: audited solver matrix"));
        assert!(md.contains("- PriorStep2: Step 2 complete: updated boundary assembly"));
        assert!(!md.contains("MUST_SKIP_ISO"));
        assert!(!md.contains("MUST_SKIP_HIST"));
        assert!(!md.contains("org-iso-secret"));
    }

    fn age_file(path: &Path, age_sec: u64) {
        let when = SystemTime::now() - std::time::Duration::from_secs(age_sec);
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn subagent_stem_uses_newest_of_meta_and_jsonl_and_task_items_precede_sessions() {
        let fx = TempHandoffFixture::new("stem-mtime");
        let sess_id = "33333333-4444-4555-8666-777777777777";
        let main = [
            json!({"type": "user", "sessionId": sess_id, "message": {"role": "user", "content": "Coordinate subagent work"}}),
            json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Dispatched helpers"}]}}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n")
            + "\n";
        fx.write(&format!(".claude/projects/demo/{sess_id}.jsonl"), main.as_bytes());
        let sub_rel = format!(".claude/projects/demo/{sess_id}/subagents");
        let old = HANDOFF_TTL_SEC * 2;
        for (stem, title, meta_age, jsonl_age) in [
            ("agent-alpha", "Audit parser", old, 0),
            ("agent-beta", "Verify cache", 0, old),
            ("agent-gamma", "Archive probe", old, old),
        ] {
            fx.write(
                &format!("{sub_rel}/{stem}.meta.json"),
                serde_json::to_vec(&json!({"agentType": "Explore", "finished": false, "description": title}))
                    .unwrap()
                    .as_slice(),
            );
            fx.write(
                &format!("{sub_rel}/{stem}.jsonl"),
                format!(
                    "{}\n",
                    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "partial"}]}})
                )
                .as_bytes(),
            );
            if meta_age > 0 {
                age_file(&fx.home.join(format!("{sub_rel}/{stem}.meta.json")), meta_age);
            }
            if jsonl_age > 0 {
                age_file(&fx.home.join(format!("{sub_rel}/{stem}.jsonl")), jsonl_age);
            }
        }
        let draft =
            capture_handoff_draft(&fx.home, &[], &[], HandoffScope::default()).expect("draft");
        let mut titles: Vec<&str> = draft.items.iter().map(|i| i.title.as_str()).collect();
        titles.sort_unstable();
        assert_eq!(titles, vec!["Audit parser", "Verify cache"]);

        let (md_path, _) = commit_handoff_draft(&fx.app_data, &draft).unwrap();
        let md = fs::read_to_string(&md_path).unwrap();
        let items_at = md.find("## Task Items").expect("task items section");
        let sessions_at = md.find("## Recent Sessions").expect("recent sessions section");
        let guidelines_at = md.find("## Continuation Guidelines").unwrap();
        assert!(guidelines_at < items_at, "guidelines must stay first:\n{md}");
        assert!(items_at < sessions_at, "task items must precede sessions:\n{md}");
    }

    #[test]
    fn notebook_edit_paths_are_collected_as_touched_files() {
        let fx = TempHandoffFixture::new("notebook");
        let lines = vec![json!({
            "type": "assistant",
            "message": {
                "role": "assistant",
                "content": [
                    { "type": "tool_use", "id": "tu_nb", "name": "NotebookEdit", "input": { "notebook_path": "notebooks/analysis.ipynb", "new_source": "x = 1" } },
                    { "type": "tool_use", "id": "tu_ed", "name": "Edit", "input": { "file_path": "src/solver.rs" } },
                    { "type": "text", "text": "Edited notebook" }
                ]
            }
        })
        .to_string()];
        let mut ctx = ScrubContext::default();
        let inspected = inspect_jsonl_lines(&lines, &fx.home, &mut ctx);
        assert_eq!(
            inspected.touched_files,
            vec!["notebooks/analysis.ipynb".to_string(), "src/solver.rs".to_string()]
        );
    }
}

