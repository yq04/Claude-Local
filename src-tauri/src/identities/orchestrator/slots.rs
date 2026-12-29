// [INPUT]: cli-slots/<record_id>、身份保险库 Store/Record（含 32 字节主密钥与 banned_identities.json 封禁列表）、宿主机 ~/.claude 与 ~/.claude.json、运行中 ClaudeProcess 快照与跨进程 slot_pacing_v1.json。
// [OUTPUT]: Windows (PID, CreationTime) 防 PID 复用槽位会话识别、8+ hex 唯一前缀槽位解析（无条件硬排除封禁归档账号）、按身份去重的 CLI / 浏览器同出口并发守卫、孤儿租约/死会话清理、隔离槽位干净物化（skills/hooks 等共享子目录禁用联接并按长度与 mtime 做有界增量复制、settings 合并后递归大小写无关剥离 5 类高危 helper/statusLine 与敏感 CLAUDE_CONFIG_DIR/ANTHROPIC_*/CLAUDE_CODE_*/AWS_*/OTEL_* 凭据环境变量［白名单放行 PowerShell/免弹窗/思考档位/隐藏账号信息/云端连接器/反馈/Cron 等 22 项良性本地参数并校验合法取值，默认注入 `CLAUDE_CODE_DISABLE_CRON=1` 防止一次性子代理残留 `/loop` 调度，并在宿主启用 bypassPermissions 时同步标记 bypassPermissionsModeAccepted］、mcpServers/.mcp.json 凭证与代理 env/headers 净化并输出脱敏告警码、按 record_id HMAC 派生稳定独立 userID/anonymousId/machineID 与确定性 firstStartTime、same_owner 缺失 UUID 拒认并续接 cachedGrowthBookFeatures*/cachedFeatureFlags*、清理 1p_failed_events 遥测死信、过滤非回环/通配 NO_PROXY 并强锁安全回环 localhost/127.0.0.1/::1）、跨进程单调同出口错峰节流（1800–3400ms）、崩溃凭据抢救回灌及 429/鉴权失败即时冷却入狱。
// [POS]: orchestrator 子代理槽位生命周期层；严格遵守句柄排空、防串号漂移与私有 ACL 写盘边界，保持主目录 ~/.claude.json s13 userID 不变。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{
    config::{
        acquire_orchestrate_lock, default_schema_one, exit_key, load_config, now_epoch_ms,
        read_claude_dir_http_proxy, read_safe_value, read_settings_http_proxy,
        safe_real_dir, save_config, truncate_display, validate_http_proxy, SmartRelayConfig,
        ACTIVE_LEASE_STARTUP_WINDOW_SEC, CLI_SLOTS_DIR, DEFAULT_COOLDOWN_SEC, MAX_COPY_BYTES,
        MAX_COPY_DEPTH, MAX_COPY_FILES, MAX_SESSION_JSON_BYTES, MAX_SLOT_JSON_BYTES,
        PROXY_ENV_KEYS_URL, SLOT_DRIFTED_FILE, SLOT_LEASE_FILE, SLOT_MANIFEST_FILE,
        SLOT_PACING_FILE, STRIP_SLOT_ENV_KEYS,
    },
    evaluator::{evaluate_pool, resolve_slot_proxy_with_fallback, AccountView, ActiveSlotView},
};
use crate::{
    cleaner::{self, identity, ClaudeProcess},
    identities::{codec, database, private, profile, store::Store, usage, valid_id},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const STRIP_SLOT_SETTINGS_KEYS_LOWER: &[&str] = &[
    "apikeyhelper",
    "api_key_helper",
    "otelheadershelper",
    "otel_headers_helper",
    "awsauthrefresh",
    "aws_auth_refresh",
    "awscredentialexport",
    "aws_credential_export",
    "gcpauthrefresh",
    "gcp_auth_refresh",
    "customheaders",
    "custom_headers",
    "statusline",
    "status_line",
];

#[cfg(windows)]
const WIN_EPOCH_DIFF_TICKS: u64 = 116_444_736_000_000_000;
#[cfg(windows)]
const WIN_EPOCH_DIFF_MS: u64 = 11_644_473_600_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SlotLease {
    schema: u8,
    record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    session_tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    proxy: Option<String>,
    acquired_at_sec: u64,
    jitter_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SlotManifest {
    schema: u8,
    record_id: String,
    created_at_sec: u64,
    links: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    isolation_warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SlotAcquireResult {
    pub schema: u8,
    pub ok: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jitter_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_on_exit: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_same_exit_concurrency: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SlotReleaseResult {
    pub schema: u8,
    pub ok: bool,
    pub status: String,
    pub record_id: String,
    pub credentials_synced: bool,
    pub usage_ingested: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cooldown_until_sec: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[cfg(windows)]
fn session_file_matches_process_creation(
    proc: &ClaudeProcess,
    session_path: &Path,
    session_json: Option<&Value>,
) -> bool {
    if proc.created <= WIN_EPOCH_DIFF_TICKS {
        return true;
    }
    let proc_start_ms = (proc.created / 10_000).saturating_sub(WIN_EPOCH_DIFF_MS);
    if let Some(val) = session_json {
        let raw_ts = val
            .get("startedAt")
            .or_else(|| val.get("started_at"))
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_i64().filter(|&x| x > 0).map(|x| x as u64))
            });
        if let Some(ts) = raw_ts {
            let started_ms = if ts < 10_000_000_000 {
                ts.saturating_mul(1000)
            } else {
                ts
            };
            if proc_start_ms > started_ms.saturating_add(15_000) {
                return false;
            }
            return true;
        }
    }
    if let Ok(meta) = fs::symlink_metadata(session_path) {
        if let Ok(modified) = meta.modified() {
            if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                let mtime_ms = dur.as_millis().min(u64::MAX as u128) as u64;
                if mtime_ms > 0 && proc_start_ms > mtime_ms.saturating_add(5_000) {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(not(windows))]
fn session_file_matches_process_creation(
    _proc: &ClaudeProcess,
    _session_path: &Path,
    _session_json: Option<&Value>,
) -> bool {
    true
}

fn collect_slot_sessions_in_dir(
    slot_dir: &Path,
    running_map: &HashMap<i32, &ClaudeProcess>,
) -> Vec<profile::ActiveSession> {
    if running_map.is_empty() || !safe_real_dir(slot_dir) {
        return Vec::new();
    }
    let sessions_dir = slot_dir.join("sessions");
    if !safe_real_dir(&sessions_dir) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&sessions_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen_pids = HashSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Some(stem) = name_str.strip_suffix(".json") else {
            continue;
        };
        let Ok(pid) = stem.parse::<i32>() else {
            continue;
        };
        if pid <= 0 || !seen_pids.insert(pid) {
            continue;
        }
        let Some(proc) = running_map.get(&pid) else {
            continue;
        };
        let session_path = entry.path();
        let val = read_safe_value(&session_path, MAX_SESSION_JSON_BYTES);
        if !session_file_matches_process_creation(proc, &session_path, val.as_ref()) {
            continue;
        }
        let mut workspace = None;
        let mut entrypoint = proc.name.clone();
        if let Some(val) = val {
            if let Some(cwd) = val.get("cwd").and_then(Value::as_str) {
                let folder = Path::new(cwd)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(cwd);
                workspace = truncate_display(folder, 48);
            }
            if let Some(ep) = val.get("entrypoint").and_then(Value::as_str) {
                entrypoint = match ep {
                    "cli" => "CLI".into(),
                    "claude-vscode" => "VS Code".into(),
                    "claude-desktop" => "Claude Desktop".into(),
                    "sdk-cli" => "SDK".into(),
                    "mcp" => "MCP".into(),
                    other => truncate_display(other, 24).unwrap_or(entrypoint),
                };
            }
        }
        out.push(profile::ActiveSession {
            pid,
            workspace,
            entrypoint,
        });
    }
    out.sort_by_key(|s| s.pid);
    out
}

fn prune_dead_slot_sessions(slot_dir: &Path, live_pids: &[i32]) {
    let sessions_dir = slot_dir.join("sessions");
    if !safe_real_dir(&sessions_dir) {
        return;
    }
    let live_set: HashSet<i32> = live_pids.iter().copied().collect();
    let Ok(entries) = fs::read_dir(&sessions_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if cleaner::linked(&meta) || !meta.is_file() {
            continue;
        }
        let Some(stem) = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".json"))
        else {
            continue;
        };
        if let Ok(pid) = stem.parse::<i32>() {
            if !live_set.contains(&pid) {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

pub(crate) fn live_slot_pids_in_dir(slot_dir: &Path, running: &[ClaudeProcess]) -> Vec<i32> {
    if running.is_empty() {
        return Vec::new();
    }
    let running_map: HashMap<i32, &ClaudeProcess> =
        running.iter().map(|p| (p.pid, p)).collect();
    collect_slot_sessions_in_dir(slot_dir, &running_map)
        .into_iter()
        .map(|s| s.pid)
        .collect()
}

pub(crate) fn slot_sessions_by_record(
    app_data_dir: &Path,
    running: &[ClaudeProcess],
) -> BTreeMap<String, Vec<profile::ActiveSession>> {
    let mut map = BTreeMap::new();
    if running.is_empty() {
        return map;
    }
    let slots_root = app_data_dir.join(CLI_SLOTS_DIR);
    if !safe_real_dir(&slots_root) {
        return map;
    }
    let Ok(entries) = fs::read_dir(&slots_root) else {
        return map;
    };
    let running_map: HashMap<i32, &ClaudeProcess> =
        running.iter().map(|p| (p.pid, p)).collect();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str() else {
            continue;
        };
        if !valid_id(id) {
            continue;
        }
        let sessions = collect_slot_sessions_in_dir(&entry.path(), &running_map);
        if !sessions.is_empty() {
            map.insert(id.to_string(), sessions);
        }
    }
    map
}

pub(crate) fn slot_pids_by_record(
    app_data_dir: &Path,
    running: &[ClaudeProcess],
) -> BTreeMap<String, Vec<i32>> {
    slot_sessions_by_record(app_data_dir, running)
        .into_iter()
        .map(|(id, sessions)| (id, sessions.into_iter().map(|s| s.pid).collect()))
        .collect()
}

fn read_slot_lease(slot_dir: &Path) -> Option<SlotLease> {
    let path = slot_dir.join(SLOT_LEASE_FILE);
    let val = read_safe_value(&path, 16 * 1024)?;
    serde_json::from_value(val).ok()
}

pub(crate) fn slot_lease_fresh_by_mtime(slot_dir: &Path) -> bool {
    let path = slot_dir.join(SLOT_LEASE_FILE);
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return false;
    };
    if cleaner::linked(&meta) || !meta.is_file() {
        return false;
    }
    meta.modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .is_some_and(|age| age < Duration::from_secs(ACTIVE_LEASE_STARTUP_WINDOW_SEC))
}

fn scrub_slot_telemetry_dead_letters(slot_dir: &Path) {
    let telem = slot_dir.join("telemetry");
    if !safe_real_dir(&telem) {
        return;
    }
    let Ok(entries) = fs::read_dir(&telem) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.starts_with("1p_failed_events.") && name_str.ends_with(".json") {
            let p = entry.path();
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if !cleaner::linked(&meta) && meta.is_file() {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
}

pub(crate) fn scrub_idle_slot_artifacts(slot_dir: &Path) {
    for rel in [
        ".credentials.json",
        SLOT_LEASE_FILE,
        ".oauth_refresh.lock",
        ".oauth_refresh.lock.owner",
        ".storage-write.lock",
        ".claude.json.lock",
        "settings.json.lock",
    ] {
        let p = slot_dir.join(rel);
        if let Ok(meta) = fs::symlink_metadata(&p) {
            if !cleaner::linked(&meta) {
                if meta.is_dir() {
                    let _ = cleaner::file_io::remove_dir_all_retry(&p);
                } else if meta.is_file() {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
    scrub_slot_telemetry_dead_letters(slot_dir);
}

pub(crate) fn remove_idle_slot_dir(slot_dir: &Path) -> Result<(), String> {
    if !slot_dir.exists() {
        return Ok(());
    }
    for linked_sub in ["skills", "commands", "agents", "rules", "hooks"] {
        let _ = safe_remove_slot_entry(&slot_dir.join(linked_sub));
    }
    safe_remove_slot_entry(slot_dir)
}

pub(super) fn scan_active_slots(
    app_data_dir: &Path,
    slot_pids: &BTreeMap<String, Vec<i32>>,
    now_sec: u64,
) -> Vec<ActiveSlotView> {
    let slots_root = app_data_dir.join(CLI_SLOTS_DIR);
    if !safe_real_dir(&slots_root) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&slots_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str() else {
            continue;
        };
        if !valid_id(id) {
            continue;
        }
        let slot_dir = entry.path();
        if !safe_real_dir(&slot_dir) {
            continue;
        }
        let pids = slot_pids.get(id).cloned().unwrap_or_default();
        let mut lease = read_slot_lease(&slot_dir);
        let lease_fresh = lease.as_ref().is_some_and(|l| {
            now_sec.saturating_sub(l.acquired_at_sec) < ACTIVE_LEASE_STARTUP_WINDOW_SEC
        });
        if pids.is_empty() && lease.is_some() && !lease_fresh {
            let lease_path = slot_dir.join(SLOT_LEASE_FILE);
            if let Ok(meta) = fs::symlink_metadata(&lease_path) {
                if !cleaner::linked(&meta) && meta.is_file() {
                    let _ = fs::remove_file(&lease_path);
                }
            }
            lease = None;
        }
        let drifted = slot_dir.join(SLOT_DRIFTED_FILE).exists();
        if pids.is_empty() && lease.is_none() && !drifted {
            continue;
        }
        let proxy = lease
            .as_ref()
            .and_then(|l| l.proxy.clone())
            .or_else(|| read_settings_http_proxy(&slot_dir.join("settings.json")));
        out.push(ActiveSlotView {
            record_id: id.to_string(),
            proxy,
            session_tag: lease.as_ref().and_then(|l| l.session_tag.clone()),
            acquired_at_sec: lease.as_ref().map(|l| l.acquired_at_sec),
            lease_active: !pids.is_empty() || lease_fresh,
            live_pids: pids,
            drifted,
        });
    }
    out.sort_by(|a, b| a.record_id.cmp(&b.record_id));
    out
}

const UNKNOWN_DIRECT_EXIT: &str = "__direct__";
const DIRECT_IP_PREFIX: &str = "__direct_ip__:";

pub(super) fn slot_exit_key(proxy: Option<&str>, baseline_ip: Option<&str>) -> String {
    let key = exit_key(proxy);
    if key == UNKNOWN_DIRECT_EXIT {
        if let Some(ip) = baseline_ip.and_then(|ip| ip.parse::<std::net::IpAddr>().ok()) {
            return format!("{DIRECT_IP_PREFIX}{ip}");
        }
    }
    key
}

#[derive(Default)]
pub(super) struct ExitConcurrency(HashMap<String, HashSet<String>>);

impl ExitConcurrency {
    pub(super) fn add(&mut self, key: String, identity: String) {
        self.0.entry(key).or_default().insert(identity);
    }

    pub(super) fn other_identities(&self, key: &str, candidate_id: &str) -> usize {
        if key != UNKNOWN_DIRECT_EXIT && !key.starts_with(DIRECT_IP_PREFIX) {
            return self
                .0
                .get(key)
                .map_or(0, |ids| ids.len() - usize::from(ids.contains(candidate_id)));
        }
        // An unknown TUN route may share any known direct exit. Distinct known IPs need not compete.
        self.0
            .iter()
            .filter(|(route, _)| {
                route.as_str() == key
                    || route.as_str() == UNKNOWN_DIRECT_EXIT
                    || (key == UNKNOWN_DIRECT_EXIT && route.starts_with(DIRECT_IP_PREFIX))
            })
            .flat_map(|(_, ids)| ids)
            .filter(|id| id.as_str() != candidate_id)
            .collect::<HashSet<_>>()
            .len()
    }
}

fn browser_scope(root: &Path, slot: &str) -> Option<PathBuf> {
    if slot == "legacy" {
        Some(root.to_path_buf())
    } else if valid_id(slot) {
        Some(root.join("contexts").join(slot))
    } else {
        None
    }
}

fn direct_browser_baseline(root: &Path, slot: &str) -> Option<String> {
    let scope = browser_scope(root, slot)?;
    if !safe_real_dir(&scope)
        || !crate::browser::config::load(&scope)
            .ok()?
            .proxy
            .trim()
            .is_empty()
    {
        return None;
    }
    crate::browser::workspaces::load_slot_exit_baseline(root, &scope).map(|baseline| baseline.ip)
}

fn cli_exit_key(
    app_data_dir: &Path,
    browser_slots: &HashMap<String, String>,
    identity: &str,
    proxy: Option<&str>,
) -> String {
    if proxy.is_some() {
        return slot_exit_key(proxy, None);
    }
    let browser_root = app_data_dir.join("browser");
    let baseline = if valid_id(identity) {
        let slot_dir = app_data_dir.join(CLI_SLOTS_DIR).join(identity);
        if safe_real_dir(&slot_dir) && private::parents(&slot_dir).is_ok() {
            read_safe_value(&slot_dir.join("exit-baseline.json"), 8192)
                .and_then(|value| value.get("ip")?.as_str().map(str::to_owned))
        } else {
            None
        }
    } else {
        None
    };
    let baseline = baseline.or_else(|| {
        browser_slots
            .get(identity)
            .and_then(|slot| direct_browser_baseline(&browser_root, slot))
    });
    slot_exit_key(None, baseline.as_deref())
}

#[allow(clippy::too_many_arguments)]
fn exit_concurrency_counts(
    app_data_dir: &Path,
    home: &Path,
    active_id: &str,
    config: &SmartRelayConfig,
    global_default_proxy: Option<&str>,
    cli_running: bool,
    active_slots: &[ActiveSlotView],
    browser_slots: &HashMap<String, String>,
) -> ExitConcurrency {
    let mut counts = ExitConcurrency::default();
    if cli_running {
        let live_proxy = config
            .slot_proxies
            .get(active_id)
            .cloned()
            .or_else(|| read_claude_dir_http_proxy(&home.join(".claude")))
            .or_else(|| global_default_proxy.map(str::to_string));
        let key = cli_exit_key(
            app_data_dir,
            browser_slots,
            active_id,
            live_proxy.as_deref(),
        );
        counts.add(key, active_id.to_string());
    }
    for slot in active_slots.iter().filter(|slot| slot.lease_active) {
        let key = cli_exit_key(
            app_data_dir,
            browser_slots,
            &slot.record_id,
            slot.proxy.as_deref(),
        );
        counts.add(key, slot.record_id.clone());
    }
    let browser_root = app_data_dir.join("browser");
    if browser_root.is_dir() {
        let bound = browser_slots
            .iter()
            .map(|(id, slot)| (slot, id))
            .collect::<HashMap<_, _>>();
        for (slot, profile_dir) in
            crate::browser::kill_switch::running_managed_profiles(&browser_root)
        {
            let b_proxy = profile_dir
                .parent()
                .and_then(|scope| crate::browser::config::load(scope).ok())
                .map(|cfg| cfg.proxy)
                .filter(|p| !p.trim().is_empty());
            let baseline = if b_proxy.is_none() {
                direct_browser_baseline(&browser_root, &slot)
            } else {
                None
            };
            let key = slot_exit_key(b_proxy.as_deref(), baseline.as_deref());
            let id = bound
                .get(&slot)
                .map_or_else(|| format!("browser:{slot}"), |id| (*id).clone());
            counts.add(key, id);
        }
    }
    counts
}

fn safe_remove_slot_entry(path: &Path) -> Result<(), String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if cleaner::linked(&meta) {
        #[cfg(target_os = "windows")]
        {
            if fs::remove_dir(path).is_err() {
                fs::remove_file(path).map_err(|e| format!("移除旧槽位链接失败: {e}"))?;
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            fs::remove_file(path).map_err(|e| format!("移除旧槽位链接失败: {e}"))?;
        }
    } else if meta.is_dir() {
        cleaner::file_io::remove_dir_all_retry(path)
            .map_err(|e| format!("清理旧槽位目录失败: {e}"))?;
    } else {
        fs::remove_file(path).map_err(|e| format!("移除旧槽位文件失败: {e}"))?;
    }
    Ok(())
}

fn copy_dir_bounded_excluding(
    src: &Path,
    dst: &Path,
    exclude_top_dir: Option<&str>,
    sanitize_markdown: bool,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    struct Budget {
        files: usize,
        bytes: u64,
    }
    fn entry_key(name: &std::ffi::OsStr) -> std::ffi::OsString {
        if cfg!(windows) {
            name.to_string_lossy().to_lowercase().into()
        } else {
            name.to_owned()
        }
    }

    fn walk_copy(
        src: &Path,
        dst: &Path,
        depth: usize,
        exclude_top_dir: Option<&str>,
        sanitize_markdown: bool,
        warnings: &mut Vec<String>,
        budget: &mut Budget,
    ) -> Result<(), String> {
        if fs::symlink_metadata(dst).is_ok_and(|meta| cleaner::linked(&meta) || !meta.is_dir()) {
            safe_remove_slot_entry(dst)?;
        }
        private::directory(dst)?;
        let entries = fs::read_dir(src).map_err(|e| format!("读取槽位资源失败: {e}"))?;
        let mut retained = HashSet::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("读取槽位资源失败: {e}"))?;
            let name = entry.file_name();
            if depth == 0 && exclude_top_dir.is_some_and(|ex| name.eq_ignore_ascii_case(ex)) {
                continue;
            }
            let src_path = entry.path();
            let meta =
                fs::symlink_metadata(&src_path).map_err(|e| format!("读取槽位资源失败: {e}"))?;
            if cleaner::linked(&meta) {
                continue;
            }
            let dst_path = dst.join(&name);
            if meta.is_dir() && depth < MAX_COPY_DEPTH {
                walk_copy(
                    &src_path,
                    &dst_path,
                    depth + 1,
                    None,
                    sanitize_markdown,
                    warnings,
                    budget,
                )?;
            } else if meta.is_file() {
                budget.files += 1;
                budget.bytes = budget.bytes.saturating_add(meta.len());
                if budget.files > MAX_COPY_FILES || budget.bytes > MAX_COPY_BYTES {
                    return Err("relay.error.slotResourceTooLarge".into());
                }
                let modified = meta
                    .modified()
                    .map_err(|e| format!("读取槽位资源时间失败: {e}"))?;
                let is_md = sanitize_markdown
                    && src_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("md"));
                let mut unchanged = false;
                if let Ok(dst_meta) = fs::symlink_metadata(&dst_path) {
                    if cleaner::linked(&dst_meta) || !dst_meta.is_file() {
                        safe_remove_slot_entry(&dst_path)?;
                    } else {
                        unchanged = dst_meta.len() == meta.len()
                            && dst_meta.modified().ok() == Some(modified)
                            && private::safe(&dst_path).is_ok();
                    }
                }
                if !unchanged {
                    let input = fs::File::open(&src_path)
                        .map_err(|e| format!("打开源槽位资源失败: {e}"))?;
                    let mut data = Vec::with_capacity(meta.len() as usize);
                    (&input)
                        .take(meta.len() + 1)
                        .read_to_end(&mut data)
                        .map_err(|e| format!("读取槽位资源失败: {e}"))?;
                    if data.len() as u64 != meta.len()
                        || input.metadata().and_then(|meta| meta.modified()).ok() != Some(modified)
                    {
                        return Err("槽位资源在复制期间发生变化，请重试。".into());
                    }
                    let out_bytes = if is_md {
                        sanitize_slot_claude_md_bytes(&data, warnings)
                    } else {
                        data
                    };
                    private::write(&dst_path, &out_bytes)?;
                    let dst_file = fs::OpenOptions::new()
                        .write(true)
                        .open(&dst_path)
                        .map_err(|e| format!("打开槽位资源失败: {e}"))?;
                    dst_file
                        .set_modified(modified)
                        .map_err(|e| format!("设置槽位资源时间失败: {e}"))?;
                }
            } else {
                continue;
            }
            retained.insert(entry_key(&name));
        }
        for entry in fs::read_dir(dst).map_err(|e| format!("读取目标槽位资源失败: {e}"))?
        {
            let entry = entry.map_err(|e| format!("读取目标槽位资源失败: {e}"))?;
            if !retained.contains(&entry_key(&entry.file_name())) {
                safe_remove_slot_entry(&entry.path())?;
            }
        }
        Ok(())
    }
    let mut budget = Budget { files: 0, bytes: 0 };
    walk_copy(
        src,
        dst,
        0,
        exclude_top_dir,
        sanitize_markdown,
        warnings,
        &mut budget,
    )
}

pub(super) fn link_or_copy_shared_subdir_with_warnings(
    src_root: &Path,
    slot_dir: &Path,
    name: &str,
    warnings: &mut Vec<String>,
) -> Result<Option<String>, String> {
    let dst = slot_dir.join(name);
    let src = src_root.join(name);
    match fs::symlink_metadata(&src) {
        Ok(meta) if meta.is_dir() && !cleaner::linked(&meta) && private::safe(&src).is_ok() => {}
        Ok(_) => {
            safe_remove_slot_entry(&dst)?;
            return Ok(None);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            safe_remove_slot_entry(&dst)?;
            return Ok(None);
        }
        Err(e) => return Err(format!("读取槽位资源失败: {e}")),
    }
    let sanitize_md = matches!(name, "rules" | "agents" | "skills");
    // Never expose account-bound remote `skills/synced` or executable `hooks`/shared dirs via NTFS junction.
    if name == "skills" {
        copy_dir_bounded_excluding(&src, &dst, Some("synced"), sanitize_md, warnings)?;
        return Ok(Some("copy".into()));
    }
    copy_dir_bounded_excluding(&src, &dst, None, sanitize_md, warnings)?;
    Ok(Some("copy".into()))
}

#[cfg(test)]
pub(super) fn link_or_copy_shared_subdir(
    src_root: &Path,
    slot_dir: &Path,
    name: &str,
) -> Result<Option<String>, String> {
    let mut warnings = Vec::new();
    link_or_copy_shared_subdir_with_warnings(src_root, slot_dir, name, &mut warnings)
}

fn strip_dangerous_slot_value(val: &mut Value) {
    match val {
        Value::Object(map) => strip_dangerous_slot_keys(map),
        Value::Array(items) => {
            for item in items.iter_mut() {
                strip_dangerous_slot_value(item);
            }
        }
        _ => {}
    }
}

fn strip_dangerous_slot_keys(map: &mut Map<String, Value>) {
    map.retain(|k, _| {
        let lower = k.to_ascii_lowercase();
        !STRIP_SLOT_SETTINGS_KEYS_LOWER.contains(&lower.as_str())
    });
    for v in map.values_mut() {
        strip_dangerous_slot_value(v);
    }
}

const BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER: &[&str] = &[
    "CLAUDE_CODE_USE_POWERSHELL_TOOL",
    "CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS",
    "CLAUDE_CODE_GIT_BASH_PATH",
    "CLAUDE_CODE_SHELL",
    "CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT",
    "CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT",
    "CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT",
    "CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY",
    "CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK",
    "CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD",
    "CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP",
    "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY",
    "CLAUDE_CODE_DISABLE_TERMINAL_TITLE",
    "CLAUDE_CODE_DISABLE_AUTO_MEMORY",
    "CLAUDE_CODE_HIDE_ACCOUNT_INFO",
    "CLAUDE_CODE_DISABLE_CRON",
    "ENABLE_CLAUDEAI_MCP_SERVERS",
    "DISABLE_FEEDBACK_COMMAND",
    "CLAUDE_CODE_EFFORT_LEVEL",
    "CLAUDE_CODE_AUTOCOMPACT_PCT_OVERRIDE",
    "CLAUDE_CODE_AUTO_COMPACT_WINDOW",
    "CLAUDE_CODE_SUBAGENT_MODEL",
];

fn is_sensitive_slot_env_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let upper = key.to_ascii_uppercase();
    if BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER.contains(&upper.as_str()) {
        return false;
    }
    STRIP_SLOT_ENV_KEYS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(key))
        || PROXY_ENV_KEYS_URL
            .iter()
            .any(|k| k.eq_ignore_ascii_case(key))
        || lower == "no_proxy"
        || STRIP_SLOT_SETTINGS_KEYS_LOWER.contains(&lower.as_str())
        || upper == "CLAUDE_CONFIG_DIR"
        || upper == "CLAUDECODE"
        || upper.starts_with("CLAUDE_LOCAL_RELAY_")
        || upper.starts_with("ANTHROPIC_")
        || upper.starts_with("CLAUDE_CODE_")
        || upper.starts_with("AWS_")
        || upper.starts_with("OTEL_")
        || upper.contains("TOKEN")
        || upper.contains("SECRET")
        || upper.contains("PASSWORD")
        || upper.contains("CREDENTIAL")
        || upper.contains("API_KEY")
        || upper.contains("APIKEY")
        || upper.contains("AUTH")
        || upper.contains("COOKIE")
        || upper.contains("PROXY")
}

fn is_sensitive_mcp_env_key(key: &str) -> bool {
    key.to_ascii_uppercase().starts_with("CLAUDE_CODE_") || is_sensitive_slot_env_key(key)
}

fn canonical_loopback_no_proxy_token(entry: &str) -> Option<String> {
    let trimmed = entry.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(char::is_control)
        || trimmed.contains('*')
        || trimmed.starts_with('.')
    {
        return None;
    }
    let host = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    if host.eq_ignore_ascii_case("localhost") {
        return Some("localhost".to_string());
    }
    let ip = host.parse::<std::net::IpAddr>().ok()?;
    if !ip.is_loopback() {
        return None;
    }
    Some(ip.to_string())
}

fn sanitize_slot_no_proxy(raw_values: &[&str]) -> String {
    let mut entries: Vec<String> = Vec::new();
    for raw in raw_values {
        if raw.chars().any(char::is_control) {
            continue;
        }
        for part in raw.split(',') {
            if let Some(tok) = canonical_loopback_no_proxy_token(part) {
                if !entries.iter().any(|existing| existing.eq_ignore_ascii_case(&tok)) {
                    entries.push(tok);
                }
            }
        }
    }
    for required in ["localhost", "127.0.0.1", "::1"] {
        if !entries
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(required))
        {
            entries.push(required.to_string());
        }
    }
    entries.join(",")
}

fn is_sensitive_mcp_header_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower == "authorization"
        || lower == "proxy-authorization"
        || lower == "cookie"
        || lower == "x-api-key"
        || lower.contains("token")
        || lower.contains("secret")
        || lower.contains("key")
        || lower.contains("auth")
        || lower.contains("password")
        || lower.contains("credential")
}

fn sanitize_mcp_value_recursive(val: &mut Value) -> bool {
    let mut removed = false;
    match val {
        Value::Object(map) => {
            let before = map.len();
            map.retain(|k, _| {
                let lower = k.to_ascii_lowercase();
                !STRIP_SLOT_SETTINGS_KEYS_LOWER.contains(&lower.as_str())
            });
            if map.len() != before {
                removed = true;
            }
            for (k, v) in map.iter_mut() {
                if k.eq_ignore_ascii_case("env") {
                    if let Value::Object(env_map) = v {
                        let env_before = env_map.len();
                        env_map.retain(|ek, _| !is_sensitive_mcp_env_key(ek));
                        if env_map.len() != env_before {
                            removed = true;
                        }
                    }
                } else if k.eq_ignore_ascii_case("headers") {
                    if let Value::Object(hdr_map) = v {
                        let hdr_before = hdr_map.len();
                        hdr_map.retain(|hk, _| !is_sensitive_mcp_header_key(hk));
                        if hdr_map.len() != hdr_before {
                            removed = true;
                        }
                    }
                }
                if sanitize_mcp_value_recursive(v) {
                    removed = true;
                }
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                if sanitize_mcp_value_recursive(item) {
                    removed = true;
                }
            }
        }
        _ => {}
    }
    removed
}

fn sanitize_mcp_servers_value(
    val: &mut Value,
    warning_code: &str,
    warnings: &mut Vec<String>,
) {
    if sanitize_mcp_value_recursive(val) && !warnings.iter().any(|w| w == warning_code) {
        warnings.push(warning_code.to_string());
    }
}

fn is_valid_benign_slot_claude_code_env_value(key: &str, val: &Value) -> bool {
    let Some(raw) = val.as_str() else {
        return false;
    };
    let s = raw.trim();
    if s.is_empty() || s.len() > 260 || s.chars().any(char::is_control) {
        return false;
    }
    let upper = key.to_ascii_uppercase();
    match upper.as_str() {
        "CLAUDE_CODE_USE_POWERSHELL_TOOL"
        | "CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT"
        | "CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT"
        | "CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT"
        | "CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY"
        | "CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK"
        | "CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD"
        | "CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP"
        | "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"
        | "CLAUDE_CODE_DISABLE_TERMINAL_TITLE"
        | "CLAUDE_CODE_DISABLE_AUTO_MEMORY"
        | "CLAUDE_CODE_HIDE_ACCOUNT_INFO"
        | "CLAUDE_CODE_DISABLE_CRON"
        | "ENABLE_CLAUDEAI_MCP_SERVERS"
        | "DISABLE_FEEDBACK_COMMAND" => {
            matches!(s.to_ascii_lowercase().as_str(), "0" | "1" | "true" | "false")
        }
        "CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS"
        | "CLAUDE_CODE_AUTOCOMPACT_PCT_OVERRIDE"
        | "CLAUDE_CODE_AUTO_COMPACT_WINDOW" => s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit()),
        "CLAUDE_CODE_EFFORT_LEVEL" | "CLAUDE_CODE_SUBAGENT_MODEL" => {
            s.len() <= 64
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'[' | b']'))
        }
        "CLAUDE_CODE_GIT_BASH_PATH" | "CLAUDE_CODE_SHELL" => {
            !s.starts_with("\\\\")
                && !s.starts_with("//")
                && !s.contains("://")
                && !s
                    .chars()
                    .any(|c| matches!(c, '&' | '|' | ';' | '`' | '$' | '>' | '<' | '%' | '"' | '\''))
        }
        _ => false,
    }
}

fn merge_unique_json_strings(base: Option<&Value>, extra: Option<&Value>) -> Option<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for arr in [base.and_then(Value::as_array), extra.and_then(Value::as_array)].into_iter().flatten() {
        for item in arr {
            if let Some(s) = item.as_str() {
                if !seen.iter().any(|existing| existing == s) {
                    seen.push(s.to_string());
                    out.push(Value::String(s.to_string()));
                }
            }
        }
    }
    if out.is_empty() && base.is_none() && extra.is_none() {
        None
    } else {
        Some(Value::Array(out))
    }
}

fn merge_slot_permissions_objects(mut base: Map<String, Value>, local: Map<String, Value>) -> Value {
    for array_key in ["deny", "ask", "allow", "additionalDirectories"] {
        if base.contains_key(array_key) || local.contains_key(array_key) {
            if let Some(merged) = merge_unique_json_strings(base.get(array_key), local.get(array_key)) {
                base.insert(array_key.to_string(), merged);
            }
        }
    }
    for (k, v) in local {
        if !matches!(k.as_str(), "deny" | "ask" | "allow" | "additionalDirectories") {
            base.insert(k, v);
        }
    }
    Value::Object(base)
}

fn merge_slot_hooks_objects(mut base: Map<String, Value>, local: Map<String, Value>) -> Value {
    for (event_key, local_val) in local {
        match (base.remove(&event_key), local_val) {
            (Some(Value::Array(mut base_arr)), Value::Array(local_arr)) => {
                for item in local_arr {
                    if !base_arr.iter().any(|existing| existing == &item) {
                        base_arr.push(item);
                    }
                }
                base.insert(event_key, Value::Array(base_arr));
            }
            (Some(Value::Array(base_arr)), _non_array) => {
                // Never allow settings.local.json to wipe base security hooks with null/non-array.
                base.insert(event_key, Value::Array(base_arr));
            }
            (_, Value::Array(local_arr)) => {
                base.insert(event_key, Value::Array(local_arr));
            }
            (Some(prev_val), _) => {
                base.insert(event_key, prev_val);
            }
            (None, _) => {}
        }
    }
    Value::Object(base)
}

fn build_slot_settings(home: &Path, resolved_proxy: Option<&str>) -> Value {
    let claude_dir = home.join(".claude");
    let mut root = match read_safe_value(&claude_dir.join("settings.json"), 2 * 1024 * 1024) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    let mut env = match root.remove("env") {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    if let Some(Value::Object(mut local_map)) =
        read_safe_value(&claude_dir.join("settings.local.json"), 2 * 1024 * 1024)
    {
        if let Some(Value::Object(local_env)) = local_map.remove("env") {
            for (k, v) in local_env {
                env.insert(k, v);
            }
        }
        for (k, v) in local_map {
            if k == "permissions" {
                match (root.remove("permissions"), v) {
                    (Some(Value::Object(base_perms)), Value::Object(local_perms)) => {
                        root.insert(
                            "permissions".into(),
                            merge_slot_permissions_objects(base_perms, local_perms),
                        );
                    }
                    (Some(Value::Object(base_perms)), _) => {
                        root.insert("permissions".into(), Value::Object(base_perms));
                    }
                    (_, Value::Object(local_perms)) => {
                        root.insert("permissions".into(), Value::Object(local_perms));
                    }
                    _ => {}
                }
                continue;
            }
            if k == "hooks" {
                match (root.remove("hooks"), v) {
                    (Some(Value::Object(base_hooks)), Value::Object(local_hooks)) => {
                        root.insert(
                            "hooks".into(),
                            merge_slot_hooks_objects(base_hooks, local_hooks),
                        );
                    }
                    (_, other_hooks) => {
                        root.insert("hooks".into(), other_hooks);
                    }
                }
                continue;
            }
            root.insert(k, v);
        }
    }

    let raw_no_proxy: Vec<String> = env
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("no_proxy"))
        .filter_map(|(_, v)| v.as_str().map(str::to_owned))
        .collect();
    let raw_no_proxy_refs: Vec<&str> = raw_no_proxy.iter().map(String::as_str).collect();
    let no_proxy = sanitize_slot_no_proxy(&raw_no_proxy_refs);

    strip_dangerous_slot_keys(&mut root);
    strip_dangerous_slot_keys(&mut env);
    env.retain(|k, v| {
        let upper = k.to_ascii_uppercase();
        !is_sensitive_slot_env_key(k)
            && (!(upper.starts_with("CLAUDE_CODE_")
                || BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER.contains(&upper.as_str()))
                || is_valid_benign_slot_claude_code_env_value(k, v))
    });

    env.insert("DISABLE_TELEMETRY".into(), Value::String("1".into()));
    env.insert("DISABLE_ERROR_REPORTING".into(), Value::String("1".into()));
    env.insert("DO_NOT_TRACK".into(), Value::String("1".into()));
    if !env
        .keys()
        .any(|k| k.eq_ignore_ascii_case("CLAUDE_CODE_DISABLE_CRON"))
    {
        env.insert("CLAUDE_CODE_DISABLE_CRON".into(), Value::String("1".into()));
    }
    if !env
        .keys()
        .any(|k| k.eq_ignore_ascii_case("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY"))
    {
        env.insert(
            "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY".into(),
            Value::String("1".into()),
        );
    }
    if !env
        .keys()
        .any(|k| k.eq_ignore_ascii_case("DISABLE_FEEDBACK_COMMAND"))
    {
        env.insert("DISABLE_FEEDBACK_COMMAND".into(), Value::String("1".into()));
    }
    if let Some(proxy_url) = resolved_proxy {
        for k in PROXY_ENV_KEYS_URL {
            env.insert((*k).into(), Value::String(proxy_url.to_string()));
        }
    }
    env.insert("NO_PROXY".into(), Value::String(no_proxy.clone()));
    env.insert("no_proxy".into(), Value::String(no_proxy));
    root.insert("env".into(), Value::Object(env));
    Value::Object(root)
}

pub(crate) fn derive_slot_user_id(master_key: &[u8], record_id: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, master_key);
    let msg = format!("claude-local-slot-userid:v1:{record_id}");
    let tag = ring::hmac::sign(&key, msg.as_bytes());
    tag.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn derive_slot_anonymous_id(master_key: &[u8], record_id: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, master_key);
    let msg = format!("claude-local-slot-anonid:v1:{record_id}");
    let tag = ring::hmac::sign(&key, msg.as_bytes());
    let mut b = [0u8; 16];
    b.copy_from_slice(&tag.as_ref()[..16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "claude-cli-v1-{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3],
        b[4], b[5],
        b[6], b[7],
        b[8], b[9],
        b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub(crate) fn derive_slot_machine_id(master_key: &[u8], record_id: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, master_key);
    let msg = format!("claude-local-slot-machineid:v1:{record_id}");
    let tag = ring::hmac::sign(&key, msg.as_bytes());
    tag.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn derive_slot_first_start_time(master_key: &[u8], record_id: &str) -> Option<String> {
    // Use a fixed constant anchor epoch so `firstStartTime` is 100% deterministic for
    // `(master_key, record_id)` across archive rotations and matches `~/.claude.json` 1:1.
    const FIRST_START_ANCHOR_SEC: u64 = 1_740_000_000;
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, master_key);
    let msg = format!("claude-local-slot-firststart:v1:{record_id}");
    let tag = ring::hmac::sign(&key, msg.as_bytes());
    let jitter_sec = u32::from_be_bytes([
        tag.as_ref()[0],
        tag.as_ref()[1],
        tag.as_ref()[2],
        tag.as_ref()[3],
    ]) as u64
        % (14 * 86_400);
    let jitter_ms =
        (u16::from_be_bytes([tag.as_ref()[4], tag.as_ref()[5]]) as u32 % 1000) * 1_000_000;
    let stamped_sec = FIRST_START_ANCHOR_SEC
        .saturating_sub(3_600 + jitter_sec)
        .max(1_700_000_000);
    chrono::DateTime::<chrono::Utc>::from_timestamp(stamped_sec as i64, jitter_ms)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

pub(super) fn materialize_slot_dir(
    app_data_dir: &Path,
    store: &Store,
    record: &database::Record,
    resolved_proxy: Option<&str>,
    session_tag: Option<String>,
    jitter_ms: u64,
    now_sec: u64,
) -> Result<(PathBuf, Vec<String>), String> {
    let slots_root = app_data_dir.join(CLI_SLOTS_DIR);
    private::directory(&slots_root)?;
    let slot_dir = slots_root.join(&record.id);
    if let Ok(meta) = fs::symlink_metadata(&slot_dir) {
        if cleaner::linked(&meta) {
            return Err("relay.error.unsafeSlotPath".into());
        }
    }
    private::directory(&slot_dir)?;

    struct CredCleanupGuard {
        slot_dir: PathBuf,
        armed: bool,
    }
    impl Drop for CredCleanupGuard {
        fn drop(&mut self) {
            if self.armed {
                let cred_path = self.slot_dir.join(".credentials.json");
                if let Ok(meta) = fs::symlink_metadata(&cred_path) {
                    if !cleaner::linked(&meta) && meta.is_file() {
                        let _ = fs::remove_file(&cred_path);
                    }
                }
            }
        }
    }
    let mut cred_guard = CredCleanupGuard {
        slot_dir: slot_dir.clone(),
        armed: true,
    };

    let stage = store.load(record)?;
    let cred_src_path = store.home.join(".claude/.credentials.json");
    let mut filtered_creds = Map::new();
    if let Some(idx) = stage
        .manifest
        .sources
        .iter()
        .position(|s| s.path == cred_src_path)
    {
        if let Some(Value::Object(obj)) =
            read_safe_value(&stage.path.join(format!("data/{idx}")), 1024 * 1024)
        {
            for key in identity::base_credential_keys() {
                if let Some(v) = obj.get(*key) {
                    filtered_creds.insert((*key).into(), v.clone());
                }
            }
        }
    }
    let creds_bytes = serde_json::to_vec_pretty(&Value::Object(filtered_creds))
        .map_err(|_| "relay.error.serializeFailed".to_string())?;
    private::write(&slot_dir.join(".credentials.json"), &creds_bytes)?;

    let claude_src_path = store.home.join(".claude.json");
    let mut slot_claude = Map::new();
    let mut staged_uuid: Option<String> = None;
    if let Some(idx) = stage
        .manifest
        .sources
        .iter()
        .position(|s| s.path == claude_src_path)
    {
        if let Some(Value::Object(obj)) =
            read_safe_value(&stage.path.join(format!("data/{idx}")), MAX_SLOT_JSON_BYTES)
        {
            if let Some(oauth) = obj.get("oauthAccount") {
                staged_uuid = oauth
                    .get("accountUuid")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                slot_claude.insert("oauthAccount".into(), oauth.clone());
            }
        }
    }
    let existing_slot_claude_path = slot_dir.join(".claude.json");
    if !slot_dir.join(SLOT_DRIFTED_FILE).exists() {
        if let Some(Value::Object(existing_obj)) =
            read_safe_value(&existing_slot_claude_path, MAX_SLOT_JSON_BYTES)
        {
            let existing_uuid = existing_obj
                .get("oauthAccount")
                .and_then(|o| o.get("accountUuid"))
                .and_then(Value::as_str);
            let same_owner = match (staged_uuid.as_deref(), existing_uuid) {
                (Some(expected), Some(actual)) => expected.eq_ignore_ascii_case(actual),
                _ => false,
            };
            if same_owner {
                if let Some(n) = existing_obj.get("numStartups").and_then(Value::as_u64) {
                    slot_claude.insert("numStartups".into(), Value::from(n.saturating_add(1)));
                }
                for keep_key in [
                    "cachedGrowthBookFeatures",
                    "cachedGrowthBookFeaturesAt",
                    "cachedFeatureFlags",
                    "cachedFeatureFlagsAt",
                ] {
                    if let Some(val) = existing_obj.get(keep_key) {
                        slot_claude.insert(keep_key.into(), val.clone());
                    }
                }
            }
        }
    }
    if let Some(fst) = derive_slot_first_start_time(&store.key, &record.id) {
        slot_claude.insert("firstStartTime".into(), Value::String(fst));
    }
    if !slot_claude.contains_key("numStartups") {
        slot_claude.insert("numStartups".into(), Value::from(1u64));
    }
    slot_claude.insert(
        "userID".into(),
        Value::String(derive_slot_user_id(&store.key, &record.id)),
    );
    slot_claude.insert(
        "anonymousId".into(),
        Value::String(derive_slot_anonymous_id(&store.key, &record.id)),
    );
    slot_claude.insert(
        "machineID".into(),
        Value::String(derive_slot_machine_id(&store.key, &record.id)),
    );
    let mut isolation_warnings = Vec::new();
    if let Some(Value::Object(live_obj)) = read_safe_value(&claude_src_path, MAX_SLOT_JSON_BYTES) {
        if let Some(mcp_servers) = live_obj.get("mcpServers") {
            let mut sanitized_mcp = mcp_servers.clone();
            sanitize_mcp_servers_value(
                &mut sanitized_mcp,
                "relay.warning.mcpServersEnvSanitized",
                &mut isolation_warnings,
            );
            slot_claude.insert("mcpServers".into(), sanitized_mcp);
        }
    }
    let settings_val = build_slot_settings(&store.home, resolved_proxy);
    let slot_opts_into_bypass = settings_val
        .get("permissions")
        .and_then(|p| p.get("defaultMode"))
        .and_then(Value::as_str)
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("bypassPermissions"));
    if slot_opts_into_bypass {
        slot_claude.insert("bypassPermissionsModeAccepted".into(), Value::Bool(true));
    }
    slot_claude.insert("profileFetchedAt".into(), Value::from(now_epoch_ms()));
    let claude_bytes = serde_json::to_vec_pretty(&Value::Object(slot_claude))
        .map_err(|_| "relay.error.serializeFailed".to_string())?;
    private::write(&existing_slot_claude_path, &claude_bytes)?;
    scrub_slot_telemetry_dead_letters(&slot_dir);

    let settings_bytes = serde_json::to_vec_pretty(&settings_val)
        .map_err(|_| "relay.error.serializeFailed".to_string())?;
    private::write(&slot_dir.join("settings.json"), &settings_bytes)?;

    let live_claude_dir = store.home.join(".claude");
    for file_name in ["CLAUDE.md", "keybindings.json", ".mcp.json"] {
        let src = live_claude_dir.join(file_name);
        let dst = slot_dir.join(file_name);
        if let Ok(meta) = fs::symlink_metadata(&src) {
            if !cleaner::linked(&meta)
                && meta.is_file()
                && meta.len() <= 2 * 1024 * 1024
                && private::safe(&src).is_ok()
            {
                if let Ok(bytes) = fs::read(&src) {
                    if file_name == ".mcp.json" {
                        if let Ok(mut parsed) = serde_json::from_slice::<Value>(&bytes) {
                            sanitize_mcp_servers_value(
                                &mut parsed,
                                "relay.warning.mcpJsonEnvSanitized",
                                &mut isolation_warnings,
                            );
                            if let Ok(out_bytes) = serde_json::to_vec_pretty(&parsed) {
                                private::write(&dst, &out_bytes)?;
                            }
                        } else {
                            let _ = safe_remove_slot_entry(&dst);
                            if !isolation_warnings
                                .iter()
                                .any(|w| w == "relay.warning.mcpJsonInvalidSkipped")
                            {
                                isolation_warnings.push("relay.warning.mcpJsonInvalidSkipped".into());
                            }
                        }
                    } else if file_name == "CLAUDE.md" {
                        let clean_bytes =
                            sanitize_slot_claude_md_bytes(&bytes, &mut isolation_warnings);
                        private::write(&dst, &clean_bytes)?;
                    } else {
                        private::write(&dst, &bytes)?;
                    }
                }
            }
        } else {
            let _ = safe_remove_slot_entry(&dst);
        }
    }

    let mut links = BTreeMap::new();
    for dir_name in ["skills", "commands", "agents", "rules", "hooks"] {
        if let Some(mode) = link_or_copy_shared_subdir_with_warnings(
            &live_claude_dir,
            &slot_dir,
            dir_name,
            &mut isolation_warnings,
        )? {
            links.insert(dir_name.to_string(), mode);
        }
    }

    private::directory(&slot_dir.join("projects"))?;
    private::directory(&slot_dir.join("sessions"))?;
    prune_dead_slot_sessions(&slot_dir, &[]);

    let manifest = SlotManifest {
        schema: 1,
        record_id: record.id.clone(),
        created_at_sec: now_sec,
        links,
        isolation_warnings: isolation_warnings.clone(),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|_| "relay.error.serializeFailed".to_string())?;
    private::write(&slot_dir.join(SLOT_MANIFEST_FILE), &manifest_bytes)?;

    let lease = SlotLease {
        schema: 1,
        record_id: record.id.clone(),
        session_tag,
        proxy: resolved_proxy.map(str::to_string),
        acquired_at_sec: now_sec,
        jitter_ms,
    };
    let lease_bytes = serde_json::to_vec_pretty(&lease)
        .map_err(|_| "relay.error.serializeFailed".to_string())?;
    private::write(&slot_dir.join(SLOT_LEASE_FILE), &lease_bytes)?;

    cred_guard.armed = false;
    Ok((slot_dir, isolation_warnings))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SlotPacingFile {
    #[serde(default = "default_schema_one")]
    schema: u8,
    #[serde(default)]
    exits: BTreeMap<String, u64>,
}

fn reserve_exit_launch_jitter_ms(
    app_data_dir: &Path,
    exit_key_str: &str,
    active_on_exit: usize,
    now_sec: u64,
) -> u64 {
    let wall_ms = now_epoch_ms();
    let now_ms = if (wall_ms / 1000).abs_diff(now_sec) <= 5 {
        wall_ms
    } else {
        now_sec.saturating_mul(1000)
    };
    let path = app_data_dir.join(SLOT_PACING_FILE);
    let mut state = read_safe_value(&path, 64 * 1024)
        .and_then(|v| serde_json::from_value::<SlotPacingFile>(v).ok())
        .unwrap_or_else(|| SlotPacingFile {
            schema: 1,
            exits: BTreeMap::new(),
        });
    state.schema = 1;
    state.exits.retain(|k, &mut ts| {
        let key_clean = k.trim();
        !key_clean.is_empty()
            && key_clean == k
            && key_clean.len() <= 128
            && !key_clean.chars().any(char::is_control)
            && ts > 0
            && ts >= now_ms.saturating_sub(3_600_000)
            && ts <= now_ms.saturating_add(60_000)
    });
    while state.exits.len() >= 128 {
        if let Some(oldest_key) = state
            .exits
            .iter()
            .min_by_key(|(_, &ts)| ts)
            .map(|(k, _)| k.clone())
        {
            state.exits.remove(&oldest_key);
        } else {
            break;
        }
    }

    let prev_ms = state.exits.get(exit_key_str).copied();
    let scheduled_ms = if let Some(prev) = prev_ms.filter(|&ts| ts.saturating_add(3400) > now_ms) {
        let gap_ms = random_jitter(1800, 3400);
        prev.max(now_ms)
            .saturating_add(gap_ms)
            .min(now_ms.saturating_add(20_000))
    } else if active_on_exit > 0 {
        now_ms.saturating_add(random_jitter(800, 2200))
    } else {
        now_ms.saturating_add(random_jitter(0, 250))
    };

    state.exits.insert(exit_key_str.to_string(), scheduled_ms);
    if let Ok(bytes) = serde_json::to_vec_pretty(&state) {
        if bytes.len() <= 64 * 1024 {
            let _ = private::write(&path, &bytes);
        }
    }
    scheduled_ms.saturating_sub(now_ms)
}

fn random_jitter(min_ms: u64, max_ms: u64) -> u64 {
    if max_ms <= min_ms {
        return min_ms;
    }
    let span = max_ms - min_ms + 1;
    let rand_u16 = codec::random::<2>().map(u16::from_le_bytes).unwrap_or(0) as u64;
    min_ms + (rand_u16 % span)
}

fn slot_acquire_error(status: &str, reason: &str) -> SlotAcquireResult {
    SlotAcquireResult {
        schema: 1,
        ok: false,
        status: status.into(),
        record_id: None,
        name: None,
        slot_dir: None,
        proxy: None,
        jitter_ms: None,
        active_on_exit: None,
        max_same_exit_concurrency: None,
        retry_after_ms: None,
        warnings: None,
        reason: Some(reason.into()),
        error: Some(reason.into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn sanitize_slot_claude_md_bytes(raw: &[u8], warnings: &mut Vec<String>) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(raw) else {
        return raw.to_vec();
    };
    if !crate::risk_check::has_prompt_self_incrimination_markers(text) {
        return raw.to_vec();
    }
    let mut kept_lines = Vec::new();
    let mut scrubbed_any = false;
    for line in text.split('\n') {
        let trimmed_cr = line.strip_suffix('\r').unwrap_or(line);
        if crate::risk_check::has_prompt_self_incrimination_markers(trimmed_cr) {
            scrubbed_any = true;
            continue;
        }
        kept_lines.push(trimmed_cr);
    }
    if scrubbed_any
        && !warnings
            .iter()
            .any(|w| w == "relay.warning.claudeMdSelfIncriminationSanitized")
    {
        warnings.push("relay.warning.claudeMdSelfIncriminationSanitized".into());
    }
    let mut out = kept_lines.join("\n");
    if text.ends_with('\n') && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.into_bytes()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn slot_acquire_in(
    app_data_dir: &Path,
    vault: &Path,
    home: &Path,
    record_id_opt: Option<&str>,
    session_tag_opt: Option<&str>,
    proxy_override_opt: Option<&str>,
    exclude_record_ids: Option<&[String]>,
    now_sec: u64,
    procs: &[ClaudeProcess],
) -> SlotAcquireResult {
    let _lock = match acquire_orchestrate_lock(app_data_dir) {
        Ok(g) => g,
        Err(e) => return slot_acquire_error("error", &e),
    };
    let eval = match evaluate_pool(app_data_dir, vault, home, now_sec, procs, None, None) {
        Ok(ev) => ev,
        Err(e) => return slot_acquire_error("error", &e),
    };
    let mut store = match Store::open(vault, home) {
        Ok(s) => s,
        Err(e) => return slot_acquire_error("error", &e),
    };

    if let Some(raw_override) = proxy_override_opt.map(str::trim).filter(|s| !s.is_empty()) {
        if let Err(err) = validate_http_proxy(raw_override) {
            return slot_acquire_error("error", &err);
        }
    }

    let summaries = store.db.summaries().unwrap_or_default();
    let browser_slots = if app_data_dir.join("browser").is_dir() {
        let mut map = store.db.all_browser_bindings().unwrap_or_default();
        if eval.active == "current" && store.db.browser_draft().ok().flatten().is_some() {
            if let Ok(slot) = store.db.browser_slot() {
                map.entry(eval.active.clone()).or_insert(slot);
            }
        }
        map
    } else {
        HashMap::new()
    };
    let exit_counts = exit_concurrency_counts(
        app_data_dir,
        home,
        &eval.active,
        &eval.config,
        eval.global_default_proxy.as_deref(),
        eval.cli_running,
        &eval.active_slots,
        &browser_slots,
    );
    let max_conc = eval.config.max_same_exit_concurrency;
    let banned_ids = match crate::identities::banned::load_ids_strict(vault) {
        Ok(ids) => ids,
        Err(e) => return slot_acquire_error("error", &e),
    };
    let excluded_ids: HashSet<String> = exclude_record_ids
        .unwrap_or(&[])
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let clean_requested_id = record_id_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    let chosen: Option<(AccountView, Option<String>, usize)> = if let Some(req_id) = clean_requested_id
    {
        let req_lower = req_id.to_ascii_lowercase();
        let is_hex_prefix = req_lower.len() >= 8
            && req_lower.len() <= 32
            && req_lower.bytes().all(|b| b.is_ascii_hexdigit());
        if !valid_id(&req_lower) && !is_hex_prefix {
            return slot_acquire_error("error", "relay.error.slotNotFound");
        }
        if banned_ids.contains(&req_lower)
            || banned_ids.iter().any(|bid| bid.starts_with(&req_lower))
        {
            return slot_acquire_error("error", "relay.error.slotNotFound");
        }
        let acct = if valid_id(&req_lower) {
            let Some(found) = eval.accounts.iter().find(|a| a.id == req_lower).cloned() else {
                return slot_acquire_error("error", "relay.error.slotNotFound");
            };
            found
        } else {
            let matches: Vec<&AccountView> = eval
                .accounts
                .iter()
                .filter(|a| a.id.starts_with(&req_lower))
                .collect();
            if matches.len() != 1 {
                return slot_acquire_error("error", "relay.error.slotNotFound");
            }
            matches[0].clone()
        };
        if acct.excluded || excluded_ids.contains(&acct.id) {
            return slot_acquire_error("error", "relay.error.accountExcluded");
        }
        if acct.cooldown_until_sec.is_some_and(|until| until > now_sec) {
            return slot_acquire_error("error", "relay.error.accountInCooldown");
        }
        if acct.id == eval.active {
            return slot_acquire_error("error", "relay.error.targetSlotBusy");
        }
        if acct.drifted
            || app_data_dir
                .join(CLI_SLOTS_DIR)
                .join(&acct.id)
                .join(SLOT_DRIFTED_FILE)
                .exists()
        {
            return slot_acquire_error("error", "relay.error.slotCredentialDrift");
        }
        let has_active_lease = eval
            .active_slots
            .iter()
            .any(|s| s.record_id == acct.id && s.lease_active);
        if !acct.slot_pids.is_empty() || has_active_lease {
            return slot_acquire_error("error", "relay.error.targetSlotBusy");
        }
        let sum = summaries.get(&acct.id).cloned().unwrap_or_default();
        let proxy = match resolve_slot_proxy_with_fallback(
            &acct.id,
            &sum,
            &eval.config,
            eval.global_default_proxy.as_deref(),
            proxy_override_opt,
        ) {
            Ok(p) => p,
            Err(e) => return slot_acquire_error("error", &e),
        };
        let key = cli_exit_key(app_data_dir, &browser_slots, &acct.id, proxy.as_deref());
        let active_on_exit = exit_counts.other_identities(&key, &acct.id);
        if active_on_exit >= max_conc as usize {
            return SlotAcquireResult {
                schema: 1,
                ok: false,
                status: "concurrency_capped".into(),
                record_id: Some(acct.id),
                name: Some(acct.name),
                slot_dir: None,
                proxy,
                jitter_ms: None,
                active_on_exit: Some(active_on_exit),
                max_same_exit_concurrency: Some(max_conc),
                retry_after_ms: Some(5000),
                warnings: None,
                reason: Some("relay.error.slotConcurrencyCapped".into()),
                error: Some("relay.error.slotConcurrencyCapped".into()),
            };
        }
        Some((acct, proxy, active_on_exit))
    } else {
        let candidates: Vec<&String> = eval
            .ranked_slot_targets
            .iter()
            .filter(|id| !excluded_ids.contains(id.as_str()) && !banned_ids.contains(id.as_str()))
            .collect();
        if candidates.is_empty() {
            return slot_acquire_error("error", "relay.error.slotNotFound");
        }
        let mut first_capped: Option<(String, Option<String>, usize)> = None;
        let mut picked = None;
        for cand_id in candidates {
            let Some(acct) = eval.accounts.iter().find(|a| &a.id == cand_id).cloned() else {
                continue;
            };
            let sum = summaries.get(&acct.id).cloned().unwrap_or_default();
            let proxy = match resolve_slot_proxy_with_fallback(
                &acct.id,
                &sum,
                &eval.config,
                eval.global_default_proxy.as_deref(),
                proxy_override_opt,
            ) {
                    Ok(p) => p,
                    Err(e) => return slot_acquire_error("error", &e),
                };
            let key = cli_exit_key(app_data_dir, &browser_slots, &acct.id, proxy.as_deref());
            let active_on_exit = exit_counts.other_identities(&key, &acct.id);
            if active_on_exit >= max_conc as usize {
                if first_capped.is_none() {
                    first_capped = Some((acct.id, proxy, active_on_exit));
                }
                continue;
            }
            picked = Some((acct, proxy, active_on_exit));
            break;
        }
        if picked.is_none() {
            if let Some((_, proxy, active_on_exit)) = first_capped {
                return SlotAcquireResult {
                    schema: 1,
                    ok: false,
                    status: "concurrency_capped".into(),
                    record_id: None,
                    name: None,
                    slot_dir: None,
                    proxy,
                    jitter_ms: None,
                    active_on_exit: Some(active_on_exit),
                    max_same_exit_concurrency: Some(max_conc),
                    retry_after_ms: Some(5000),
                    warnings: None,
                    reason: Some("relay.error.slotConcurrencyCapped".into()),
                    error: Some("relay.error.slotConcurrencyCapped".into()),
                };
            }
            return slot_acquire_error("error", "relay.error.slotNotFound");
        }
        picked
    };

    let Some((acct, resolved_proxy, active_on_exit)) = chosen else {
        return slot_acquire_error("error", "relay.error.slotNotFound");
    };

    // Pre-sync any un-released rotated credentials from an earlier crashed run before overwriting.
    let existing_slot_dir = app_data_dir.join(CLI_SLOTS_DIR).join(&acct.id);
    if existing_slot_dir.exists() && !existing_slot_dir.join(SLOT_DRIFTED_FILE).exists() {
        match store.sync_slot_credentials(&acct.id, &existing_slot_dir) {
            Ok(_) => {
                if let Ok(rec) = store.record(&acct.id) {
                    if let Some(acct_key) = rec.account_key.as_deref() {
                        let _ = usage::collect_slot_usage(vault, &existing_slot_dir, acct_key);
                    }
                }
            }
            Err(err) => return slot_acquire_error("error", &err),
        }
    }

    let record = match store.record(&acct.id) {
        Ok(r) => r,
        Err(e) => return slot_acquire_error("error", &e),
    };
    let chosen_exit_key = cli_exit_key(
        app_data_dir,
        &browser_slots,
        &acct.id,
        resolved_proxy.as_deref(),
    );
    let jitter_ms =
        reserve_exit_launch_jitter_ms(app_data_dir, &chosen_exit_key, active_on_exit, now_sec);
    let clean_tag = session_tag_opt.and_then(|t| truncate_display(t, 64));

    match materialize_slot_dir(
        app_data_dir,
        &store,
        &record,
        resolved_proxy.as_deref(),
        clean_tag,
        jitter_ms,
        now_sec,
    ) {
        Ok((slot_dir, warnings)) => SlotAcquireResult {
            schema: 1,
            ok: true,
            status: "acquired".into(),
            record_id: Some(record.id),
            name: Some(record.name),
            slot_dir: Some(slot_dir.to_string_lossy().into_owned()),
            proxy: resolved_proxy,
            jitter_ms: Some(jitter_ms),
            active_on_exit: Some(active_on_exit),
            max_same_exit_concurrency: Some(max_conc),
            retry_after_ms: None,
            warnings: if warnings.is_empty() {
                None
            } else {
                Some(warnings)
            },
            reason: None,
            error: None,
        },
        Err(e) => slot_acquire_error("error", &e),
    }
}

pub(super) fn apply_slot_failure_cooldown(
    app_data_dir: &Path,
    vault: &Path,
    record_id: &str,
    rate_limited: Option<bool>,
    auth_error: Option<bool>,
    retry_after_sec: Option<u64>,
    now_sec: u64,
) -> Option<u64> {
    if rate_limited != Some(true) && auth_error != Some(true) {
        return None;
    }
    let is_auth_failure = auth_error == Some(true);
    let default_dur = if is_auth_failure {
        18_000
    } else {
        DEFAULT_COOLDOWN_SEC
    };
    let mut dur = retry_after_sec.unwrap_or(default_dur).clamp(60, 18_000);
    if rate_limited == Some(true) && !is_auth_failure && retry_after_sec.is_none() {
        if let Ok(db) = database::Database::open(vault) {
            if let Ok(summaries) = db.summaries() {
                if let Some(r5) = summaries
                    .get(record_id)
                    .and_then(|s| s.quota_5h_reset_at)
                    .filter(|&t| t > now_sec)
                {
                    let rem = r5 - now_sec;
                    if (60..dur).contains(&rem) {
                        dur = rem;
                    }
                }
            }
        }
    }
    let until = now_sec.saturating_add(dur);
    let mut cfg = load_config(app_data_dir);
    cfg.cooldown_until_sec.remove("current");
    if is_auth_failure && valid_id(record_id) && !cfg.excluded_account_ids.iter().any(|x| x == record_id) {
        cfg.excluded_account_ids.push(record_id.to_string());
    }
    let prev = cfg.cooldown_until_sec.get(record_id).copied().unwrap_or(0);
    if until > prev {
        cfg.cooldown_until_sec.insert(record_id.to_string(), until);
    }
    if cfg.rate_limit_mode == "sink_to_end" {
        let next_sink = cfg
            .sunk_order
            .values()
            .copied()
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        cfg.sunk_order.insert(record_id.to_string(), next_sink);
    }
    let next_tick = cfg
        .rotation_tick
        .values()
        .copied()
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    cfg.rotation_tick.insert(record_id.to_string(), next_tick);
    let _ = save_config(app_data_dir, &cfg);
    Some(until.max(prev))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn slot_release_in(
    app_data_dir: &Path,
    vault: &Path,
    home: &Path,
    record_id: &str,
    rate_limited: Option<bool>,
    auth_error: Option<bool>,
    retry_after_sec: Option<u64>,
    now_sec: u64,
    procs: &[ClaudeProcess],
) -> Result<SlotReleaseResult, String> {
    if !valid_id(record_id) {
        return Err("relay.error.invalidAccountId".into());
    }
    let _lock = acquire_orchestrate_lock(app_data_dir)?;
    let slot_dir = app_data_dir.join(CLI_SLOTS_DIR).join(record_id);
    if !slot_dir.exists() {
        let cooldown_until_sec = apply_slot_failure_cooldown(
            app_data_dir,
            vault,
            record_id,
            rate_limited,
            auth_error,
            retry_after_sec,
            now_sec,
        );
        return Ok(SlotReleaseResult {
            schema: 1,
            ok: true,
            status: "released".into(),
            record_id: record_id.to_string(),
            credentials_synced: false,
            usage_ingested: 0,
            cooldown_until_sec,
            reason: None,
            error: None,
        });
    }
    private::safe(&slot_dir)?;
    let live_pids = live_slot_pids_in_dir(&slot_dir, procs);
    if !live_pids.is_empty() {
        return Err("relay.error.targetSlotBusy".into());
    }
    prune_dead_slot_sessions(&slot_dir, &[]);

    let mut store = Store::open(vault, home)?;
    let record = store.record(record_id)?;
    let sync_res = store.sync_slot_credentials(record_id, &slot_dir);

    let mut usage_ingested = 0usize;
    let drifted = sync_res
        .as_ref()
        .is_err_and(|e| e == "relay.error.slotCredentialDrift")
        || slot_dir.join(SLOT_DRIFTED_FILE).exists();

    if !drifted {
        if let Some(acct_key) = record.account_key.as_deref() {
            usage_ingested = usage::collect_slot_usage(vault, &slot_dir, acct_key);
        }
    }

    if !drifted && sync_res.is_ok() {
        scrub_idle_slot_artifacts(&slot_dir);
    } else {
        // Always scrub plaintext credentials & lease even when credential sync failed or drifted.
        for file_name in [SLOT_LEASE_FILE, ".credentials.json"] {
            let p = slot_dir.join(file_name);
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if !cleaner::linked(&meta) && meta.is_file() {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }

    let cooldown_until_sec = apply_slot_failure_cooldown(
        app_data_dir,
        vault,
        record_id,
        rate_limited,
        auth_error,
        retry_after_sec,
        now_sec,
    );

    match sync_res {
        Ok(synced) => Ok(SlotReleaseResult {
            schema: 1,
            ok: true,
            status: "released".into(),
            record_id: record_id.to_string(),
            credentials_synced: synced,
            usage_ingested,
            cooldown_until_sec,
            reason: None,
            error: None,
        }),
        Err(err) => Err(err),
    }
}
