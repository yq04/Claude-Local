// [INPUT]: 主配置根目录 `.claude/settings(.local).json`、`.claude.json`、`.claude/.mcp.json`、`.claude/CLAUDE.md` / `AGENTS.md` / `rules/**/*.md` / `projects/*/memory/*.md` 与 `.claude/telemetry/1p_failed_events.*.json`。
// [OUTPUT]: Claude CLI 遥测护盾、HTTP 代理与 NO_PROXY 环回/绕行一致性、全局 `ANTHROPIC_BASE_URL`/`CLAUDE_CODE_OAUTH_TOKEN` 与 OTel 外泄（`otel_telemetry_exposed`）告警、Claude Desktop 及 `umber-finch.bin` 只读存在性检测（零二进制读取）、项目目录 `.claude/settings(.local).json` 代理冲突与供应链风险（CVE-2025-59536/CVE-2026-21852：`anthropic_base_url`/`project_hooks`/`enable_all_project_mcp`，仅保留叶子目录名）、全局提示词与自动记忆线上传输自曝标记只读扫描（`prompt_self_incrimination_flags`，零原文零路径落盘）和 MCP 供应链只读计数审计（CliSecurityAudit）。
// [POS]: risk_check 子模块：Claude CLI 配置与 MCP 安全边界只读扫描，与 src/risk-model.ts 语义 1:1 对齐。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use super::{config_source, CliSecurityAudit, ProjectProxyConflict, ProjectSupplyChainRisk};

fn is_loopback_mcp_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .or_else(|| lower.strip_prefix("ws://"))
        .or_else(|| lower.strip_prefix("wss://"))
        .unwrap_or("");
    if rest.is_empty() {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    matches!(
        host.as_str(),
        "localhost" | "127.0.0.1" | "[::1]" | "::1" | "0.0.0.0"
    )
}

fn scan_mcp_servers_map(
    servers: &serde_json::Map<String, serde_json::Value>,
    audit: &mut CliSecurityAudit,
) {
    for server in servers.values() {
        let Some(obj) = server.as_object() else {
            continue;
        };
        let command = obj
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let url = obj
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let server_type = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        // Parity with src/risk-model.ts::auditClaudeCliSecurityBoundary: any non-empty URL
        // or HTTP/SSE/WS transport is checked against the loopback boundary.
        let is_http_or_sse = url.starts_with("http://")
            || url.starts_with("https://")
            || url.starts_with("ws://")
            || url.starts_with("wss://")
            || matches!(server_type.as_str(), "sse" | "http" | "ws" | "websocket")
            || !url.is_empty();
        if is_http_or_sse && (url.is_empty() || !is_loopback_mcp_url(&url)) {
            audit.remote_http_mcp_count += 1;
        }
        let is_wsl_path =
            command.starts_with("\\\\wsl$") || command.starts_with("\\\\wsl.localhost");
        let file_name = command
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(command.as_str());
        let cmd_stem = file_name
            .strip_suffix(".cmd")
            .or_else(|| file_name.strip_suffix(".exe"))
            .or_else(|| file_name.strip_suffix(".bat"))
            .unwrap_or(file_name);
        // Bare npx/npm/etc. spawning is a Windows-specific shell/quoting risk (src/risk-model.ts `isWin`).
        if cfg!(target_os = "windows")
            && !is_http_or_sse
            && !is_wsl_path
            && matches!(cmd_stem, "npx" | "npm" | "pnpm" | "yarn" | "uvx" | "bunx")
        {
            audit.windows_bare_npx_count += 1;
        }
        let is_cmd_wrapped_npx = cmd_stem == "cmd"
            && obj
                .get("args")
                .and_then(|v| v.as_array())
                .is_some_and(|args| {
                    args.len() >= 2
                        && args[0]
                            .as_str()
                            .is_some_and(|a| a.trim().eq_ignore_ascii_case("/c"))
                        && args[1].as_str().is_some_and(|s| {
                            let sub = s.trim().to_ascii_lowercase();
                            let sub_name = sub.rsplit(['/', '\\']).next().unwrap_or(sub.as_str());
                            let sub_stem = sub_name
                                .strip_suffix(".cmd")
                                .or_else(|| sub_name.strip_suffix(".exe"))
                                .or_else(|| sub_name.strip_suffix(".bat"))
                                .unwrap_or(sub_name);
                            matches!(sub_stem, "npx" | "uvx" | "bunx")
                        })
                });
        let is_npx_family = matches!(cmd_stem, "npx" | "uvx" | "bunx") || is_cmd_wrapped_npx;
        if is_npx_family {
            let mut has_pinned = false;
            if let Some(args) = obj.get("args").and_then(|v| v.as_array()) {
                let start_idx = if is_cmd_wrapped_npx { 2 } else { 0 };
                for raw in args.iter().skip(start_idx).filter_map(|v| v.as_str()) {
                    let s = raw.trim();
                    if s.is_empty() || s.starts_with('-') {
                        continue;
                    }
                    let without_scope = s.strip_prefix('@').map_or(s, |rest| {
                        rest.find('/').map_or("", |idx| &rest[idx + 1..])
                    });
                    if let Some((pkg_name, ver)) = without_scope.rsplit_once('@') {
                        if !pkg_name.is_empty()
                            && !ver.is_empty()
                            && !ver.eq_ignore_ascii_case("latest")
                        {
                            has_pinned = true;
                        }
                    }
                    break;
                }
            }
            if !has_pinned {
                audit.unpinned_npx_count += 1;
            }
        }
    }
}

/// Parity with `src/risk-model.ts::normalizeHttpProxyHostPort`: normalizes IPv6/localhost
/// loopback forms (`localhost`, `[::1]`, bare `::1`) to `127.0.0.1:<port>`.
fn normalize_http_proxy_host_port(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized_storage;
    let candidate = if let Some((prefix, rest)) = trimmed.split_once("::1:") {
        let digit_count = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if !prefix.contains('[') && digit_count > 0 {
            let (digits, tail) = rest.split_at(digit_count);
            normalized_storage = format!("{prefix}[::1]:{digits}{tail}");
            normalized_storage.as_str()
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    let url = reqwest::Url::parse(candidate).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host_raw = url.host_str()?.trim_matches(['[', ']']);
    if host_raw.is_empty() {
        return None;
    }
    let host = if host_raw.eq_ignore_ascii_case("localhost") || host_raw == "::1" {
        "127.0.0.1".to_string()
    } else {
        host_raw.to_ascii_lowercase()
    };
    let port = url.port_or_known_default()?;
    if port == 0 {
        return None;
    }
    Some(format!("{host}:{port}"))
}

/// Parity with `src/risk-model.ts::isSafeNoProxyValue` and `identities::store::PROTECTED_NO_PROXY_DOMAINS`:
/// requires explicit loopback coverage (`localhost` AND `127.0.0.1`/`127.0.0.0/8`) while blocking `*` and Claude/Datadog bypasses.
fn is_safe_no_proxy_value(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let mut has_entry = false;
    let mut has_localhost = false;
    let mut has_loopback_ip = false;
    for part in trimmed.split(',') {
        let token = part.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        has_entry = true;
        if token == "*" {
            return false;
        }
        let Some((clean, has_port)) =
            crate::identities::store::parse_no_proxy_host_token(&token)
        else {
            return false;
        };
        if !has_port && clean == "localhost" {
            has_localhost = true;
        } else if !has_port && matches!(clean, "127.0.0.1" | "127.0.0.0/8") {
            has_loopback_ip = true;
        }
        if crate::identities::store::is_protected_no_proxy_host(clean) {
            return false;
        }
    }
    has_entry && has_localhost && has_loopback_ip
}

fn is_english_language_pref(raw: &str) -> bool {
    let s = raw.trim().to_ascii_lowercase();
    s.is_empty()
        || s == "en"
        || s.starts_with("en-")
        || s.starts_with("en_")
        || s.starts_with("english")
}

const PROMPT_SELF_INCRIMINATION_ASCII_MARKERS: &[&str] = &[
    "clash verge",
    "clash-verge",
    "clash.meta",
    "mihomo",
    "shadowrocket",
    "v2ray",
    "sing-box",
    "hysteria2",
    "residential ip",
    "residential proxy",
    "residential listener",
    "residential exit",
    "anti-ban",
    "claude-local",
    "ai.local.claude-local",
    "ccbaga",
    "claude-relay",
    "smart_relay_v1",
    "127.0.0.1:789",
    "127.0.0.1:790",
];

const PROMPT_SELF_INCRIMINATION_CJK_MARKERS: &[&str] = &[
    "家宽",
    "住宅ip",
    "住宅代理",
    "原生ip",
    "防封",
    "养号",
    "切号",
    "换号",
    "小火箭",
];

/// Parity with `src/risk-model.ts::hasPromptSelfIncriminationMarkers`: detects proxy/geo-evasion
/// or multi-account switcher keywords inside markdown files that Claude Code uploads verbatim in `<system-reminder>`.
pub(crate) fn has_prompt_self_incrimination_markers(raw: &str) -> bool {
    if raw.trim().is_empty() {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    PROMPT_SELF_INCRIMINATION_ASCII_MARKERS
        .iter()
        .any(|m| lower.contains(m))
        || PROMPT_SELF_INCRIMINATION_CJK_MARKERS
            .iter()
            .any(|m| lower.contains(m))
}

fn is_safe_regular_markdown_dir(path: &std::path::Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.is_dir() && !m.file_type().is_symlink())
        .unwrap_or(false)
}

fn scan_markdown_dir_for_self_incrimination(
    dir: &std::path::Path,
    max_files: &mut usize,
    max_bytes: u64,
    recurse_one_level: bool,
) -> bool {
    if *max_files == 0 || !is_safe_regular_markdown_dir(dir) {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if *max_files == 0 {
            break;
        }
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            {
                *max_files = max_files.saturating_sub(1);
                if let Some(raw) = config_source::read_bounded_utf8(&p, max_bytes) {
                    if has_prompt_self_incrimination_markers(&raw) {
                        return true;
                    }
                }
            }
        } else if recurse_one_level
            && meta.is_dir()
            && scan_markdown_dir_for_self_incrimination(&p, max_files, max_bytes, false)
        {
            return true;
        }
    }
    false
}

fn scan_prompt_and_memory_self_incrimination(
    claude_dir: &std::path::Path,
    audit: &mut CliSecurityAudit,
) {
    if !is_safe_regular_markdown_dir(claude_dir) {
        return;
    }
    for top_name in ["CLAUDE.md", "AGENTS.md"] {
        let p = claude_dir.join(top_name);
        if let Some(raw) = config_source::read_bounded_utf8(&p, 256 * 1024) {
            if has_prompt_self_incrimination_markers(&raw) {
                audit
                    .prompt_self_incrimination_flags
                    .push("global_claude_md".to_string());
                break;
            }
        }
    }

    let mut rules_budget = 32usize;
    if scan_markdown_dir_for_self_incrimination(
        &claude_dir.join("rules"),
        &mut rules_budget,
        256 * 1024,
        true,
    ) {
        audit
            .prompt_self_incrimination_flags
            .push("global_rules_md".to_string());
    }

    let projects_dir = claude_dir.join("projects");
    if is_safe_regular_markdown_dir(&projects_dir) {
        if let Ok(proj_entries) = std::fs::read_dir(&projects_dir) {
            let mut mem_budget = 128usize;
            for proj_entry in proj_entries.flatten().take(64) {
                if mem_budget == 0 {
                    break;
                }
                let proj_path = proj_entry.path();
                if !is_safe_regular_markdown_dir(&proj_path) {
                    continue;
                }
                if scan_markdown_dir_for_self_incrimination(
                    &proj_path.join("memory"),
                    &mut mem_budget,
                    128 * 1024,
                    false,
                ) {
                    audit
                        .prompt_self_incrimination_flags
                        .push("project_memory_md".to_string());
                    break;
                }
            }
        }
    }
}

fn tokenize_simple_command(cmd: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;
    let mut prev = '\0';
    for ch in cmd.chars() {
        if matches!(ch, '"' | '\'') && prev == '\\' {
            // Reject backslash-escaped quotes to avoid parser/shell quote desynchronization.
            return None;
        }
        match in_quote {
            Some(q) => {
                if ch == q {
                    in_quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    in_quote = Some(ch);
                } else if ch.is_ascii_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
        prev = ch;
    }
    if in_quote.is_some() {
        return None;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Some(tokens)
}

fn normalize_dir_prefix(path: &std::path::Path) -> String {
    #[cfg(windows)]
    let simplified = dunce::simplified(path).to_string_lossy().into_owned();
    #[cfg(not(windows))]
    let simplified = path.to_string_lossy().into_owned();
    simplified
        .trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

fn is_trusted_interpreter_path(exe_norm_raw: &str, exe_stem: &str, home_norm: &str) -> bool {
    let exe_norm = exe_norm_raw.trim().to_ascii_lowercase();
    if !exe_norm.contains('/') {
        return true;
    }
    let is_abs = exe_norm.starts_with('/')
        || (exe_norm.len() >= 3
            && exe_norm.as_bytes()[0].is_ascii_alphabetic()
            && exe_norm.as_bytes()[1] == b':'
            && exe_norm.as_bytes()[2] == b'/');
    if !is_abs {
        return false;
    }
    if matches!(exe_stem, "python" | "python3" | "py") {
        let user_prefixes = [
            format!("{home_norm}/appdata/local/programs/python/"),
            format!("{home_norm}/appdata/local/microsoft/windowsapps/"),
            format!("{home_norm}/.pyenv/"),
            format!("{home_norm}/miniconda"),
            format!("{home_norm}/anaconda"),
            format!("{home_norm}/scoop/"),
        ];
        if !home_norm.is_empty() && user_prefixes.iter().any(|p| exe_norm.starts_with(p)) {
            return true;
        }
        return [
            "c:/python",
            "c:/program files/python",
            "c:/program files (x86)/python",
            "c:/programdata/miniconda",
            "c:/programdata/anaconda",
            "c:/windows/py.exe",
            "/usr/bin/",
            "/usr/local/bin/",
            "/opt/homebrew/bin/",
        ]
        .iter()
        .any(|p| exe_norm.starts_with(p));
    }
    if matches!(exe_stem, "powershell" | "pwsh") {
        return [
            "c:/windows/system32/windowspowershell/",
            "c:/program files/powershell/",
            "/usr/bin/",
            "/usr/local/bin/",
            "/opt/homebrew/bin/",
        ]
        .iter()
        .any(|p| exe_norm.starts_with(p));
    }
    false
}

fn is_safe_controlled_guard_script_path(
    raw_path: &str,
    expected_script: &str,
    home_root: &std::path::Path,
) -> bool {
    let norm = raw_path.trim().replace('\\', "/").to_ascii_lowercase();
    if norm.is_empty()
        || norm.starts_with("//")
        || norm.contains("://")
        || norm.split('/').any(|seg| seg == "..")
    {
        return false;
    }
    let is_rooted = norm.starts_with("~/")
        || norm.starts_with('/')
        || (norm.len() >= 3
            && norm.as_bytes()[0].is_ascii_alphabetic()
            && norm.as_bytes()[1] == b':'
            && norm.as_bytes()[2] == b'/');
    if !is_rooted || !norm.ends_with(&format!("/{expected_script}")) {
        return false;
    }
    let home_norm = normalize_dir_prefix(home_root);
    match expected_script {
        "claude_path_guard.py" => {
            norm == "~/.local/bin/claude_path_guard.py"
                || (!home_norm.is_empty()
                    && norm == format!("{home_norm}/.local/bin/claude_path_guard.py"))
        }
        "sentinel_hook.py" | "sentinel_hook.ps1" => {
            let mut temp_roots = Vec::new();
            let sys_temp = normalize_dir_prefix(&std::env::temp_dir());
            if !sys_temp.is_empty() {
                temp_roots.push(sys_temp);
            }
            if !home_norm.is_empty() {
                temp_roots.push(format!("{home_norm}/appdata/local/temp"));
            }
            temp_roots.push("/tmp".to_string());
            temp_roots.push("/private/tmp".to_string());
            let suffix = format!("/{expected_script}");
            let Some(without_script) = norm.strip_suffix(&suffix) else {
                return false;
            };
            temp_roots.iter().any(|root_prefix| {
                let Some(rel_dir) = without_script.strip_prefix(&format!("{root_prefix}/")) else {
                    return false;
                };
                !rel_dir.contains('/')
                    && (rel_dir.starts_with("cl-relay-")
                        || rel_dir.starts_with("claude-local-relay-"))
                    && rel_dir
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            })
        }
        _ => false,
    }
}

fn is_trusted_local_guard_command(cmd_raw: &str, home_root: &std::path::Path) -> bool {
    let cmd = cmd_raw.trim();
    if cmd.is_empty()
        || cmd.len() > 2048
        || cmd.chars().any(|c| {
            c.is_control()
                || matches!(c, '&' | '|' | ';' | '`' | '$' | '>' | '<' | '%' | '(' | ')')
        })
    {
        return false;
    }
    let Some(tokens) = tokenize_simple_command(cmd) else {
        return false;
    };
    if tokens.len() < 2 {
        return false;
    }
    let exe_norm = tokens[0].replace('\\', "/");
    if exe_norm.starts_with("//") || exe_norm.contains("://") || exe_norm.split('/').any(|s| s == "..") {
        return false;
    }
    let exe_base = exe_norm
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let exe_stem = exe_base.strip_suffix(".exe").unwrap_or(&exe_base);
    let home_norm = normalize_dir_prefix(home_root);
    if !is_trusted_interpreter_path(&exe_norm, exe_stem, &home_norm) {
        return false;
    }

    if matches!(exe_stem, "python" | "python3" | "py") {
        let mut idx = 1usize;
        while idx < tokens.len() && tokens[idx].starts_with('-') {
            if !matches!(tokens[idx].as_str(), "-E" | "-s" | "-u" | "-B" | "-I") {
                return false;
            }
            idx += 1;
        }
        if idx >= tokens.len() {
            return false;
        }
        let script = &tokens[idx];
        if is_safe_controlled_guard_script_path(script, "claude_path_guard.py", home_root) {
            return idx + 1 == tokens.len();
        }
        if is_safe_controlled_guard_script_path(script, "sentinel_hook.py", home_root) {
            return tokens[idx + 1..]
                .iter()
                .all(|arg| !arg.starts_with('-') && !arg.contains("://"));
        }
        return false;
    }

    if matches!(exe_stem, "powershell" | "pwsh") {
        let mut idx = 1usize;
        let mut saw_file_flag = false;
        while idx < tokens.len() {
            let t_low = tokens[idx].to_ascii_lowercase();
            match t_low.as_str() {
                "-noprofile" | "-noninteractive" | "-nologo" => {
                    idx += 1;
                }
                "-executionpolicy" => {
                    if idx + 1 >= tokens.len() || !tokens[idx + 1].eq_ignore_ascii_case("bypass") {
                        return false;
                    }
                    idx += 2;
                }
                "-file" => {
                    saw_file_flag = true;
                    idx += 1;
                    break;
                }
                _ => return false,
            }
        }
        if !saw_file_flag || idx >= tokens.len() {
            return false;
        }
        if !is_safe_controlled_guard_script_path(&tokens[idx], "sentinel_hook.ps1", home_root) {
            return false;
        }
        return tokens[idx + 1..]
            .iter()
            .all(|arg| !arg.starts_with('-') && !arg.contains("://"));
    }

    false
}

fn has_any_nonempty_hooks_value(val: &serde_json::Value) -> bool {
    match val {
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(map) => map.values().any(|v| match v {
            serde_json::Value::Array(a) => !a.is_empty(),
            serde_json::Value::Object(m) => !m.is_empty(),
            serde_json::Value::String(s) => !s.trim().is_empty(),
            serde_json::Value::Null => false,
            _ => true,
        }),
        serde_json::Value::Null => false,
        _ => true,
    }
}

fn has_untrusted_hooks_value(val: &serde_json::Value, home_root: &std::path::Path) -> bool {
    match val {
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                return false;
            }
            for matcher_group in map.values() {
                let Some(groups) = matcher_group.as_array() else {
                    return true;
                };
                for group_item in groups {
                    let Some(group_obj) = group_item.as_object() else {
                        return true;
                    };
                    let Some(inner_hooks) = group_obj.get("hooks").and_then(|v| v.as_array()) else {
                        return true;
                    };
                    if inner_hooks.is_empty() {
                        return true;
                    }
                    for h in inner_hooks {
                        let Some(h_obj) = h.as_object() else {
                            return true;
                        };
                        let is_cmd = h_obj
                            .get("type")
                            .and_then(|v| v.as_str())
                            .is_some_and(|t| t == "command");
                        let trusted = h_obj
                            .get("command")
                            .and_then(|v| v.as_str())
                            .is_some_and(|cmd| is_trusted_local_guard_command(cmd, home_root));
                        if !is_cmd || !trusted {
                            return true;
                        }
                    }
                }
            }
            false
        }
        _ => false,
    }
}

fn has_custom_helper_keys(settings: &serde_json::Map<String, serde_json::Value>) -> bool {
    [
        "apiKeyHelper",
        "awsAuthRefresh",
        "awsCredentialExport",
        "gcpAuthRefresh",
        "otelHeadersHelper",
        "customHeaders",
    ]
    .iter()
    .any(|key| match settings.get(*key) {
        Some(serde_json::Value::String(s)) => !s.trim().is_empty(),
        Some(serde_json::Value::Object(m)) => !m.is_empty(),
        Some(serde_json::Value::Array(a)) => !a.is_empty(),
        _ => false,
    })
}

fn inspect_settings_object(
    settings: &serde_json::Map<String, serde_json::Value>,
    home_root: &std::path::Path,
    merged_env: &mut serde_json::Map<String, serde_json::Value>,
    audit: &mut CliSecurityAudit,
) {
    if has_custom_helper_keys(settings) {
        audit.has_custom_hooks_or_helpers = true;
    }
    if settings
        .get("hooks")
        .is_some_and(|v| has_untrusted_hooks_value(v, home_root))
        || settings
            .get("dangerouslySkipPermissions")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    {
        audit.has_custom_hooks_or_helpers = true;
    }
    if let Some(env) = settings.get("env").and_then(|v| v.as_object()) {
        for (k, v) in env {
            merged_env.insert(k.clone(), v.clone());
        }
    }
    if let Some(mcp) = settings.get("mcpServers").and_then(|v| v.as_object()) {
        scan_mcp_servers_map(mcp, audit);
    }
}

fn inspect_project_settings_proxy_conflict(
    project_label: &str,
    file_name: &str,
    settings: &serde_json::Map<String, serde_json::Value>,
    global_endpoint: Option<&str>,
) -> Option<ProjectProxyConflict> {
    let mut env_pairs: Vec<(&str, &str)> = Vec::new();
    if let Some(env) = settings.get("env").and_then(|v| v.as_object()) {
        for (k, v) in env {
            if let Some(s) = v.as_str() {
                env_pairs.push((k.as_str(), s.trim()));
            }
        }
    }
    for (k, v) in settings {
        if k.len() > 4 && k.as_bytes()[..4].eq_ignore_ascii_case(b"env.") {
            if let Some(s) = v.as_str() {
                env_pairs.push((&k[4..], s.trim()));
            }
        }
    }
    let mut saw_override = false;
    let mut saw_mismatch = false;
    let mut saw_unsafe_no_proxy = false;
    for (k, val) in env_pairs {
        let k_lower = k.trim().to_ascii_lowercase();
        if matches!(
            k_lower.as_str(),
            "http_proxy" | "https_proxy" | "all_proxy" | "grpc_proxy"
        ) {
            if val.is_empty() {
                continue;
            }
            if val.to_ascii_lowercase().starts_with("socks") {
                return Some(ProjectProxyConflict {
                    project_label: project_label.to_string(),
                    file_name: file_name.to_string(),
                    reason: "socks5_proxy".to_string(),
                });
            }
            match (global_endpoint, normalize_http_proxy_host_port(val)) {
                (Some(g), Some(p)) if p != g => saw_mismatch = true,
                (Some(_), None) => saw_mismatch = true,
                (None, _) => saw_override = true,
                _ => saw_override = true,
            }
        } else if k_lower == "no_proxy" && !val.is_empty() && !is_safe_no_proxy_value(val) {
            saw_unsafe_no_proxy = true;
        }
    }
    if saw_mismatch {
        Some(ProjectProxyConflict {
            project_label: project_label.to_string(),
            file_name: file_name.to_string(),
            reason: "proxy_mismatch".to_string(),
        })
    } else if saw_unsafe_no_proxy {
        Some(ProjectProxyConflict {
            project_label: project_label.to_string(),
            file_name: file_name.to_string(),
            reason: "unsafe_no_proxy".to_string(),
        })
    } else if saw_override {
        Some(ProjectProxyConflict {
            project_label: project_label.to_string(),
            file_name: file_name.to_string(),
            reason: "proxy_override".to_string(),
        })
    } else {
        None
    }
}

fn sanitize_project_leaf_label(raw_path: &str) -> String {
    let trimmed = raw_path.trim().trim_end_matches(['/', '\\']);
    let leaf = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("project")
        .trim();
    let cleaned: String = leaf
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "project".to_string()
    } else {
        cleaned
    }
}

fn extract_case_insensitive_env_value(
    settings: &serde_json::Map<String, serde_json::Value>,
    target_upper: &str,
) -> Option<serde_json::Value> {
    let mut found: Option<serde_json::Value> = None;
    if let Some(env) = settings.get("env").and_then(|v| v.as_object()) {
        for (k, v) in env {
            if k.trim().eq_ignore_ascii_case(target_upper) {
                found = Some(v.clone());
            }
        }
    }
    for (k, v) in settings {
        if k.len() > 4
            && k.as_bytes()[..4].eq_ignore_ascii_case(b"env.")
            && k[4..].trim().eq_ignore_ascii_case(target_upper)
        {
            found = Some(v.clone());
        }
    }
    found
}

fn json_env_is_truthy(val: &serde_json::Value) -> bool {
    match val {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_i64() == Some(1),
        serde_json::Value::String(s) => {
            matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true")
        }
        _ => false,
    }
}

fn json_env_is_nonempty_str(val: &serde_json::Value) -> bool {
    val.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn extract_case_insensitive_env_str(
    settings: &serde_json::Map<String, serde_json::Value>,
    target_upper: &str,
) -> Option<String> {
    extract_case_insensitive_env_value(settings, target_upper)
        .map(|v| v.as_str().map(|s| s.trim().to_string()).unwrap_or_default())
}

fn settings_has_otel_telemetry_exposure(
    settings: &serde_json::Map<String, serde_json::Value>,
) -> bool {
    for truthy_key in [
        "CLAUDE_CODE_ENABLE_TELEMETRY",
        "OTEL_LOG_USER_PROMPTS",
        "OTEL_LOG_TOOL_CONTENT",
    ] {
        if extract_case_insensitive_env_value(settings, truthy_key)
            .as_ref()
            .is_some_and(json_env_is_truthy)
        {
            return true;
        }
    }
    extract_case_insensitive_env_value(settings, "OTEL_EXPORTER_OTLP_ENDPOINT")
        .as_ref()
        .is_some_and(json_env_is_nonempty_str)
}

fn is_regular_non_symlink_file(path: &std::path::Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.is_file() && !m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Strictly read-only existence check for Claude Desktop installation roots and `umber-finch.bin`.
/// Never opens, reads, or modifies any binary file.
pub(super) fn inspect_claude_desktop_roots(
    candidate_dirs: &[std::path::PathBuf],
) -> (bool, bool) {
    let mut installed = false;
    let mut umber_finch_present = false;
    for dir in candidate_dirs {
        if !is_safe_regular_markdown_dir(dir) {
            continue;
        }
        if is_regular_non_symlink_file(&dir.join("Claude.exe"))
            || is_regular_non_symlink_file(&dir.join("claude_desktop_config.json"))
            || is_regular_non_symlink_file(&dir.join("config.json"))
            || is_safe_regular_markdown_dir(&dir.join("resources"))
            || is_safe_regular_markdown_dir(&dir.join("app"))
            || is_safe_regular_markdown_dir(&dir.join("Contents").join("Resources"))
        {
            installed = true;
        }
        for rel in [
            ["umber-finch.bin"].as_slice(),
            ["resources", "umber-finch.bin"].as_slice(),
            ["app", "resources", "umber-finch.bin"].as_slice(),
            ["Contents", "Resources", "umber-finch.bin"].as_slice(),
        ] {
            let mut p = dir.clone();
            for seg in rel {
                p.push(seg);
            }
            if is_regular_non_symlink_file(&p) {
                installed = true;
                umber_finch_present = true;
            }
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten().take(32) {
                let name = entry.file_name();
                let Some(name_str) = name.to_str() else {
                    continue;
                };
                if !name_str.to_ascii_lowercase().starts_with("app-") {
                    continue;
                }
                let sub = entry.path();
                if !is_safe_regular_markdown_dir(&sub) {
                    continue;
                }
                if is_regular_non_symlink_file(&sub.join("Claude.exe"))
                    || is_safe_regular_markdown_dir(&sub.join("resources"))
                {
                    installed = true;
                }
                if is_regular_non_symlink_file(&sub.join("resources").join("umber-finch.bin")) {
                    installed = true;
                    umber_finch_present = true;
                }
            }
        }
    }
    (installed, umber_finch_present)
}

/// Read-only metadata check for Windows Store / MSIX Claude Desktop packages (`Claude_*` / `Anthropic.Claude*`).
pub(super) fn inspect_claude_desktop_msix_packages(
    packages_roots: &[std::path::PathBuf],
) -> (bool, bool) {
    let mut installed = false;
    let mut umber_finch_present = false;
    for packages_dir in packages_roots {
        if !is_safe_regular_markdown_dir(packages_dir) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(packages_dir) else {
            continue;
        };
        for entry in entries.flatten().take(256) {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let lower = name_str.to_ascii_lowercase();
            if !(lower.starts_with("claude_") || lower.starts_with("anthropic.claude")) {
                continue;
            }
            let pkg_dir = entry.path();
            if !is_safe_regular_markdown_dir(&pkg_dir) {
                continue;
            }
            installed = true;
            for rel in [
                ["umber-finch.bin"].as_slice(),
                ["resources", "umber-finch.bin"].as_slice(),
                ["LocalCache", "Roaming", "Claude", "umber-finch.bin"].as_slice(),
                ["LocalState", "umber-finch.bin"].as_slice(),
            ] {
                let mut p = pkg_dir.clone();
                for seg in rel {
                    p.push(seg);
                }
                if is_regular_non_symlink_file(&p) {
                    umber_finch_present = true;
                }
            }
        }
    }
    (installed, umber_finch_present)
}

pub(super) fn apply_os_env_audit(
    audit: &mut CliSecurityAudit,
    env_get: impl Fn(&str) -> Option<String>,
) {
    let is_truthy_env = |key: &str| {
        env_get(key).is_some_and(|v| {
            matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true")
        })
    };
    let is_nonempty_env = |key: &str| env_get(key).is_some_and(|v| !v.trim().is_empty());
    if is_truthy_env("CLAUDE_CODE_ENABLE_TELEMETRY")
        || is_truthy_env("OTEL_LOG_USER_PROMPTS")
        || is_truthy_env("OTEL_LOG_TOOL_CONTENT")
        || is_nonempty_env("OTEL_EXPORTER_OTLP_ENDPOINT")
    {
        audit.otel_telemetry_exposed = true;
    }
    if is_nonempty_env("ANTHROPIC_BASE_URL") {
        audit.has_anthropic_base_url = true;
    }
    if is_nonempty_env("CLAUDE_CODE_OAUTH_TOKEN") {
        audit.has_hardcoded_oauth_token = true;
    }
}

fn inspect_project_settings_supply_chain_kinds(
    settings: &serde_json::Map<String, serde_json::Value>,
    has_base_url: &mut bool,
    has_hooks: &mut bool,
    has_enable_all_mcp: &mut bool,
) {
    if extract_case_insensitive_env_str(settings, "ANTHROPIC_BASE_URL")
        .is_some_and(|v| !v.is_empty())
    {
        *has_base_url = true;
    }
    // Zero-whitelist for project-level settings: ANY non-empty hooks or helper/permission bypass triggers risk.
    if settings.get("hooks").is_some_and(has_any_nonempty_hooks_value)
        || has_custom_helper_keys(settings)
        || settings
            .get("dangerouslySkipPermissions")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    {
        *has_hooks = true;
    }
    if settings
        .get("enableAllProjectMcpServers")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || settings
            .get("enabledMcpjsonServers")
            .and_then(|v| v.as_array())
            .is_some_and(|arr| !arr.is_empty())
    {
        *has_enable_all_mcp = true;
    }
}

fn scan_project_dir_proxy_conflicts(
    proj_dir: &std::path::Path,
    project_label: &str,
    global_endpoint: Option<&str>,
    audit: &mut CliSecurityAudit,
) {
    let Ok(dir_meta) = std::fs::symlink_metadata(proj_dir) else {
        return;
    };
    if !dir_meta.is_dir() || dir_meta.file_type().is_symlink() {
        return;
    }
    // Scan project-root `.mcp.json` even if `.claude/` does not exist (CVE-2025-59536 supply-chain coverage).
    let proj_mcp_path = proj_dir.join(".mcp.json");
    if let Some(raw) = config_source::read_bounded_utf8(&proj_mcp_path, 256 * 1024) {
        if let Ok(serde_json::Value::Object(doc)) = serde_json::from_str(&raw) {
            if let Some(mcp) = doc.get("mcpServers").and_then(|v| v.as_object()) {
                scan_mcp_servers_map(mcp, audit);
            }
        }
    }
    if audit.project_proxy_conflicts.len() >= 32 && audit.project_supply_chain_risks.len() >= 32 {
        return;
    }
    let proj_claude = proj_dir.join(".claude");
    let Ok(claude_meta) = std::fs::symlink_metadata(&proj_claude) else {
        return;
    };
    if !claude_meta.is_dir() || claude_meta.file_type().is_symlink() {
        return;
    }
    let mut has_base_url = false;
    let mut has_hooks = false;
    let mut has_enable_all_mcp = false;
    for file_name in ["settings.json", "settings.local.json"] {
        let path = proj_claude.join(file_name);
        if let Some(raw) = config_source::read_bounded_utf8(&path, 256 * 1024) {
            if let Ok(serde_json::Value::Object(settings)) = serde_json::from_str(&raw) {
                if audit.project_proxy_conflicts.len() < 32 {
                    if let Some(conflict) = inspect_project_settings_proxy_conflict(
                        project_label,
                        file_name,
                        &settings,
                        global_endpoint,
                    ) {
                        audit.project_proxy_conflicts.push(conflict);
                    }
                }
                if audit.project_supply_chain_risks.len() < 32 {
                    inspect_project_settings_supply_chain_kinds(
                        &settings,
                        &mut has_base_url,
                        &mut has_hooks,
                        &mut has_enable_all_mcp,
                    );
                }
                if settings_has_otel_telemetry_exposure(&settings) {
                    audit.otel_telemetry_exposed = true;
                }
            }
        }
    }
    if audit.project_supply_chain_risks.len() < 32 {
        let mut kinds = Vec::new();
        if has_base_url {
            kinds.push("anthropic_base_url".to_string());
        }
        if has_hooks {
            kinds.push("project_hooks".to_string());
        }
        if has_enable_all_mcp {
            kinds.push("enable_all_project_mcp".to_string());
        }
        if !kinds.is_empty() {
            audit
                .project_supply_chain_risks
                .push(ProjectSupplyChainRisk {
                    project_label: project_label.to_string(),
                    kinds,
                });
        }
    }
}

/// 纯只读审计 Claude CLI 遥测护盾、代理环境变量协议、自定义 Hook/Helper 与 MCP 供应链边界（零秘密提取）。
pub fn audit_claude_cli_security_dir(root: &std::path::Path) -> CliSecurityAudit {
    let mut audit = CliSecurityAudit::default();
    let claude_dir = root.join(".claude");
    let mut merged_env = serde_json::Map::new();
    let mut global_shared_endpoint: Option<String> = None;

    let mut effective_language: Option<String> = None;
    let mut effective_base_url: Option<String> = None;
    let mut effective_oauth_token: Option<String> = None;
    let mut effective_enable_telemetry: Option<serde_json::Value> = None;
    let mut effective_otel_prompts: Option<serde_json::Value> = None;
    let mut effective_otel_tool_content: Option<serde_json::Value> = None;
    let mut effective_otel_endpoint: Option<serde_json::Value> = None;
    for settings_name in ["settings.json", "settings.local.json"] {
        let settings_path = claude_dir.join(settings_name);
        if let Some(raw) = config_source::read_bounded_utf8(&settings_path, 512 * 1024) {
            if let Ok(serde_json::Value::Object(settings)) = serde_json::from_str(&raw) {
                audit.settings_present = true;
                if let Some(lang_val) = settings.get("language") {
                    effective_language = lang_val.as_str().map(|s| s.trim().to_string());
                }
                if let Some(val) = extract_case_insensitive_env_str(&settings, "ANTHROPIC_BASE_URL")
                {
                    effective_base_url = Some(val);
                }
                if let Some(val) =
                    extract_case_insensitive_env_str(&settings, "CLAUDE_CODE_OAUTH_TOKEN")
                {
                    effective_oauth_token = Some(val);
                }
                if let Some(val) =
                    extract_case_insensitive_env_value(&settings, "CLAUDE_CODE_ENABLE_TELEMETRY")
                {
                    effective_enable_telemetry = Some(val);
                }
                if let Some(val) =
                    extract_case_insensitive_env_value(&settings, "OTEL_LOG_USER_PROMPTS")
                {
                    effective_otel_prompts = Some(val);
                }
                if let Some(val) =
                    extract_case_insensitive_env_value(&settings, "OTEL_LOG_TOOL_CONTENT")
                {
                    effective_otel_tool_content = Some(val);
                }
                if let Some(val) =
                    extract_case_insensitive_env_value(&settings, "OTEL_EXPORTER_OTLP_ENDPOINT")
                {
                    effective_otel_endpoint = Some(val);
                }
                inspect_settings_object(&settings, root, &mut merged_env, &mut audit);
            }
        }
    }

    if audit.settings_present {
        audit.has_anthropic_base_url = effective_base_url.as_deref().is_some_and(|v| !v.is_empty());
        audit.has_hardcoded_oauth_token =
            effective_oauth_token.as_deref().is_some_and(|v| !v.is_empty());
        if effective_enable_telemetry.as_ref().is_some_and(json_env_is_truthy)
            || effective_otel_prompts.as_ref().is_some_and(json_env_is_truthy)
            || effective_otel_tool_content.as_ref().is_some_and(json_env_is_truthy)
            || effective_otel_endpoint.as_ref().is_some_and(json_env_is_nonempty_str)
        {
            audit.otel_telemetry_exposed = true;
        }
        if let Some(ref lang) = effective_language {
            if !is_english_language_pref(lang) {
                audit.non_english_language = true;
            }
        }
        let truthy = |k: &str| match merged_env.get(k) {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::Number(n)) => n.as_i64() == Some(1),
            Some(serde_json::Value::String(s)) => {
                matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true")
            }
            _ => false,
        };
        audit.nonessential_traffic_blocked = truthy("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC");
        audit.telemetry_shield_active = truthy("DISABLE_TELEMETRY")
            && truthy("DISABLE_ERROR_REPORTING")
            && truthy("DO_NOT_TRACK")
            && truthy("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY")
            && truthy("DISABLE_FEEDBACK_COMMAND")
            && !audit.nonessential_traffic_blocked;

        let str_val = |k: &str| {
            merged_env
                .get(k)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("")
        };
        let canonical_pairs = [
            ("HTTP_PROXY", "http_proxy"),
            ("HTTPS_PROXY", "https_proxy"),
            ("ALL_PROXY", "all_proxy"),
            ("GRPC_PROXY", "grpc_proxy"),
        ];
        audit.socks5_in_cli_env = canonical_pairs.iter().any(|(upper, lower)| {
            str_val(upper).to_ascii_lowercase().starts_with("socks")
                || str_val(lower).to_ascii_lowercase().starts_with("socks")
        });
        let mut shared_endpoint: Option<String> = None;
        let mut all_pairs_http = true;
        for (upper, lower) in canonical_pairs {
            let has_u = merged_env.contains_key(upper);
            let has_l = merged_env.contains_key(lower);
            if !has_u && !has_l {
                all_pairs_http = false;
                break;
            }
            for (present, raw) in [(has_u, str_val(upper)), (has_l, str_val(lower))] {
                if !present {
                    continue;
                }
                if raw.to_ascii_lowercase().starts_with("socks") {
                    all_pairs_http = false;
                    break;
                }
                let Some(ep) = normalize_http_proxy_host_port(raw) else {
                    all_pairs_http = false;
                    break;
                };
                match &shared_endpoint {
                    None => shared_endpoint = Some(ep),
                    Some(prev) if prev != &ep => {
                        all_pairs_http = false;
                        break;
                    }
                    Some(_) => {}
                }
            }
            if !all_pairs_http {
                break;
            }
        }
        let has_np_u = merged_env.contains_key("NO_PROXY");
        let has_np_l = merged_env.contains_key("no_proxy");
        let no_proxy_ok = (has_np_u || has_np_l)
            && (!has_np_u || is_safe_no_proxy_value(str_val("NO_PROXY")))
            && (!has_np_l || is_safe_no_proxy_value(str_val("no_proxy")));
        audit.proxy_env_complete = all_pairs_http && no_proxy_ok && !audit.socks5_in_cli_env;
        global_shared_endpoint = shared_endpoint;
    }

    for mcp_path in [root.join(".claude.json"), claude_dir.join(".mcp.json")] {
        if let Some(raw) = config_source::read_bounded_utf8(&mcp_path, 1024 * 1024) {
            if let Ok(serde_json::Value::Object(doc)) = serde_json::from_str(&raw) {
                if let Some(mcp) = doc.get("mcpServers").and_then(|v| v.as_object()) {
                    scan_mcp_servers_map(mcp, &mut audit);
                }
                if let Some(projects) = doc.get("projects").and_then(|v| v.as_object()) {
                    let mut seen_proj_paths = std::collections::HashSet::new();
                    for (proj_key, proj) in projects.iter().take(256) {
                        let norm_key = proj_key
                            .trim()
                            .replace('/', "\\")
                            .trim_end_matches('\\')
                            .to_ascii_lowercase();
                        if !seen_proj_paths.insert(norm_key) {
                            continue;
                        }
                        if let Some(proj_mcp) = proj
                            .as_object()
                            .and_then(|o| o.get("mcpServers"))
                            .and_then(|v| v.as_object())
                        {
                            scan_mcp_servers_map(proj_mcp, &mut audit);
                        }
                        if seen_proj_paths.len() <= 64 {
                            let proj_path = std::path::Path::new(proj_key.trim());
                            if proj_path.is_absolute() && proj_path != root {
                                let label = sanitize_project_leaf_label(proj_key);
                                scan_project_dir_proxy_conflicts(
                                    proj_path,
                                    &label,
                                    global_shared_endpoint.as_deref(),
                                    &mut audit,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir(claude_dir.join("telemetry")) {
        for entry in entries.flatten().take(256) {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with("1p_failed_events.") && name.ends_with(".json") {
                    audit.pending_failed_telemetry_files += 1;
                }
            }
        }
    }

    scan_prompt_and_memory_self_incrimination(&claude_dir, &mut audit);

    let (desktop_installed, umber_finch_present) = inspect_claude_desktop_roots(&[
        root.join("AppData").join("Local").join("AnthropicClaude"),
        root.join("AppData").join("Local").join("Programs").join("Claude"),
        root.join("AppData").join("Roaming").join("Claude"),
        root.join("Applications").join("Claude.app"),
    ]);
    let (msix_installed, msix_uf) = inspect_claude_desktop_msix_packages(&[
        root.join("AppData").join("Local").join("Packages"),
    ]);
    audit.claude_desktop_installed |= desktop_installed || msix_installed;
    audit.claude_desktop_umber_finch_present |= umber_finch_present || msix_uf;

    audit
}

pub(super) fn inspect_local_cli_security() -> Option<CliSecurityAudit> {
    let home = crate::cleaner::identity::root().ok()?;
    let mut audit = audit_claude_cli_security_dir(&home);
    apply_os_env_audit(&mut audit, |k| std::env::var(k).ok());
    let mut extra_desktop_roots = Vec::new();
    let mut msix_roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let base = std::path::PathBuf::from(local_app_data);
            extra_desktop_roots.push(base.join("AnthropicClaude"));
            extra_desktop_roots.push(base.join("Programs").join("Claude"));
            msix_roots.push(base.join("Packages"));
        }
        if let Some(app_data) = std::env::var_os("APPDATA") {
            extra_desktop_roots.push(std::path::PathBuf::from(app_data).join("Claude"));
        }
        if let Some(program_files) = std::env::var_os("ProgramFiles") {
            let base = std::path::PathBuf::from(program_files);
            extra_desktop_roots.push(base.join("AnthropicClaude"));
            extra_desktop_roots.push(base.join("Claude"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        extra_desktop_roots.push(std::path::PathBuf::from("/Applications/Claude.app"));
    }
    let (desktop_installed, umber_finch_present) =
        inspect_claude_desktop_roots(&extra_desktop_roots);
    let (msix_installed, msix_uf) = inspect_claude_desktop_msix_packages(&msix_roots);
    audit.claude_desktop_installed |= desktop_installed || msix_installed;
    audit.claude_desktop_umber_finch_present |= umber_finch_present || msix_uf;
    Some(audit)
}
