// [INPUT]: SQLite 目录、用户策略、白名单源、已验收归档代次、认证加密与平台凭据桥。
// [OUTPUT]: 有界主密钥读取、封禁归档账号 CLI 切入硬拦截与删卡孤儿清理、切号前纯后台守护进程优雅挂起（自动落盘 `adopt.json` 并保活脱离 Shell）、先暂存后切换、`empty`/`delete("current")` 隔离设备 ID 预置与 `save_current` 碰撞保护、按可选工作区/会话范围捕获交接检查点、`settings.local.json` 优先与 `proxy_baseline` 全局默认只读投影（`effective_global_proxy` / `effective_global_proxy_with_db` / `resolve_active_cli_http_proxy_in`）、统一 `sync_active_settings_proxy`（覆盖 `save_current`/同号快路径/`policy.settings==false`/`recover`/`recover_clean` 并剥离顶层点分代理键与写入完整 RFC1918/`.local` `NO_PROXY`）、养号转正自动承接绑定浏览器代理并写入 `slot_proxies`、删卡联动清理 `smart_relay_v1.json` 残留、当前活跃正式账号 `apply_active_slot_proxy` 安全对齐、切号/退登/恢复期接入 `sanitize_desktop_residue_for_switch` 清理桌面残留、提交前 `verify_switch_isolation` 默认严格隔离校验阻断回滚（可经 `strictSlotIsolation:false` 退回告警）、子代理隔离槽位忙锁/租约拒绝与轮换凭据单调回灌、单/双重故障干净恢复与真实阶段进度。
// [POS]: 身份的文件事务；SQLite 与文件系统由恢复日志与切换前目录快照协调，优先自动自愈回滚，极端中断保底零丢数据。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{
    archive::{walk, Stage},
    codec,
    database::{Database, Record},
    private, Policy,
};

const PROXY_BASELINE_STATE_KEY: &str = "proxy_baseline";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct ProxyBaselineSnapshot {
    #[serde(default)]
    settings_env: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    settings_local_env: Option<serde_json::Map<String, serde_json::Value>>,
    applied_slot_id: String,
    applied_proxy: String,
}

impl ProxyBaselineSnapshot {
    fn is_valid(&self) -> bool {
        super::orchestrator::config::normalize_proxy_to_http(&self.applied_proxy).is_some()
    }
    fn effective_global_proxy(&self) -> Option<serde_json::Map<String, serde_json::Value>> {
        self.settings_local_env
            .clone()
            .filter(|m| !m.is_empty())
            .or_else(|| self.settings_env.clone().filter(|m| !m.is_empty()))
    }
    fn effective_global_http_proxy(&self) -> Option<String> {
        self.settings_local_env
            .as_ref()
            .and_then(extract_http_proxy_from_env_map)
            .or_else(|| {
                self.settings_env
                    .as_ref()
                    .and_then(extract_http_proxy_from_env_map)
            })
    }
}

pub(super) fn extract_http_proxy_from_env_map(
    env: &serde_json::Map<String, serde_json::Value>,
) -> Option<String> {
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        if let Some(raw) = env.get(key).and_then(serde_json::Value::as_str) {
            if let Some(norm) = super::orchestrator::config::normalize_proxy_to_http(raw) {
                return Some(norm);
            }
        }
    }
    None
}

fn parse_proxy_baseline_raw(raw: &str) -> Option<ProxyBaselineSnapshot> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str::<ProxyBaselineSnapshot>(trimmed)
        .ok()
        .filter(ProxyBaselineSnapshot::is_valid)
}

pub(crate) fn parse_proxy_baseline_http(raw: &str) -> Option<Option<String>> {
    let snap = parse_proxy_baseline_raw(raw)?;
    Some(snap.effective_global_http_proxy())
}

pub(crate) fn read_proxy_baseline_http_from_db(db: &Database) -> Option<Option<String>> {
    let raw = db.get(PROXY_BASELINE_STATE_KEY).ok().flatten()?;
    let snap = parse_proxy_baseline_raw(&raw)?;
    Some(snap.effective_global_http_proxy())
}

pub(crate) fn read_proxy_baseline_http_from_vault(vault: &Path) -> Option<Option<String>> {
    let db_path = vault.join("identities.sqlite");
    let meta = fs::symlink_metadata(&db_path).ok()?;
    if crate::cleaner::linked(&meta) || !meta.is_file() || private::safe(&db_path).is_err() {
        return None;
    }
    let conn = rusqlite::Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(100));
    let raw: String = conn
        .query_row(
            "SELECT value FROM state WHERE key=?1",
            [PROXY_BASELINE_STATE_KEY],
            |row| row.get(0),
        )
        .ok()?;
    let snap = parse_proxy_baseline_raw(&raw)?;
    Some(snap.effective_global_http_proxy())
}

pub(crate) const FULL_SAFE_NO_PROXY: &str =
    "localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";

fn is_dotted_proxy_or_no_proxy_key(key: &str) -> bool {
    let lower = key.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "env.http_proxy"
            | "env.https_proxy"
            | "env.all_proxy"
            | "env.grpc_proxy"
            | "env.no_proxy"
    )
}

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

/// Parses a single lowercased `NO_PROXY` token into `(clean_host, has_port)`,
/// supporting `[::1]`, `[::1]:port`, bare IPv6 `::1`, `host:port`, and leading `.` / `*.`.
pub(crate) fn parse_no_proxy_host_token(token_lower: &str) -> Option<(&str, bool)> {
    let (host_part, has_port) = if let Some(rest) = token_lower.strip_prefix('[') {
        let (h, tail) = rest.split_once(']')?;
        (h, tail.starts_with(':'))
    } else if token_lower.matches(':').count() >= 2 {
        (token_lower, false)
    } else {
        match token_lower.split_once(':') {
            Some((h, _)) => (h, true),
            None => (token_lower, false),
        }
    };
    let clean = host_part
        .trim_start_matches("*.")
        .trim_start_matches('.')
        .trim_end_matches('.');
    (!clean.is_empty()).then_some((clean, has_port))
}

pub(crate) fn is_protected_no_proxy_host(clean: &str) -> bool {
    !clean.is_empty()
        && PROTECTED_NO_PROXY_DOMAINS.iter().any(|p| {
            clean == *p
                || clean.ends_with(&format!(".{p}"))
                || p.ends_with(&format!(".{clean}"))
        })
}

fn merge_full_safe_no_proxy(existing: Option<&str>) -> String {
    let mut tokens: Vec<String> = FULL_SAFE_NO_PROXY
        .split(',')
        .map(str::to_string)
        .collect();
    if let Some(raw) = existing {
        for part in raw.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() || trimmed == "*" {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            let Some((clean, _)) = parse_no_proxy_host_token(&lower) else {
                continue;
            };
            if is_protected_no_proxy_host(clean) {
                continue;
            }
            if !tokens.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
                tokens.push(trimmed.to_string());
            }
        }
    }
    tokens.join(",")
}

fn has_full_safe_no_proxy(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let parts: Vec<String> = trimmed
        .split(',')
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.iter().any(|p| p == "*") {
        return false;
    }
    for tok in &parts {
        let Some((clean, _)) = parse_no_proxy_host_token(tok) else {
            return false;
        };
        if is_protected_no_proxy_host(clean) {
            return false;
        }
    }
    FULL_SAFE_NO_PROXY
        .split(',')
        .all(|req| parts.iter().any(|p| p == req))
}

pub(crate) fn effective_global_proxy_with_db(db: &Database, home: &Path) -> Option<String> {
    if let Some(baseline_http) = read_proxy_baseline_http_from_db(db) {
        return baseline_http;
    }
    super::orchestrator::config::read_claude_dir_http_proxy(&home.join(".claude"))
}

pub(crate) fn effective_global_proxy(vault: &Path, home: &Path) -> Option<String> {
    if let Some(baseline_http) = read_proxy_baseline_http_from_vault(vault) {
        return baseline_http;
    }
    super::orchestrator::config::read_claude_dir_http_proxy(&home.join(".claude"))
}

pub(crate) fn resolve_active_cli_http_proxy_in(vault: &Path, home: &Path) -> Option<String> {
    if let (Ok(db), Some(app_dir)) = (Database::open(vault), vault.parent()) {
        let active_id = super::catalog::current_id(vault, home, &db)
            .ok()
            .flatten()
            .or_else(|| db.get("active").ok().flatten())
            .filter(|id| super::valid_id(id));
        if let Some(ref id) = active_id {
            let relay_cfg = super::orchestrator::config::load_config(app_dir);
            if let Some(slot_http) = relay_cfg
                .slot_proxies
                .get(id)
                .and_then(|raw| super::orchestrator::config::normalize_proxy_to_http(raw))
            {
                return Some(slot_http);
            }
        }
    }
    super::orchestrator::config::read_claude_dir_http_proxy(&home.join(".claude"))
        .or_else(|| effective_global_proxy(vault, home))
}
use crate::{
    cleaner::identity::{self, Source},
    native,
    progress::Reporter,
};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;
pub struct Store {
    pub(super) vault: PathBuf,
    pub(super) home: PathBuf,
    pub(super) key: Zeroizing<Vec<u8>>,
    pub(super) db: Database,
    pub(super) suppress_browser_draft: bool,
    pub(crate) last_handoff: Option<(PathBuf, PathBuf)>,
    process_check: std::cell::Cell<std::time::Instant>,
    #[cfg(test)]
    pub(super) fail_before_clear: bool,
    #[cfg(test)]
    pub(super) fail_after_clear: bool,
    #[cfg(test)]
    pub(super) test_live_pids: Vec<i32>,
}
pub(super) fn problem(_: impl std::fmt::Display) -> String {
    "身份归档读写或验证失败；请保留暂存文件并重试。".into()
}
impl Store {
    pub fn open(vault: &Path, home: &Path) -> Result<Self, String> {
        let db = Database::open(vault)?;
        let key_path = vault.join("key.bin");
        if !key_path.exists() {
            if !db.records()?.is_empty()
                || fs::read_dir(vault).map_err(problem)?.any(|e| {
                    e.ok()
                        .is_some_and(|e| e.path().extension().is_some_and(|x| x == "baga"))
                })
            {
                return Err("身份密钥缺失；不能创建新密钥覆盖已有身份。".into());
            }
            private::write(&key_path, &codec::random::<32>()?)?;
        }
        private::protect(&key_path)?;
        let mut key = Zeroizing::new(Vec::with_capacity(33));
        fs::File::open(&key_path)
            .map_err(problem)?
            .take(33)
            .read_to_end(&mut key)
            .map_err(problem)?;
        if key.len() != 32 {
            return Err("身份密钥无效。".into());
        }
        for entry in fs::read_dir(vault).map_err(problem)? {
            let p = entry.map_err(problem)?.path();
            if p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.strip_prefix(".stage-").is_some_and(super::valid_id))
            {
                let stale = fs::symlink_metadata(&p)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
                    .is_some_and(|age| age.as_secs() >= 120);
                if stale {
                    private::safe(&p)?;
                    crate::cleaner::file_io::remove_dir_all_retry(&p).map_err(problem)?;
                }
            }
        }
        let records = db.records()?;
        for entry in fs::read_dir(vault).map_err(problem)? {
            let path = entry.map_err(problem)?.path();
            if let Some(id) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix(".trash-"))
                .filter(|s| super::valid_id(s))
            {
                private::safe(&path)?;
                if let Some(record) = records.iter().find(|r| r.id == id) {
                    if !super::catalog::archive_name(&record.archive) {
                        return Err("身份归档编号无效。".into());
                    }
                    let original = vault.join(&record.archive);
                    if !original.exists() {
                        crate::cleaner::file_io::rename_retry(&path, &original).map_err(problem)?;
                    }
                } else {
                    crate::cleaner::file_io::remove_file_retry(&path).map_err(problem)?;
                }
            }
        }
        let store = Self {
            vault: vault.into(),
            home: home.into(),
            key,
            db,
            suppress_browser_draft: false,
            last_handoff: None,
            process_check: std::cell::Cell::new(std::time::Instant::now()),
            #[cfg(test)]
            fail_before_clear: false,
            #[cfg(test)]
            fail_after_clear: false,
            #[cfg(test)]
            test_live_pids: Vec::new(),
        };
        if store.db.get("recovery")?.is_none() {
            store.index_legacy()?;
            store.db.remove_empty()?;
            store.collect_generations()?;
        }
        Ok(store)
    }
    pub(crate) fn live_account_key(&self) -> Option<String> {
        super::catalog::live_key(&self.home, &self.key)
            .ok()
            .flatten()
    }
    pub(super) fn stopped(&self) -> Result<(), String> {
        #[cfg(test)]
        if identity::root().ok().as_ref() != Some(&self.home) {
            return Ok(());
        }
        self.process_check.set(std::time::Instant::now());
        identity::ensure_stopped_in(self.vault.parent())
    }
    fn slot_live_pids(&self, slot_dir: &Path) -> Vec<i32> {
        #[cfg_attr(not(test), allow(unused_mut))]
        let mut procs = identity::running_processes();
        #[cfg(test)]
        for &pid in &self.test_live_pids {
            if !procs.iter().any(|p| p.pid == pid) {
                procs.push(crate::cleaner::ClaudeProcess {
                    pid,
                    name: "claude.exe".into(),
                    executable: String::new(),
                    #[cfg(windows)]
                    created: 0,
                    #[cfg(windows)]
                    parent_pid: 0,
                    #[cfg(windows)]
                    role: crate::cleaner::ClaudeProcessRole::InteractiveCli,
                    #[cfg(windows)]
                    child_shells: Vec::new(),
                    #[cfg(windows)]
                    ancestors: Vec::new(),
                });
            }
        }
        super::orchestrator::live_slot_pids_in_dir(slot_dir, &procs)
    }
    fn wait_for_slot_oauth_locks(slot_dir: &Path) -> Result<(), String> {
        let mut lock_candidates = vec![
            slot_dir.join(".oauth_refresh.lock"),
            slot_dir.join(".oauth_refresh.lock.owner"),
            slot_dir.join(".storage-write.lock"),
            slot_dir.join(".claude.json.lock"),
        ];
        if let (Some(parent), Some(name)) = (
            slot_dir.parent(),
            slot_dir.file_name().and_then(|s| s.to_str()),
        ) {
            lock_candidates.push(parent.join(format!("{name}.lock")));
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        loop {
            let mut active_lock = false;
            for lock_path in &lock_candidates {
                let Ok(meta) = fs::symlink_metadata(lock_path) else {
                    continue;
                };
                if crate::cleaner::linked(&meta) {
                    continue;
                }
                let seen_mtime = meta.modified().ok();
                let stale = seen_mtime
                    .and_then(|m| std::time::SystemTime::now().duration_since(m).ok())
                    .is_some_and(|age| age.as_secs() >= 60);
                if stale {
                    if fs::symlink_metadata(lock_path)
                        .and_then(|m| m.modified())
                        .ok()
                        == seen_mtime
                    {
                        if meta.is_dir() {
                            let _ = crate::cleaner::file_io::remove_dir_all_retry(lock_path);
                        } else {
                            let _ = fs::remove_file(lock_path);
                        }
                    }
                } else {
                    active_lock = true;
                }
            }
            if !active_lock {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err("relay.error.targetSlotBusy".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    fn oauth_expires_at(obj: &serde_json::Map<String, serde_json::Value>) -> Option<i64> {
        let exp = obj.get("claudeAiOauth")?.get("expiresAt")?;
        exp.as_i64()
            .or_else(|| exp.as_u64().and_then(|u| i64::try_from(u).ok()))
            .or_else(|| {
                exp.as_f64()
                    .filter(|f| f.is_finite() && *f > 0.0)
                    .map(|f| f as i64)
            })
            .filter(|&v| v > 0)
    }
    pub(crate) fn sync_slot_credentials(
        &mut self,
        record_id: &str,
        slot_dir: &Path,
    ) -> Result<bool, String> {
        if self.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        let record = self.record(record_id)?;
        let slot_meta = match fs::symlink_metadata(slot_dir) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(_) => return Err("relay.error.slotNotFound".into()),
        };
        if crate::cleaner::linked(&slot_meta) || !slot_meta.is_dir() {
            return Err("身份路径包含链接或特殊文件。".into());
        }
        if let Some(parent) = slot_dir.parent() {
            private::parents(parent)?;
        }
        private::safe(slot_dir)?;
        if !self.slot_live_pids(slot_dir).is_empty() {
            return Err("relay.error.targetSlotBusy".into());
        }
        Self::wait_for_slot_oauth_locks(slot_dir)?;
        let drifted_marker = slot_dir.join(".slot-drifted");
        if drifted_marker.exists() {
            return Err("relay.error.slotCredentialDrift".into());
        }
        let slot_claude = slot_dir.join(".claude.json");
        if slot_claude.exists() {
            private::safe(&slot_claude)?;
            let slot_key = super::catalog::file_key(&slot_claude, &self.key)?;
            if record.account_key.is_none() || slot_key.is_none() || slot_key != record.account_key
            {
                let _ = private::write(&drifted_marker, b"1");
                return Err("relay.error.slotCredentialDrift".into());
            }
        }
        let slot_creds_path = slot_dir.join(".credentials.json");
        let cred_meta = match fs::symlink_metadata(&slot_creds_path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(err) => return Err(problem(err)),
        };
        private::safe(&slot_creds_path)?;
        if crate::cleaner::linked(&cred_meta)
            || !cred_meta.is_file()
            || cred_meta.len() > 1024 * 1024
        {
            return Err("身份凭据格式不受支持，未修改凭据。".into());
        }
        let slot_mtime_ms = cred_meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis().min(u64::MAX as u128) as u64)
            .unwrap_or(0);
        let slot_cred_bytes =
            Zeroizing::new(fs::read(&slot_creds_path).map_err(problem)?);
        let slot_cred_val: serde_json::Value =
            serde_json::from_slice(&slot_cred_bytes).map_err(|_| "身份凭据格式不受支持，未修改凭据。")?;
        let slot_cred_obj = slot_cred_val
            .as_object()
            .ok_or("身份凭据格式不受支持，未修改凭据。")?;

        let mut stage = self.load(&record)?;
        let cred_keys = identity::base_credential_keys();
        let target_cred_path = self.home.join(".claude/.credentials.json");
        let mut changed = false;

        if let Some(idx) = stage
            .manifest
            .sources
            .iter()
            .position(|s| s.path == target_cred_path)
        {
            let stage_cred_path = stage.path.join(format!("data/{idx}"));
            let mut stage_val: serde_json::Value = if stage_cred_path.exists() {
                private::safe(&stage_cred_path)?;
                let raw = Zeroizing::new(fs::read(&stage_cred_path).map_err(problem)?);
                serde_json::from_slice(&raw).map_err(problem)?
            } else {
                serde_json::json!({})
            };
            let stage_obj = stage_val
                .as_object_mut()
                .ok_or("身份凭据格式不受支持，未修改凭据。")?;
            let slot_oauth_exp = Self::oauth_expires_at(slot_cred_obj);
            let stage_oauth_exp = Self::oauth_expires_at(stage_obj);
            for key in cred_keys {
                if let Some(new_val) = slot_cred_obj.get(*key) {
                    if stage_obj.get(*key) == Some(new_val) {
                        continue;
                    }
                    if *key == "claudeAiOauth" {
                        let newer_oauth = match (slot_oauth_exp, stage_oauth_exp) {
                            (Some(s_exp), Some(a_exp)) => s_exp > a_exp,
                            (None, Some(_)) => false,
                            (Some(_), None) => true,
                            (None, None) => slot_mtime_ms >= record.saved_at,
                        };
                        if !newer_oauth {
                            continue;
                        }
                    }
                    stage_obj.insert((*key).to_string(), new_val.clone());
                    changed = true;
                }
            }
            if changed {
                let encoded =
                    Zeroizing::new(serde_json::to_vec(&stage_val).map_err(problem)?);
                private::write(&stage_cred_path, &encoded)?;
            }
        } else {
            let mut extracted = serde_json::Map::new();
            for key in cred_keys {
                if let Some(val) = slot_cred_obj.get(*key) {
                    extracted.insert((*key).to_string(), val.clone());
                }
            }
            if !extracted.is_empty() {
                let idx = stage.manifest.sources.len();
                let stage_cred_path = stage.path.join(format!("data/{idx}"));
                let encoded = Zeroizing::new(
                    serde_json::to_vec(&serde_json::Value::Object(extracted)).map_err(problem)?,
                );
                private::write(&stage_cred_path, &encoded)?;
                let mut keys = Vec::new();
                for k in cred_keys {
                    keys.push((*k).to_string());
                }
                stage.manifest.sources.push(Source {
                    path: target_cred_path,
                    category: "account".into(),
                    keys,
                });
                stage
                    .manifest
                    .fingerprints
                    .push(identity::fingerprint(&slot_creds_path)?);
                changed = true;
            }
        }

        if !changed {
            return Ok(false);
        }
        let (updated_record, reloaded_stage) = self.repack_stage(&stage, &record)?;
        self.db.remember(&updated_record)?;
        if record.archive != updated_record.archive {
            self.remove_unreferenced_archive_now(&record.archive);
        }
        self.persist_stage_summary(&record.id, &reloaded_stage, None);
        let _ = self.collect_generations();
        Ok(true)
    }
    fn persist_stage_summary(&self, id: &str, stage: &Stage, fallback_proxy: Option<String>) {
        let sum = super::profile::summarize_stage_with_ledger(stage, &self.vault);
        self.persist_live_summary(id, sum, fallback_proxy);
    }
    fn persist_live_summary(
        &self,
        id: &str,
        mut sum: super::profile::Summary,
        fallback_proxy: Option<String>,
    ) {
        if sum.proxy.is_none() {
            sum.proxy = fallback_proxy.or_else(|| {
                self.db
                    .summaries()
                    .ok()
                    .and_then(|m| m.get(id).and_then(|prev| prev.proxy.clone()))
            });
        }
        let _ = self.db.set_summary(id, &sum);
    }
    fn stopped_for_rollback(&self) -> Result<(), String> {
        for attempt in 0..4 {
            match self.stopped() {
                Ok(()) => return Ok(()),
                Err(_) if attempt < 3 => {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    pub(super) fn during_io(&self) -> Result<(), String> {
        if self.process_check.get().elapsed() >= std::time::Duration::from_millis(250) {
            self.stopped()?;
        }
        Ok(())
    }
    pub(super) fn snapshot_keys(&self) -> Result<Vec<serde_json::Value>, String> {
        #[cfg(test)]
        if identity::root().ok().as_ref() != Some(&self.home) {
            return Ok(Vec::new());
        }
        native::identity_snapshot()
    }
    fn keys(
        &self,
        items: &[serde_json::Value],
        restore: bool,
        policy: &Policy,
    ) -> Result<(), String> {
        #[cfg(test)]
        if identity::root().ok().as_ref() != Some(&self.home) {
            return Ok(());
        }
        let transformed = if restore {
            super::credentials::restore(items, &native::identity_snapshot()?, policy)?
        } else {
            super::credentials::clear(items, policy)?
        };
        native::identity_keys(&transformed, restore)
    }
    #[cfg(test)]
    pub(super) fn records(&self) -> Vec<Record> {
        self.db.records().unwrap()
    }
    pub(super) fn record(&self, id: &str) -> Result<Record, String> {
        if !super::valid_id(id) {
            return Err("身份编号无效。".into());
        }
        self.db
            .records()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or("身份不存在。".into())
    }
    pub(super) fn selected(stage: &Stage, policy: &Policy) -> Vec<(usize, Source)> {
        Self::selected_manifest(&stage.manifest, policy)
    }
    pub(super) fn selected_manifest(
        manifest: &super::archive::Manifest,
        policy: &Policy,
    ) -> Vec<(usize, Source)> {
        manifest
            .sources
            .iter()
            .enumerate()
            .filter_map(|(n, s)| {
                if s.keys.is_empty() && s.category != "settings" && policy.keeps(&s.category) {
                    return None;
                }
                let mut s = identity::writable_source(&manifest.home, s)?;
                if s.keys.is_empty() && s.category == "settings" && policy.settings {
                    s.keys = crate::cleaner::identity::SETTINGS_IDENTITY_KEYS
                        .iter()
                        .map(|k| (*k).into())
                        .collect();
                }
                if s.path == manifest.home.join(".claude.json") && policy.settings {
                    s.keys.retain(|k| {
                        crate::cleaner::identity::account_key(k)
                            || k == "mcpServers"
                            || k == "projects"
                            || k == "githubRepoPaths"
                    });
                }
                if policy.mcp {
                    s.keys.retain(|k| {
                        ![
                            "mcpServers",
                            "mcpOAuth",
                            "mcpOAuthClientConfig",
                            "mcpXaaIdp",
                            "mcpXaaIdpConfig",
                        ]
                        .contains(&k.as_str())
                    });
                }
                if policy.plugins {
                    s.keys.retain(|k| k != "pluginSecrets");
                }
                if policy.projects {
                    s.keys.retain(|k| k != "projects" && k != "githubRepoPaths");
                }
                if !manifest.sources[n].keys.is_empty() && s.keys.is_empty() {
                    return None;
                }
                Some((n, s))
            })
            .collect()
    }
    pub(super) fn clear(
        &self,
        sources: &[(usize, Source)],
        reporter: &Reporter,
        phase: &str,
    ) -> Result<(), String> {
        self.clear_inner(sources, reporter, phase, true)
    }
    fn clear_for_rollback(
        &self,
        sources: &[(usize, Source)],
        reporter: &Reporter,
    ) -> Result<(), String> {
        self.clear_inner(sources, reporter, "rollback", false)
    }
    fn job_dir_has_live_adopt(home: &Path, job_dir: &Path) -> bool {
        super::profile::job_dir_has_live_adopt(home, job_dir)
    }
    fn jobs_dir_has_live_adopt(home: &Path, jobs_path: &Path) -> bool {
        let Ok(meta) = fs::symlink_metadata(jobs_path) else {
            return false;
        };
        if crate::cleaner::linked(&meta) || !meta.is_dir() {
            return false;
        }
        let Ok(entries) = fs::read_dir(jobs_path) else {
            return false;
        };
        entries
            .flatten()
            .any(|entry| Self::job_dir_has_live_adopt(home, &entry.path()))
    }
    fn clear_jobs_preserving_live_adopt(home: &Path, jobs_path: &Path) -> Result<(), String> {
        let entries = fs::read_dir(jobs_path).map_err(problem)?;
        for entry in entries {
            let entry = entry.map_err(problem)?;
            let path = entry.path();
            if Self::job_dir_has_live_adopt(home, &path) {
                continue;
            }
            private::safe(&path)?;
            let meta = fs::symlink_metadata(&path).map_err(problem)?;
            if meta.is_dir() {
                crate::cleaner::file_io::remove_dir_all_retry(&path).map_err(problem)?;
            } else {
                crate::cleaner::file_io::remove_file_retry(&path).map_err(problem)?;
            }
        }
        Ok(())
    }
    fn preserved_project_paths_for_live_adopt(home: &Path) -> Vec<PathBuf> {
        let Ok(projects_canon) = dunce::canonicalize(home.join(".claude/projects")) else {
            return Vec::new();
        };
        super::profile::live_adopt_referenced_paths(home)
            .into_iter()
            .filter(|p| p.starts_with(&projects_canon))
            .collect()
    }
    fn clear_projects_preserving_paths(dir: &Path, preserved: &[PathBuf]) -> Result<(), String> {
        let entries = fs::read_dir(dir).map_err(problem)?;
        for entry in entries {
            let entry = entry.map_err(problem)?;
            let path = entry.path();
            private::safe(&path)?;
            let meta = fs::symlink_metadata(&path).map_err(problem)?;
            let Ok(canon) = dunce::canonicalize(&path) else {
                continue;
            };
            if preserved.iter().any(|p| p == &canon) {
                continue;
            }
            if meta.is_dir() {
                if preserved.iter().any(|p| p.starts_with(&canon)) {
                    Self::clear_projects_preserving_paths(&path, preserved)?;
                } else {
                    crate::cleaner::file_io::remove_dir_all_retry(&path).map_err(problem)?;
                }
            } else {
                crate::cleaner::file_io::remove_file_retry(&path).map_err(problem)?;
            }
        }
        Ok(())
    }
    fn clear_inner(
        &self,
        sources: &[(usize, Source)],
        reporter: &Reporter,
        phase: &str,
        strict_process_check: bool,
    ) -> Result<(), String> {
        if strict_process_check {
            self.stopped()?;
        }
        let preserved_project_paths = if sources
            .iter()
            .any(|(_, s)| s.keys.is_empty() && s.path == self.home.join(".claude/projects"))
        {
            Self::preserved_project_paths_for_live_adopt(&self.home)
        } else {
            Vec::new()
        };
        reporter.log(
            phase,
            "running",
            "正在清除所选工作区文件。",
            0,
            Some(sources.len()),
        );
        for (index, (_, source)) in sources.iter().enumerate() {
            if strict_process_check {
                self.during_io()?;
            }
            if !identity::allowed(&self.home, source) {
                return Err("身份路径超出允许范围。".into());
            }
            match crate::cleaner::file_io::retry_io(|| fs::symlink_metadata(&source.path)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(problem(error)),
                Ok(_) => {
                    private::parents(source.path.parent().unwrap())?;
                    private::safe(&source.path)?;
                    if !source.keys.is_empty() {
                        identity::apply_config_with_lock_clear(
                            source,
                            &serde_json::json!({}),
                            false,
                        )?;
                    } else if source.path.is_dir() {
                        if source.path == self.home.join(".claude/jobs")
                            && Self::jobs_dir_has_live_adopt(&self.home, &source.path)
                        {
                            Self::clear_jobs_preserving_live_adopt(&self.home, &source.path)?;
                        } else if source.path == self.home.join(".claude/projects")
                            && !preserved_project_paths.is_empty()
                        {
                            Self::clear_projects_preserving_paths(
                                &source.path,
                                &preserved_project_paths,
                            )?;
                        } else {
                            crate::cleaner::file_io::remove_dir_all_retry(&source.path)
                                .map_err(problem)?;
                        }
                    } else {
                        crate::cleaner::file_io::remove_file_retry(&source.path)
                            .map_err(problem)?;
                    }
                }
            }
            reporter.log(
                phase,
                "running",
                "已清除工作区文件。",
                index + 1,
                Some(sources.len()),
            );
        }
        reporter.log(
            phase,
            "ok",
            "所选工作区文件已清除。",
            sources.len(),
            Some(sources.len()),
        );
        Ok(())
    }
    fn read_live_settings_proxy_env(
        settings_path: &Path,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        const ACTIVE_PROXY_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
        ];
        const ALL_PROXY_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "NO_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
            "no_proxy",
        ];
        let meta = fs::symlink_metadata(settings_path).ok()?;
        if crate::cleaner::linked(&meta)
            || !meta.is_file()
            || meta.len() > 2 * 1024 * 1024
            || private::safe(settings_path).is_err()
        {
            return None;
        }
        let bytes = fs::read(settings_path).ok()?;
        let val: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        let obj = val.as_object()?;
        let env_obj = obj.get("env").and_then(serde_json::Value::as_object);
        let mut preserved = serde_json::Map::new();
        let mut has_active_proxy = false;
        for key in ALL_PROXY_KEYS {
            let raw = env_obj
                .and_then(|e| e.get(*key))
                .or_else(|| obj.get(&format!("env.{key}")))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.chars().any(char::is_control));
            if let Some(v) = raw {
                if ACTIVE_PROXY_KEYS.contains(key) {
                    if super::orchestrator::config::normalize_proxy_to_http(v).is_some() {
                        has_active_proxy = true;
                        preserved.insert((*key).to_string(), serde_json::Value::String(v.into()));
                    }
                } else {
                    preserved.insert((*key).to_string(), serde_json::Value::String(v.into()));
                }
            }
        }
        has_active_proxy.then_some(preserved)
    }
    pub(super) fn read_live_proxy_env_from_home(
        &self,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        Self::read_live_settings_proxy_env(&self.home.join(".claude/settings.local.json"))
            .or_else(|| Self::read_live_settings_proxy_env(&self.home.join(".claude/settings.json")))
    }
    fn read_proxy_baseline(&self) -> Option<ProxyBaselineSnapshot> {
        let raw = self.db.get(PROXY_BASELINE_STATE_KEY).ok().flatten()?;
        parse_proxy_baseline_raw(&raw)
    }
    fn read_bound_browser_http_proxy(&self, identity_id: &str) -> Option<String> {
        let app_dir = self.vault.parent()?;
        let slot = self.db.browser_for(identity_id).ok().flatten()?;
        let raw = crate::browser::read_slot_proxy(&app_dir.join("browser"), &slot)?;
        super::orchestrator::config::normalize_proxy_to_http(&raw)
    }
    fn inherit_warming_browser_proxy_into_slot_proxies(&self, id: &str) {
        if !super::valid_id(id) {
            return;
        }
        let Some(app_dir) = self.vault.parent() else {
            return;
        };
        let Some(http_proxy) = self.read_bound_browser_http_proxy(id) else {
            return;
        };
        let mut relay_cfg = super::orchestrator::config::load_config(app_dir);
        if relay_cfg.slot_proxies.contains_key(id) {
            return;
        }
        relay_cfg.slot_proxies.insert(id.to_string(), http_proxy);
        let _ = super::orchestrator::config::save_config(app_dir, &relay_cfg);
    }
    fn save_proxy_baseline(
        &self,
        snapshot: Option<&ProxyBaselineSnapshot>,
    ) -> Result<(), String> {
        match snapshot {
            Some(snap) => {
                let encoded = serde_json::to_string(snap).map_err(problem)?;
                self.db.set_state(PROXY_BASELINE_STATE_KEY, &encoded)
            }
            None => self.db.set_state(PROXY_BASELINE_STATE_KEY, ""),
        }
    }
    fn restore_settings_proxy_env_baseline(
        &self,
        settings_path: &Path,
        baseline_env: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<(), String> {
        const ALIGN_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
        ];
        let Ok(meta) = fs::symlink_metadata(settings_path) else {
            return Ok(());
        };
        if crate::cleaner::linked(&meta)
            || !meta.is_file()
            || meta.len() > 2 * 1024 * 1024
        {
            return Err("设置文件路径异常。".into());
        }
        private::safe(settings_path)?;
        let bytes = crate::cleaner::file_io::read_bytes_retry(settings_path).map_err(problem)?;
        let mut root_val: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "设置文件不是有效 JSON。".to_string())?;
        let Some(root_obj) = root_val.as_object_mut() else {
            return Err("设置文件不是 JSON 对象。".into());
        };
        for k in ALIGN_KEYS {
            root_obj.remove(&format!("env.{k}"));
        }
        if let Some(env_map) = root_obj.get_mut("env").and_then(serde_json::Value::as_object_mut) {
            for k in ALIGN_KEYS {
                env_map.remove(*k);
            }
        }
        if let Some(baseline) = baseline_env.filter(|m| !m.is_empty()) {
            let env_entry = root_obj
                .entry("env")
                .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
            if !env_entry.is_object() {
                *env_entry = serde_json::Value::Object(serde_json::Map::new());
            }
            if let Some(env_map) = env_entry.as_object_mut() {
                for (k, v) in baseline {
                    if ALIGN_KEYS.contains(&k.as_str()) {
                        env_map.insert(k.clone(), v.clone());
                    } else {
                        env_map.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
            }
        }
        let text = serde_json::to_string_pretty(&root_val).map_err(problem)?;
        let payload = format!("{text}\n");
        crate::cleaner::file_io::atomic_write(settings_path, payload.as_bytes(), 0o600)
            .map_err(problem)?;
        Ok(())
    }
    fn restore_missing_settings_proxy_env(
        &self,
        settings_path: &Path,
        preserved: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<(), String> {
        if preserved.is_empty() || Self::read_live_settings_proxy_env(settings_path).is_some() {
            return Ok(());
        }
        let parent = settings_path.parent().ok_or("设置路径无效。")?;
        private::parents(parent)?;
        let mut root_val = if let Ok(meta) = fs::symlink_metadata(settings_path) {
            if crate::cleaner::linked(&meta)
                || !meta.is_file()
                || meta.len() > 2 * 1024 * 1024
            {
                return Err("设置文件路径异常。".into());
            }
            private::safe(settings_path)?;
            let bytes = crate::cleaner::file_io::read_bytes_retry(settings_path).map_err(problem)?;
            let val: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|_| "设置文件不是有效 JSON。".to_string())?;
            if !val.is_object() {
                return Err("设置文件不是 JSON 对象。".into());
            }
            val
        } else {
            private::directory(parent)?;
            serde_json::json!({})
        };
        let root_obj = root_val.as_object_mut().ok_or("设置文件不是 JSON 对象。")?;
        let env_entry = root_obj
            .entry("env")
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if !env_entry.is_object() {
            *env_entry = serde_json::Value::Object(serde_json::Map::new());
        }
        if let Some(env_map) = env_entry.as_object_mut() {
            for (k, v) in preserved {
                env_map.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        let text = serde_json::to_string_pretty(&root_val).map_err(problem)?;
        let payload = format!("{text}\n");
        if fs::symlink_metadata(settings_path).is_ok() {
            crate::cleaner::file_io::atomic_write(settings_path, payload.as_bytes(), 0o600)
                .map_err(problem)?;
        } else {
            private::write(settings_path, payload.as_bytes())?;
        }
        Ok(())
    }
    fn align_settings_proxy_env(
        &self,
        settings_path: &Path,
        proxy_url: &str,
    ) -> Result<(), String> {
        const ALIGN_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
        ];
        let parent = settings_path.parent().ok_or("设置路径无效。")?;
        private::parents(parent)?;
        let existed = fs::symlink_metadata(settings_path).is_ok();
        let mut root_val = if existed {
            let meta = fs::symlink_metadata(settings_path).map_err(problem)?;
            if crate::cleaner::linked(&meta)
                || !meta.is_file()
                || meta.len() > 2 * 1024 * 1024
            {
                return Err("设置文件路径异常。".into());
            }
            private::safe(settings_path)?;
            let bytes = crate::cleaner::file_io::read_bytes_retry(settings_path).map_err(problem)?;
            let val: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|_| "设置文件不是有效 JSON。".to_string())?;
            if !val.is_object() {
                return Err("设置文件不是 JSON 对象。".into());
            }
            val
        } else {
            private::directory(parent)?;
            serde_json::json!({})
        };
        let root_obj = root_val.as_object_mut().ok_or("设置文件不是 JSON 对象。")?;
        let dotted_keys: Vec<String> = root_obj
            .keys()
            .filter(|k| is_dotted_proxy_or_no_proxy_key(k))
            .cloned()
            .collect();
        for dk in dotted_keys {
            root_obj.remove(&dk);
        }
        let env_entry = root_obj
            .entry("env")
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if !env_entry.is_object() {
            *env_entry = serde_json::Value::Object(serde_json::Map::new());
        }
        if let Some(env_map) = env_entry.as_object_mut() {
            let existing_no_proxy_joined = {
                let vals: Vec<&str> = env_map
                    .iter()
                    .filter(|(k, _)| k.eq_ignore_ascii_case("no_proxy"))
                    .filter_map(|(_, v)| v.as_str())
                    .collect();
                vals.join(",")
            };
            let stale_keys: Vec<String> = env_map
                .keys()
                .filter(|k| {
                    ALIGN_KEYS.iter().any(|ak| k.eq_ignore_ascii_case(ak))
                        || k.eq_ignore_ascii_case("no_proxy")
                })
                .cloned()
                .collect();
            for sk in stale_keys {
                env_map.remove(&sk);
            }
            for k in ALIGN_KEYS {
                env_map.insert((*k).into(), serde_json::Value::String(proxy_url.into()));
            }
            let existing_opt = if existing_no_proxy_joined.is_empty() {
                None
            } else {
                Some(existing_no_proxy_joined.as_str())
            };
            let merged_no_proxy = merge_full_safe_no_proxy(existing_opt);
            env_map.insert(
                "NO_PROXY".into(),
                serde_json::Value::String(merged_no_proxy.clone()),
            );
            env_map.insert("no_proxy".into(), serde_json::Value::String(merged_no_proxy));
        }
        let text = serde_json::to_string_pretty(&root_val).map_err(problem)?;
        let payload = format!("{text}\n");
        if existed {
            crate::cleaner::file_io::atomic_write(settings_path, payload.as_bytes(), 0o600)
                .map_err(problem)?;
        } else {
            private::write(settings_path, payload.as_bytes())?;
        }
        Ok(())
    }
    fn settings_has_proxy_env_keys(settings_path: &Path) -> bool {
        const PROXY_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
        ];
        let Ok(meta) = fs::symlink_metadata(settings_path) else {
            return false;
        };
        if crate::cleaner::linked(&meta)
            || !meta.is_file()
            || meta.len() > 2 * 1024 * 1024
            || private::safe(settings_path).is_err()
        {
            return false;
        }
        let Ok(bytes) = crate::cleaner::file_io::read_bytes_retry(settings_path) else {
            return false;
        };
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return false;
        };
        let Some(obj) = val.as_object() else {
            return false;
        };
        let env_obj = obj.get("env").and_then(serde_json::Value::as_object);
        env_obj.is_some_and(|e| {
            e.keys().any(|k| {
                PROXY_KEYS.iter().any(|pk| k.eq_ignore_ascii_case(pk))
                    || k.eq_ignore_ascii_case("no_proxy")
            })
        }) || obj.keys().any(|k| is_dotted_proxy_or_no_proxy_key(k))
    }
    fn settings_proxy_aligned(settings_path: &Path, expected_proxy: &str) -> bool {
        const ALIGN_KEYS: &[&str] = &[
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "GRPC_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "grpc_proxy",
        ];
        let Ok(meta) = fs::symlink_metadata(settings_path) else {
            return false;
        };
        if crate::cleaner::linked(&meta)
            || !meta.is_file()
            || meta.len() > 2 * 1024 * 1024
            || private::safe(settings_path).is_err()
        {
            return false;
        }
        let Ok(bytes) = crate::cleaner::file_io::read_bytes_retry(settings_path) else {
            return false;
        };
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return false;
        };
        let Some(env_obj) = val.get("env").and_then(serde_json::Value::as_object) else {
            return false;
        };
        ALIGN_KEYS
            .iter()
            .all(|k| env_obj.get(*k).and_then(serde_json::Value::as_str) == Some(expected_proxy))
    }
    fn settings_proxy_fully_hardened(settings_path: &Path, expected_proxy: &str) -> bool {
        if !Self::settings_proxy_aligned(settings_path, expected_proxy) {
            return false;
        }
        let Ok(bytes) = crate::cleaner::file_io::read_bytes_retry(settings_path) else {
            return false;
        };
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return false;
        };
        let Some(obj) = val.as_object() else {
            return false;
        };
        if obj.keys().any(|k| is_dotted_proxy_or_no_proxy_key(k)) {
            return false;
        }
        let Some(env_obj) = obj.get("env").and_then(serde_json::Value::as_object) else {
            return false;
        };
        let has_noncanonical_case_key = env_obj.keys().any(|k| {
            let is_proxy_or_np = [
                "http_proxy",
                "https_proxy",
                "all_proxy",
                "grpc_proxy",
                "no_proxy",
            ]
            .iter()
            .any(|base| k.eq_ignore_ascii_case(base));
            is_proxy_or_np
                && !matches!(
                    k.as_str(),
                    "HTTP_PROXY"
                        | "HTTPS_PROXY"
                        | "ALL_PROXY"
                        | "GRPC_PROXY"
                        | "NO_PROXY"
                        | "http_proxy"
                        | "https_proxy"
                        | "all_proxy"
                        | "grpc_proxy"
                        | "no_proxy"
                )
        });
        if has_noncanonical_case_key {
            return false;
        }
        let np_upper = env_obj
            .get("NO_PROXY")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let np_lower = env_obj
            .get("no_proxy")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        has_full_safe_no_proxy(np_upper) && has_full_safe_no_proxy(np_lower)
    }
    fn prospective_empty_device_id(&self) -> Result<(String, Option<String>), String> {
        if let Some(promo_id) = self
            .db
            .get("browser.promotion")?
            .filter(|id| super::valid_id(id))
        {
            return Ok((promo_id, None));
        }
        if self.db.get("browser.enabled")?.as_deref() == Some("1") {
            let prev = self.db.get("browser.previous")?;
            if let Some(next_slot) = self
                .db
                .get("browser.next")?
                .filter(|s| super::valid_id(s) && prev.as_deref() != Some(s.as_str()))
            {
                let occupied = self.db.records()?.iter().any(|r| r.id == next_slot);
                if !occupied {
                    return Ok((next_slot, None));
                }
            }
        }
        let fresh = super::new_id()?;
        Ok((fresh.clone(), Some(fresh)))
    }
    fn live_claude_user_id(&self) -> Option<String> {
        let claude_json = self.home.join(".claude.json");
        let meta = fs::symlink_metadata(&claude_json).ok()?;
        if crate::cleaner::linked(&meta)
            || !meta.is_file()
            || meta.len() > 8 * 1024 * 1024
            || private::safe(&claude_json).is_err()
        {
            return None;
        }
        let bytes = crate::cleaner::file_io::read_bytes_retry(&claude_json).ok()?;
        let val: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        val.get("userID")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    }
    fn stamp_isolated_device_identity(&self, record_id: &str) -> Result<(), String> {
        if !super::valid_id(record_id) {
            return Ok(());
        }
        let claude_json = self.home.join(".claude.json");
        let meta = match fs::symlink_metadata(&claude_json) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err("身份配置无法读取。".into()),
        };
        if crate::cleaner::linked(&meta) || !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
            return Ok(());
        }
        private::parents(&self.home)?;
        private::safe(&claude_json)?;
        let bytes = crate::cleaner::file_io::read_bytes_retry(&claude_json).map_err(problem)?;
        let mut value: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "身份配置不是有效 JSON。")?;
        let Some(obj) = value.as_object_mut() else {
            return Ok(());
        };
        let expected_uid = super::orchestrator::derive_slot_user_id(&self.key, record_id);
        let expected_anon = super::orchestrator::derive_slot_anonymous_id(&self.key, record_id);
        let expected_mid = super::orchestrator::derive_slot_machine_id(&self.key, record_id);
        let expected_fst =
            super::orchestrator::derive_slot_first_start_time(&self.key, record_id);
        let mut changed = false;
        for (key, next_val) in [
            ("userID", Some(expected_uid)),
            ("anonymousId", Some(expected_anon)),
            ("machineID", Some(expected_mid)),
            ("firstStartTime", expected_fst),
        ] {
            if let Some(v) = next_val {
                if obj.get(key).and_then(serde_json::Value::as_str) != Some(v.as_str()) {
                    obj.insert(key.into(), serde_json::Value::String(v));
                    changed = true;
                }
            }
        }
        if changed {
            let text =
                serde_json::to_string_pretty(&value).map_err(|_| "身份配置无法更新设备标识。")?;
            crate::cleaner::file_io::atomic_write(
                &claude_json,
                format!("{text}\n").as_bytes(),
                0o600,
            )
            .map_err(|_| "身份配置无法更新设备标识。")?;
        }
        Ok(())
    }
    fn read_strict_slot_isolation(app_dir: &Path) -> bool {
        let path = app_dir.join("smart_relay_v1.json");
        let Ok(meta) = fs::symlink_metadata(&path) else {
            return true;
        };
        if crate::cleaner::linked(&meta) || !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
            return true;
        }
        let Ok(bytes) = crate::cleaner::file_io::read_bytes_retry(&path) else {
            return true;
        };
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return true;
        };
        val.get("strictSlotIsolation")
            .or_else(|| val.get("strict_slot_isolation"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }
    fn verify_switch_isolation(
        &self,
        target: &str,
        _policy: &Policy,
        settings_path: &Path,
        incoming_slot_proxy: Option<&str>,
    ) -> Result<Option<&'static str>, String> {
        let cred_path = self.home.join(".claude/.credentials.json");
        if let Ok(meta) = fs::symlink_metadata(&cred_path) {
            if !crate::cleaner::linked(&meta) && meta.is_file() {
                let valid_json = crate::cleaner::file_io::read_bytes_retry(&cred_path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .is_some_and(|v| v.is_object());
                if !valid_json {
                    return Ok(Some("切换后本地凭据校验失败，请重新登录。"));
                }
            }
        }
        if target != "empty" {
            if let Ok(target_rec) = self.record(target) {
                let expected_key = target_rec
                    .account_key
                    .as_deref()
                    .filter(|k| !k.is_empty());
                let actual_key = super::catalog::live_key(&self.home, &self.key)?;
                if expected_key.is_some() && actual_key.as_deref() != expected_key {
                    return Ok(Some("切换后身份键与目标账号不一致，请检查。"));
                }
            }
            if super::valid_id(target) {
                let cj_path = self.home.join(".claude.json");
                if let Ok(meta) = fs::symlink_metadata(&cj_path) {
                    if !crate::cleaner::linked(&meta)
                        && meta.is_file()
                        && meta.len() <= 8 * 1024 * 1024
                    {
                        let expected_uid =
                            super::orchestrator::derive_slot_user_id(&self.key, target);
                        let expected_mid =
                            super::orchestrator::derive_slot_machine_id(&self.key, target);
                        let expected_anon =
                            super::orchestrator::derive_slot_anonymous_id(&self.key, target);
                        let expected_fst =
                            super::orchestrator::derive_slot_first_start_time(&self.key, target);
                        let stamped_ok = crate::cleaner::file_io::read_bytes_retry(&cj_path)
                            .ok()
                            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                            .is_some_and(|v| {
                                v.get("userID").and_then(|x| x.as_str())
                                    == Some(expected_uid.as_str())
                                    && v.get("machineID").and_then(|x| x.as_str())
                                        == Some(expected_mid.as_str())
                                    && v.get("anonymousId").and_then(|x| x.as_str())
                                        == Some(expected_anon.as_str())
                                    && expected_fst.as_deref().is_none_or(|fst| {
                                        v.get("firstStartTime").and_then(|x| x.as_str())
                                            == Some(fst)
                                    })
                            });
                        if !stamped_ok {
                            return Ok(Some("切换后隔离设备标识未正确写入，请检查。"));
                        }
                    }
                }
                let expected_proxy = incoming_slot_proxy.map(str::to_string).or_else(|| {
                    self.vault.parent().and_then(|app_dir| {
                        let relay_cfg = super::orchestrator::config::load_config(app_dir);
                        relay_cfg.slot_proxies.get(target).and_then(|raw| {
                            super::orchestrator::config::normalize_proxy_to_http(raw)
                        })
                    })
                });
                if let Some(expected_proxy) = expected_proxy {
                    let local_settings_path = self.home.join(".claude/settings.local.json");
                    let main_ok =
                        Self::settings_proxy_fully_hardened(settings_path, &expected_proxy);
                    let local_ok = !Self::settings_has_proxy_env_keys(&local_settings_path)
                        || Self::settings_proxy_fully_hardened(
                            &local_settings_path,
                            &expected_proxy,
                        );
                    if !main_ok || !local_ok {
                        return Ok(Some("代理出口对齐未完全成功，请检查设置。"));
                    }
                }
            }
        } else if let Some(expected_proxy) = incoming_slot_proxy {
            let local_settings_path = self.home.join(".claude/settings.local.json");
            let main_ok = Self::settings_proxy_fully_hardened(settings_path, expected_proxy);
            let local_ok = !Self::settings_has_proxy_env_keys(&local_settings_path)
                || Self::settings_proxy_fully_hardened(&local_settings_path, expected_proxy);
            if !main_ok || !local_ok {
                return Ok(Some("代理出口对齐未完全成功，请检查设置。"));
            }
        }
        Ok(None)
    }
    fn restore(
        &self,
        stage: &Stage,
        sources: &[(usize, Source)],
        policy: &Policy,
        reporter: &Reporter,
        phase: &str,
        allow_overwrite: bool,
    ) -> Result<(), String> {
        if phase != "rollback" {
            self.stopped()?;
        }
        let settings_path = self.home.join(".claude/settings.json");
        let preserved_proxy = if phase != "rollback" {
            if let Some(base) = self.read_proxy_baseline() {
                base.effective_global_proxy()
            } else {
                self.read_live_proxy_env_from_home()
            }
        } else {
            None
        };
        let preserved_project_paths = if sources
            .iter()
            .any(|(_, s)| s.keys.is_empty() && s.path == self.home.join(".claude/projects"))
        {
            Self::preserved_project_paths_for_live_adopt(&self.home)
        } else {
            Vec::new()
        };
        reporter.log(
            phase,
            "running",
            "正在恢复身份文件。",
            0,
            Some(sources.len()),
        );
        for (index, (n, source)) in sources.iter().enumerate() {
            if phase != "rollback" {
                self.during_io()?;
            }
            if !identity::allowed(&self.home, source) {
                return Err("身份路径超出允许范围。".into());
            }
            private::parents(source.path.parent().unwrap())?;
            if fs::symlink_metadata(&source.path).is_ok() {
                private::safe(&source.path)?;
            }
            let data = stage.path.join(format!("data/{n}"));
            if !source.keys.is_empty() {
                let bytes = crate::cleaner::file_io::read_bytes_retry(&data).map_err(problem)?;
                let saved = if stage.manifest.sources[*n].keys.is_empty() {
                    identity::extract(source, std::str::from_utf8(&bytes).map_err(problem)?)?
                } else {
                    serde_json::from_slice(&bytes).map_err(problem)?
                };
                identity::apply_config_with_lock_clear(source, &saved, false)?;
            } else {
                let preserve_live_adopt = source.path == self.home.join(".claude/jobs")
                    && Self::jobs_dir_has_live_adopt(&self.home, &source.path);
                let preserve_live_projects = source.path == self.home.join(".claude/projects")
                    && !preserved_project_paths.is_empty();
                if fs::symlink_metadata(&source.path).is_ok()
                    && !preserve_live_adopt
                    && !preserve_live_projects
                {
                    if allow_overwrite {
                        private::safe(&source.path)?;
                        if source.path.is_dir() {
                            crate::cleaner::file_io::remove_dir_all_retry(&source.path)
                                .map_err(problem)?;
                        } else {
                            crate::cleaner::file_io::remove_file_retry(&source.path)
                                .map_err(problem)?;
                        }
                    } else {
                        return Err("身份恢复位置已有数据；请使用恢复操作。".into());
                    }
                }
                if data.is_dir() {
                    let is_cache = source.category == "cache";
                    walk(&data, &data, &mut |path, relative, directory| {
                        if phase != "rollback" {
                            self.during_io()?;
                        }
                        let target = source.path.join(relative);
                        if directory {
                            private::directory(&target)
                        } else {
                            if preserve_live_adopt {
                                if let Some(first_comp) = relative.components().next() {
                                    if Self::job_dir_has_live_adopt(
                                        &self.home,
                                        &source.path.join(first_comp.as_os_str()),
                                    ) {
                                        return Ok(());
                                    }
                                }
                                if fs::symlink_metadata(&target).is_ok() && !allow_overwrite {
                                    return Ok(());
                                }
                            }
                            if preserve_live_projects
                                && fs::symlink_metadata(&target).is_ok()
                                && dunce::canonicalize(&target)
                                    .ok()
                                    .is_some_and(|c| preserved_project_paths.contains(&c))
                            {
                                return Ok(());
                            }
                            private::directory(target.parent().unwrap())?;
                            if (allow_overwrite || preserve_live_projects)
                                && fs::symlink_metadata(&target).is_ok()
                            {
                                private::safe(&target)?;
                                crate::cleaner::file_io::remove_file_retry(&target)
                                    .map_err(problem)?;
                            }
                            let mut dest = private::create(&target)?;
                            let mut input =
                                crate::cleaner::file_io::open_read_retry(path).map_err(problem)?;
                            io::copy(&mut input, &mut dest).map_err(problem)?;
                            if !is_cache {
                                dest.sync_all().map_err(problem)?;
                            }
                            Ok(())
                        }
                    })?;
                } else {
                    private::directory(source.path.parent().unwrap())?;
                    let mut output = private::create(&source.path)?;
                    let mut input =
                        crate::cleaner::file_io::open_read_retry(&data).map_err(problem)?;
                    io::copy(&mut input, &mut output).map_err(problem)?;
                    if source.category != "cache" {
                        output.sync_all().map_err(problem)?;
                    }
                }
            }
            reporter.log(
                phase,
                "running",
                "已恢复身份文件。",
                index + 1,
                Some(sources.len()),
            );
        }
        if let Some(ref preserved) = preserved_proxy {
            let _ = self.restore_missing_settings_proxy_env(&settings_path, preserved);
        }
        self.merge_kept_history(stage, policy, phase == "rollback")?;
        reporter.log(
            phase,
            "ok",
            "所选身份文件已恢复。",
            sources.len(),
            Some(sources.len()),
        );
        if phase != "rollback" {
            self.stopped()?;
        }
        let phase = if phase == "rollback" {
            phase
        } else {
            "credentials"
        };
        if cfg!(target_os = "macos") || !stage.manifest.credentials.is_empty() {
            reporter.log(phase, "running", "正在恢复本地登录凭据。", 0, None);
            self.keys(&stage.manifest.credentials, true, policy)?;
            reporter.log(phase, "ok", "本地登录凭据已恢复。", 1, Some(1));
        } else {
            self.keys(&stage.manifest.credentials, true, policy)?;
        }
        Ok(())
    }
    fn merge_kept_history(
        &self,
        stage: &Stage,
        policy: &Policy,
        is_rollback: bool,
    ) -> Result<(), String> {
        if policy.projects {
            let claude_json = self.home.join(".claude.json");
            if let Some((n, _)) = stage
                .manifest
                .sources
                .iter()
                .enumerate()
                .find(|(_, s)| s.path == claude_json)
            {
                let data = stage.path.join(format!("data/{n}"));
                if data.is_file() {
                    if let Ok(bytes) = crate::cleaner::file_io::read_bytes_retry(&data) {
                        if let Ok(saved) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                            let _ = identity::merge_kept_projects(&claude_json, &saved);
                        }
                    }
                }
            }
        }
        if !policy.history {
            return Ok(());
        }
        for (n, source) in stage.manifest.sources.iter().enumerate() {
            if !source.keys.is_empty() || source.category != "history" {
                continue;
            }
            if !identity::allowed(&self.home, source) {
                continue;
            }
            let data = stage.path.join(format!("data/{n}"));
            if !data.exists() {
                continue;
            }
            if !is_rollback {
                self.stopped()?;
            }
            private::parents(source.path.parent().unwrap())?;
            if source.path.exists() {
                private::safe(&source.path)?;
            }
            if data.is_dir() {
                walk(&data, &data, &mut |path, relative, directory| {
                    if !is_rollback {
                        self.during_io()?;
                    }
                    let target = source.path.join(relative);
                    if directory {
                        private::directory(&target)
                    } else if !target.exists() {
                        private::directory(target.parent().unwrap())?;
                        let mut dest = private::create(&target)?;
                        let mut input =
                            crate::cleaner::file_io::open_read_retry(path).map_err(problem)?;
                        io::copy(&mut input, &mut dest).map_err(problem)?;
                        dest.sync_all().map_err(problem)
                    } else {
                        Ok(())
                    }
                })?;
            } else if !source.path.exists() {
                private::directory(source.path.parent().unwrap())?;
                let mut output = private::create(&source.path)?;
                let mut input = crate::cleaner::file_io::open_read_retry(&data).map_err(problem)?;
                io::copy(&mut input, &mut output).map_err(problem)?;
                output.sync_all().map_err(problem)?;
            }
        }
        Ok(())
    }
    pub fn delete(&mut self, id: &str, policy: &Policy, reporter: &Reporter) -> Result<(), String> {
        if self.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        if id == "current" {
            self.stopped()?;
            let sources = identity::sources(&self.home, policy)?;
            let fingerprints = sources
                .iter()
                .map(|s| identity::fingerprint(&s.path))
                .collect::<Result<Vec<_>, _>>()?;
            let credentials = self.snapshot_keys()?;
            // 预先验证凭据格式和范围，删除没有隐式恢复副本。
            super::credentials::clear(&credentials, policy)?;
            for (s, stamp) in sources.iter().zip(&fingerprints) {
                if identity::fingerprint(&s.path)? != *stamp {
                    return Err("身份数据发生变化；未修改身份。".into());
                }
            }
            reporter.log(
                "delete",
                "running",
                "正在直接删除所选本地身份数据。",
                0,
                None,
            );
            let selected: Vec<_> = sources.into_iter().enumerate().collect();
            self.clear(&selected, reporter, "clear")
                .and_then(|_| {
                    reporter.log(
                        "credentials",
                        "running",
                        "正在清除所选本地登录凭据。",
                        0,
                        None,
                    );
                    self.keys(&credentials, false, policy)?;
                    reporter.log("credentials", "ok", "所选本地登录凭据已清除。", 1, Some(1));
                    Ok(())
                })
                .map_err(|_| "直接删除未完成；部分数据可能已删除，请刷新检查。".to_string())?;
            identity::clear_stale_locks(&self.home);
            let _ = identity::maintain_account_caches(&self.home);
            let _ = identity::sanitize_desktop_residue_for_switch(&self.home);
            if let Some(ref prev_base) = self.read_proxy_baseline() {
                let settings_path = self.home.join(".claude/settings.json");
                let settings_local_path = self.home.join(".claude/settings.local.json");
                if Self::settings_proxy_aligned(&settings_local_path, &prev_base.applied_proxy) {
                    let _ = self.restore_settings_proxy_env_baseline(
                        &settings_local_path,
                        prev_base.settings_local_env.as_ref(),
                    );
                }
                if Self::settings_proxy_aligned(&settings_path, &prev_base.applied_proxy) {
                    let _ = self.restore_settings_proxy_env_baseline(
                        &settings_path,
                        prev_base.settings_env.as_ref(),
                    );
                }
                self.save_proxy_baseline(None)?;
            }
            reporter.log("commit", "running", "正在保存空身份状态。", 0, Some(1));
            self.db.complete("empty")?;
            let next_id = if let Some(draft_id) = self.db.browser_draft()? {
                draft_id
            } else {
                let fresh = super::new_id()?;
                self.db.set_state("pending_device_id", &fresh)?;
                fresh
            };
            self.stamp_isolated_device_identity(&next_id)?;
            reporter.log("commit", "ok", "空身份状态已保存。", 1, Some(1));
        } else {
            let record = self.record(id)?;
            if !super::catalog::archive_name(&record.archive) {
                return Err("身份归档编号无效。".into());
            }
            let idle_slot_dir = self
                .vault
                .parent()
                .map(|app_dir| app_dir.join("cli-slots").join(id));
            if let Some(ref slot_dir) = idle_slot_dir {
                if slot_dir.exists()
                    && (!self.slot_live_pids(slot_dir).is_empty()
                        || super::orchestrator::slot_lease_fresh_by_mtime(slot_dir))
                {
                    return Err("relay.error.targetSlotBusy".into());
                }
            }
            let path = self.vault.join(&record.archive);
            private::safe(&path)?;
            let trash = self.vault.join(format!(".trash-{id}"));
            if trash.exists() {
                return Err("身份删除事务尚未完成，请重新打开身份面板。".into());
            }
            crate::cleaner::file_io::rename_retry(&path, &trash).map_err(problem)?;
            private::sync_parent(&trash);
            let was_active_card = self.db.get("active")?.as_deref() == Some(id);
            if let Err(e) = self.db.forget(id) {
                let _ = crate::cleaner::file_io::rename_retry(&trash, &path);
                return Err(e);
            }
            if was_active_card {
                if let Some(ref prev_base) = self.read_proxy_baseline() {
                    if prev_base.applied_slot_id == id {
                        let settings_path = self.home.join(".claude/settings.json");
                        let settings_local_path = self.home.join(".claude/settings.local.json");
                        if Self::settings_proxy_aligned(
                            &settings_local_path,
                            &prev_base.applied_proxy,
                        ) {
                            let _ = self.restore_settings_proxy_env_baseline(
                                &settings_local_path,
                                prev_base.settings_local_env.as_ref(),
                            );
                        }
                        if Self::settings_proxy_aligned(&settings_path, &prev_base.applied_proxy) {
                            let _ = self.restore_settings_proxy_env_baseline(
                                &settings_path,
                                prev_base.settings_env.as_ref(),
                            );
                        }
                        let _ = self.save_proxy_baseline(None);
                    }
                }
            }
            if let Some(ref slot_dir) = idle_slot_dir {
                let _ = super::orchestrator::remove_idle_slot_dir(slot_dir);
            }
            if let Some(app_dir) = self.vault.parent() {
                super::orchestrator::config::remove_account_entries(app_dir, id);
            }
            super::banned::remove_record_entry(&self.vault, id);
            // 数据库提交后，这个仅由自身命名的加密文件可安全回收；失败留待下次回收。
            crate::cleaner::file_io::remove_file_retry(&trash)
                .map_err(|_| "身份已从目录移除，但暂存文件回收失败；请重新打开面板。")?;
            private::sync_parent(&trash);
        }
        reporter.log("verify", "ok", "所选本地身份已直接删除。", 1, Some(1));
        Ok(())
    }
    pub fn save_current(
        &mut self,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
    ) -> Result<(), String> {
        if self.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        let verified = self.save_verified(name, policy, reporter)?;
        let mut record = verified.record;
        if record.empty {
            return Err("当前未检测到可暂存的登录凭据或身份数据。".into());
        }
        record.name = name.into();
        reporter.log(
            "commit",
            "running",
            "正在更新身份保险库与浏览器绑定。",
            0,
            Some(1),
        );
        let existing_records = self.db.records()?;
        let superseded = existing_records
            .iter()
            .find(|r| r.id == record.id && r.archive != record.archive)
            .map(|r| r.archive.clone());
        let user_id_collides = self.live_claude_user_id().is_some_and(|live_uid| {
            existing_records.iter().any(|r| {
                r.id != record.id
                    && super::orchestrator::derive_slot_user_id(&self.key, &r.id) == live_uid
            })
        });
        if user_id_collides {
            self.stamp_isolated_device_identity(&record.id)?;
        }
        self.db.remember(&record)?;
        if let Some(old_archive) = superseded {
            self.remove_unreferenced_archive_now(&old_archive);
        }
        self.db.rename(&record.id, &record.name)?;
        let ledger_root = super::profile::read_ledger_root(&self.vault);
        let live_summary = super::profile::Summary::from_current(
            &super::profile::read_live_with_ledger(&self.home, &self.vault, ledger_root.as_ref()),
        );
        self.persist_live_summary(&record.id, live_summary, None);
        self.db.complete(&record.id)?;
        self.finish_warming_promotion(&record.id)?;
        self.sync_active_settings_proxy(Some(&record.id))?;
        self.db.compact()?;
        super::usage::commit_switch_boundary(
            &self.vault,
            &self.home,
            record.account_key.as_deref().filter(|key| !key.is_empty()),
        );
        let _ = self.collect_generations();
        reporter.log("commit", "ok", "身份保险库与浏览器绑定已更新。", 1, Some(1));
        reporter.log(
            "verify",
            "ok",
            "当前身份已加密备份到保险库，无需退出当前工作区。",
            1,
            Some(1),
        );
        Ok(())
    }
    pub fn switch(
        &mut self,
        target: &str,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
    ) -> Result<(), String> {
        self.switch_with_handoff_scope(target, name, policy, reporter, Default::default())
    }

    pub(super) fn switch_with_handoff_scope(
        &mut self,
        target: &str,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
        scope: super::handoff::HandoffScope<'_>,
    ) -> Result<(), String> {
        self.last_handoff = None;
        if self.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        if target != "empty" && super::banned::load_ids_strict(&self.vault)?.contains(target) {
            return Err(
                "该账号已移入封禁归档区；如需切入 CLI，请先在封禁归档区将其恢复为正常账号。"
                    .into(),
            );
        }
        #[cfg(not(test))]
        let _ = crate::cleaner::park_if_only_background_in(self.vault.parent());
        #[cfg(test)]
        if identity::root().ok().as_ref() == Some(&self.home) {
            let _ = crate::cleaner::park_if_only_background_in(self.vault.parent());
        }
        if target != "empty" {
            let target_rec = self.record(target)?;
            if let Some(app_dir) = self.vault.parent() {
                let slot_dir = app_dir.join("cli-slots").join(target);
                if slot_dir.exists() {
                    if !self.slot_live_pids(&slot_dir).is_empty()
                        || super::orchestrator::slot_lease_fresh_by_mtime(&slot_dir)
                    {
                        return Err("relay.error.targetSlotBusy".into());
                    }
                    if !slot_dir.join(".slot-drifted").exists() {
                        match self.sync_slot_credentials(target, &slot_dir) {
                            Ok(_) => {
                                super::orchestrator::scrub_idle_slot_artifacts(&slot_dir);
                                if let Some(acct_key) = target_rec.account_key.as_deref() {
                                    let _ = super::usage::collect_slot_usage(
                                        &self.vault,
                                        &slot_dir,
                                        acct_key,
                                    );
                                }
                            }
                            Err(err) if err == "relay.error.slotCredentialDrift" => {}
                            Err(err) => return Err(err),
                        }
                    }
                }
            }
        }
        reporter.log("validate", "running", "正在核对当前身份。", 0, None);
        let live_key = super::catalog::live_key(&self.home, &self.key)?;
        reporter.log("validate", "ok", "当前本地身份已核对。", 1, Some(1));
        if target != "empty" && live_key.is_some() && self.record(target)?.account_key == live_key {
            // 当前账号仍是最新状态；避免用自己的旧快照覆盖当前刷新过的登录。
            self.stamp_isolated_device_identity(target)?;
            let _ = identity::sanitize_desktop_residue_for_switch(&self.home);
            reporter.log("commit", "running", "正在保存当前身份选择。", 0, Some(1));
            self.db.complete(target)?;
            self.sync_active_settings_proxy(Some(target))?;
            self.db.compact()?;
            super::usage::commit_switch_boundary(&self.vault, &self.home, live_key.as_deref());
            let _ = self.collect_generations();
            reporter.log("commit", "ok", "当前身份选择已保存。", 1, Some(1));
            reporter.log("verify", "ok", "当前身份已经是所选身份。", 1, Some(1));
            return Ok(());
        }
        let incoming = if target == "empty" {
            None
        } else {
            reporter.log(
                "verify_archive",
                "running",
                "正在验收目标身份归档。",
                0,
                None,
            );
            let stage = self.load(&self.record(target)?)?;
            reporter.log(
                "verify_archive",
                "ok",
                "目标身份归档已完整验收。",
                1,
                Some(1),
            );
            Some(stage)
        };
        // The outgoing account may be an unsaved Pro account while promotion has
        // reserved a warming ID. Never assign that reservation to the outgoing archive.
        self.suppress_browser_draft = self.suppress_browser_draft
            || (self.db.get("browser.promotion")?.is_some()
                && self.db.get("active")?.as_deref() != Some("empty"));
        let outgoing_result = self.save_verified(name, policy, reporter);
        self.suppress_browser_draft = false;
        let outgoing = outgoing_result?;
        let record = outgoing.record;
        let outgoing_manifest = outgoing.manifest;
        let pre_snap = self.db.snapshot_before_switch(&record.id, target)?;
        if let Err(error) = self.db.pending(&record, target) {
            self.remove_unreferenced_archive_now(&record.archive);
            let _ = self.collect_generations();
            return Err(error);
        }
        let current = Self::selected_manifest(&outgoing_manifest, policy);
        let next = incoming
            .as_ref()
            .map(|s| Self::selected(s, policy))
            .unwrap_or_default();
        let settings_path = self.home.join(".claude/settings.json");
        let settings_local_path = self.home.join(".claude/settings.local.json");
        let outgoing_ledger = super::profile::read_ledger_root(&self.vault);
        let outgoing_live = super::profile::read_live_with_ledger(
            &self.home,
            &self.vault,
            outgoing_ledger.as_ref(),
        );
        let outgoing_live_proxy = outgoing_live.proxy.clone();
        let outgoing_summary = super::profile::Summary::from_current(&outgoing_live);
        let active_proxy_baseline = self.read_proxy_baseline();
        let promotion_id = if target == "empty" {
            self.db
                .get("browser.promotion")
                .ok()
                .flatten()
                .filter(|id| super::valid_id(id))
        } else {
            None
        };
        let pre_switch_live_settings_env = Self::read_live_settings_proxy_env(&settings_path);
        let pre_switch_live_settings_local_env =
            Self::read_live_settings_proxy_env(&settings_local_path);
        let baseline_settings_env = if let Some(ref base) = active_proxy_baseline {
            base.settings_env.clone()
        } else {
            pre_switch_live_settings_env.clone()
        };
        let baseline_settings_local_env = if let Some(ref base) = active_proxy_baseline {
            base.settings_local_env.clone()
        } else {
            pre_switch_live_settings_local_env.clone()
        };
        let baseline_global_proxy = baseline_settings_local_env
            .clone()
            .filter(|m| !m.is_empty())
            .or_else(|| baseline_settings_env.clone().filter(|m| !m.is_empty()));
        let baseline_global_http = baseline_global_proxy
            .as_ref()
            .and_then(extract_http_proxy_from_env_map);
        let incoming_slot_proxy = if target != "empty" {
            self.vault.parent().and_then(|app_dir| {
                let relay_cfg = super::orchestrator::config::load_config(app_dir);
                relay_cfg
                    .slot_proxies
                    .get(target)
                    .and_then(|raw| super::orchestrator::config::normalize_proxy_to_http(raw))
            })
        } else if let Some(ref promo_id) = promotion_id {
            self.read_bound_browser_http_proxy(promo_id)
                .filter(|promo_http| {
                    !policy.settings
                        || super::orchestrator::config::exit_key(Some(promo_http.as_str()))
                            != super::orchestrator::config::exit_key(
                                baseline_global_http.as_deref(),
                            )
                })
        } else {
            None
        };
        let pre_switch_proxy = if target != "empty" {
            baseline_global_proxy.clone()
        } else {
            None
        };
        let next_proxy_baseline = incoming_slot_proxy
            .as_ref()
            .map(|proxy| ProxyBaselineSnapshot {
                settings_env: baseline_settings_env.clone(),
                settings_local_env: baseline_settings_local_env.clone(),
                applied_slot_id: promotion_id
                    .clone()
                    .unwrap_or_else(|| target.to_string()),
                applied_proxy: proxy.clone(),
            });
        let mut mutated = false;
        let mut proxy_env_mutated = false;
        let mut handoff_draft: Option<super::handoff::HandoffDraft> = None;
        let mut committed_handoff: Option<(PathBuf, PathBuf)> = None;
        let result: Result<(), String> = (|| {
            self.stopped()?;
            // Capture outgoing requests against the verified live HMAC identity before
            // cleanup can rewrite shared project-session attribution markers.
            super::usage::collect_before_switch(&self.vault, &self.home, live_key.as_deref());
            let mut extra_exact: Vec<String> = Vec::new();
            if let Some(ref email) = outgoing_live.email {
                extra_exact.push(email.clone());
            }
            if let Some(ref org) = outgoing_live.organization {
                extra_exact.push(org.clone());
            }
            if let Some(ref qid) = outgoing_live.quota_identity {
                extra_exact.push(qid.clone());
            }
            if let Some(ref lk) = live_key {
                extra_exact.push(lk.clone());
            }
            let mut extra_aliases: Vec<String> = vec![name.to_string()];
            if let Some(ref n) = outgoing_live.display_name {
                extra_aliases.push(n.clone());
            }
            if let Some(ref org) = outgoing_live.organization {
                extra_aliases.push(org.clone());
            }
            if let Ok(recs) = self.db.records() {
                for r in recs {
                    extra_aliases.push(r.name);
                }
            }
            handoff_draft = super::handoff::capture_handoff_draft(
                &self.home,
                &extra_exact,
                &extra_aliases,
                scope,
            );
            for (source, stamp) in outgoing_manifest
                .sources
                .iter()
                .zip(&outgoing_manifest.fingerprints)
            {
                if matches!(source.category.as_str(), "account" | "settings")
                    && identity::fingerprint(&source.path)? != *stamp
                {
                    return Err("身份数据发生变化；未切换身份。".into());
                }
            }
            #[cfg(test)]
            if self.fail_before_clear {
                return Err("fixture pre-clear abort".into());
            }
            mutated = true;
            let mut clear_list = current.clone();
            for item in &next {
                if item.1.keys.is_empty() && !clear_list.iter().any(|(_, c)| c.path == item.1.path)
                {
                    clear_list.push(item.clone());
                }
            }
            self.clear(&clear_list, reporter, "clear")?;
            identity::clear_stale_locks(&self.home);
            #[cfg(test)]
            if self.fail_after_clear {
                return Err("fixture rollback".into());
            }
            if cfg!(target_os = "macos") || !outgoing_manifest.credentials.is_empty() {
                reporter.log(
                    "credentials",
                    "running",
                    "正在清除当前本地登录凭据。",
                    0,
                    None,
                );
                self.keys(&outgoing_manifest.credentials, false, policy)?;
                reporter.log("credentials", "ok", "当前本地登录凭据已清除。", 1, Some(1));
            } else {
                self.keys(&outgoing_manifest.credentials, false, policy)?;
            }
            if let Some(stage) = incoming.as_ref() {
                self.restore(stage, &next, policy, reporter, "restore", false)?;
            }
            reporter.log(
                "cleanroom",
                "running",
                "正在执行净室隔离与出口对齐。",
                0,
                None,
            );
            let mut cleanroom_warning = false;
            // Persist proxy baseline BEFORE mutating live settings(.local).json so a mid-switch
            // crash can never mistake the incoming slot proxy for the global baseline on recovery.
            let next_proxy_baseline_encoded = match next_proxy_baseline.as_ref() {
                Some(snap) => Some(serde_json::to_string(snap).map_err(problem)?),
                None => None,
            };
            if let Some(ref encoded) = next_proxy_baseline_encoded {
                self.db.set_state(PROXY_BASELINE_STATE_KEY, encoded)?;
            }
            if let Some(ref preserved) = pre_switch_proxy {
                if self
                    .restore_missing_settings_proxy_env(&settings_path, preserved)
                    .is_err()
                {
                    cleanroom_warning = true;
                }
            }
            if let Some(ref norm_proxy) = incoming_slot_proxy {
                proxy_env_mutated = true;
                if self
                    .align_settings_proxy_env(&settings_path, norm_proxy)
                    .is_err()
                {
                    cleanroom_warning = true;
                }
                if Self::settings_has_proxy_env_keys(&settings_local_path)
                    && self
                        .align_settings_proxy_env(&settings_local_path, norm_proxy)
                        .is_err()
                {
                    cleanroom_warning = true;
                }
            } else if let Some(ref prev_base) = active_proxy_baseline {
                if Self::settings_proxy_aligned(&settings_local_path, &prev_base.applied_proxy) {
                    proxy_env_mutated = true;
                    if self
                        .restore_settings_proxy_env_baseline(
                            &settings_local_path,
                            prev_base.settings_local_env.as_ref(),
                        )
                        .is_err()
                    {
                        cleanroom_warning = true;
                    }
                }
                if Self::settings_proxy_aligned(&settings_path, &prev_base.applied_proxy) {
                    proxy_env_mutated = true;
                    if self
                        .restore_settings_proxy_env_baseline(
                            &settings_path,
                            prev_base.settings_env.as_ref(),
                        )
                        .is_err()
                    {
                        cleanroom_warning = true;
                    }
                }
            }
            if identity::maintain_account_caches_report(&self.home).is_err() {
                cleanroom_warning = true;
            }
            if identity::sanitize_desktop_residue_for_switch(&self.home).is_err() {
                cleanroom_warning = true;
            }
            let pending_empty_device_id = if target != "empty" {
                self.stamp_isolated_device_identity(target)?;
                None
            } else {
                let (next_id, pending_id) = self.prospective_empty_device_id()?;
                self.stamp_isolated_device_identity(&next_id)?;
                pending_id
            };
            let pre_commit_warning = self.verify_switch_isolation(
                target,
                policy,
                &settings_path,
                incoming_slot_proxy.as_deref(),
            )?;
            let strict_isolation = self
                .vault
                .parent()
                .is_none_or(Self::read_strict_slot_isolation);
            if let Some(err_msg) = pre_commit_warning {
                if strict_isolation {
                    return Err(err_msg.into());
                }
                cleanroom_warning = true;
            }
            if cleanroom_warning {
                reporter.log(
                    "cleanroom",
                    "warning",
                    "代理出口对齐未完全成功，请检查设置。",
                    1,
                    Some(1),
                );
            } else {
                reporter.log(
                    "cleanroom",
                    "ok",
                    "已完成净室隔离与出口对齐。",
                    1,
                    Some(1),
                );
            }
            reporter.log(
                "commit",
                "running",
                "正在提交身份与浏览器选择。",
                0,
                Some(1),
            );
            let next_account = if target == "empty" {
                None
            } else {
                self.record(target)?.account_key
            };
            let baseline_state_val = next_proxy_baseline_encoded.as_deref().unwrap_or("");
            self.db.complete_with_pending_and_state(
                target,
                pending_empty_device_id.as_deref(),
                &[(PROXY_BASELINE_STATE_KEY, Some(baseline_state_val))],
            )?;
            if let (Some(app_dir), Some(draft)) = (self.vault.parent(), handoff_draft.as_ref()) {
                if let Ok(paths) = super::handoff::commit_handoff_draft(app_dir, draft) {
                    committed_handoff = Some(paths);
                }
            }
            if target == "empty" {
                super::usage::commit_empty_login_boundary(&self.vault, &self.home);
            } else {
                super::usage::commit_switch_boundary(
                    &self.vault,
                    &self.home,
                    next_account.as_deref(),
                );
            }
            if !record.empty {
                self.persist_live_summary(&record.id, outgoing_summary, outgoing_live_proxy);
            }
            if let Some(stage) = incoming.as_ref() {
                self.persist_stage_summary(
                    target,
                    stage,
                    super::profile::read(&self.home).proxy,
                );
            }
            reporter.log("commit", "ok", "身份与浏览器选择已提交。", 1, Some(1));
            Ok(())
        })();
        if let Err(error) = result {
            if !mutated {
                reporter.log(
                    "rollback",
                    "running",
                    "身份未修改，正在撤销切换记录。",
                    0,
                    Some(1),
                );
                self.db.abort_pending(&pre_snap, &record.id, target)?;
                self.remove_unreferenced_archive_now(&record.archive);
                let _ = self.collect_generations();
                reporter.log("rollback", "ok", "原身份选择已保留。", 1, Some(1));
                return Err(error);
            }
            reporter.log("rollback", "running", "切换失败，正在恢复原身份。", 0, None);
            #[cfg(windows)]
            if identity::root().ok().as_ref() == Some(&self.home) {
                crate::cleaner::wait_claude_workspace_handles_released(&self.home, 400);
            }
            if self.stopped_for_rollback().is_ok() {
                let rollback = (|| -> Result<(), String> {
                    let outgoing = self.load(&record)?;
                    self.clear_for_rollback(&next, reporter)?;
                    self.clear_for_rollback(&current, reporter)?;
                    identity::clear_stale_locks(&self.home);
                    let live = self.snapshot_keys()?;
                    self.keys(&live, false, &outgoing.manifest.policy)?;
                    self.restore(
                        &outgoing,
                        &current,
                        &outgoing.manifest.policy,
                        reporter,
                        "rollback",
                        true,
                    )?;
                    let _ = identity::maintain_account_caches(&self.home);
                    let _ = identity::sanitize_desktop_residue_for_switch(&self.home);
                    if proxy_env_mutated {
                        let _ = self.restore_settings_proxy_env_baseline(
                            &settings_path,
                            pre_switch_live_settings_env.as_ref(),
                        );
                        if Self::settings_has_proxy_env_keys(&settings_local_path)
                            || pre_switch_live_settings_local_env.is_some()
                        {
                            let _ = self.restore_settings_proxy_env_baseline(
                                &settings_local_path,
                                pre_switch_live_settings_local_env.as_ref(),
                            );
                        }
                    }
                    let _ = self.save_proxy_baseline(active_proxy_baseline.as_ref());
                    if !record.empty {
                        self.stamp_isolated_device_identity(&record.id)?;
                    }
                    if super::catalog::live_key(&self.home, &self.key)? != live_key {
                        return Err("身份归档读写或验证失败；请保留暂存文件并重试。".into());
                    }
                    if pre_snap.prior_record.is_none() {
                        self.db.abort_pending(&pre_snap, &record.id, target)?;
                        self.remove_unreferenced_archive_now(&record.archive);
                    } else {
                        self.db.complete(&record.id)?;
                        let _ = self.db.compact();
                        if let Some(ref prior) = pre_snap.prior_record {
                            if prior.archive != record.archive {
                                self.remove_unreferenced_archive_now(&prior.archive);
                            }
                        }
                        if record.empty {
                            self.remove_unreferenced_archive_now(&record.archive);
                        }
                    }
                    let _ = self.collect_generations();
                    Ok(())
                })();
                if rollback.is_ok() {
                    reporter.log("rollback", "ok", "已恢复切换前的身份。", 1, Some(1));
                    return Err(format!("{error} 已恢复切换前的身份。"));
                }
            }
            reporter.log(
                "rollback",
                "error",
                "自动恢复未完成，原身份已暂存。",
                0,
                None,
            );
            return Err(format!("{error} 原身份已暂存，请使用恢复操作。"));
        }
        self.last_handoff = committed_handoff;
        self.db.compact()?;
        if let Some(ref prior) = pre_snap.prior_record {
            if prior.archive != record.archive {
                self.remove_unreferenced_archive_now(&prior.archive);
            }
        }
        if record.empty {
            self.remove_unreferenced_archive_now(&record.archive);
        }
        if !record.empty {
            self.finish_warming_promotion(&record.id)?;
        }
        // 目录已提交后才回收旧代次；回收失败保留加密文件，不把成功切换报为失败。
        let _ = self.collect_generations();
        reporter.log(
            "verify",
            "running",
            "正在核验切换后的身份与隔离配置。",
            0,
            None,
        );
        let verify_warning = self.verify_switch_isolation(
            target,
            policy,
            &settings_path,
            incoming_slot_proxy.as_deref(),
        )?;
        if let Some(warn_msg) = verify_warning {
            reporter.log("verify", "warning", warn_msg, 1, Some(1));
        } else {
            reporter.log(
                "verify",
                "ok",
                "切换后身份、凭据与隔离设备标识核验通过。",
                1,
                Some(1),
            );
        }
        Ok(())
    }
    pub(super) fn sync_active_settings_proxy(
        &mut self,
        active_id: Option<&str>,
    ) -> Result<bool, String> {
        let valid_active_id = active_id.filter(|id| super::valid_id(id));
        let target_slot_proxy = valid_active_id.and_then(|id| {
            self.vault.parent().and_then(|app_dir| {
                let relay_cfg = super::orchestrator::config::load_config(app_dir);
                relay_cfg
                    .slot_proxies
                    .get(id)
                    .and_then(|raw| super::orchestrator::config::normalize_proxy_to_http(raw))
            })
        });
        let settings_path = self.home.join(".claude/settings.json");
        let settings_local_path = self.home.join(".claude/settings.local.json");
        let pre_live_settings_env = Self::read_live_settings_proxy_env(&settings_path);
        let pre_live_settings_local_env = Self::read_live_settings_proxy_env(&settings_local_path);
        let active_proxy_baseline = self.read_proxy_baseline();
        let baseline_settings_env = if let Some(ref base) = active_proxy_baseline {
            base.settings_env.clone()
        } else {
            pre_live_settings_env.clone()
        };
        let baseline_settings_local_env = if let Some(ref base) = active_proxy_baseline {
            base.settings_local_env.clone()
        } else {
            pre_live_settings_local_env.clone()
        };
        let mut changed = false;
        if let (Some(id), Some(ref norm_proxy)) = (valid_active_id, target_slot_proxy) {
            let main_hardened = Self::settings_proxy_fully_hardened(&settings_path, norm_proxy);
            let local_has_keys = Self::settings_has_proxy_env_keys(&settings_local_path);
            let local_hardened = !local_has_keys
                || Self::settings_proxy_fully_hardened(&settings_local_path, norm_proxy);
            let next_base = ProxyBaselineSnapshot {
                settings_env: baseline_settings_env,
                settings_local_env: baseline_settings_local_env,
                applied_slot_id: id.to_string(),
                applied_proxy: norm_proxy.clone(),
            };
            let baseline_updated = active_proxy_baseline.as_ref() != Some(&next_base);
            if baseline_updated {
                // Persist global baseline BEFORE mutating live settings so a partial write can
                // never erase the original global proxy baseline.
                self.save_proxy_baseline(Some(&next_base))?;
                changed = true;
            }
            let mut main_mutated = false;
            let align_result: Result<(), String> = (|| {
                if !main_hardened {
                    self.align_settings_proxy_env(&settings_path, norm_proxy)?;
                    main_mutated = true;
                    changed = true;
                }
                if local_has_keys && !local_hardened {
                    self.align_settings_proxy_env(&settings_local_path, norm_proxy)?;
                    changed = true;
                }
                Ok(())
            })();
            if let Err(err) = align_result {
                if main_mutated {
                    let _ = self.restore_settings_proxy_env_baseline(
                        &settings_path,
                        pre_live_settings_env.as_ref(),
                    );
                }
                if baseline_updated {
                    let _ = self.save_proxy_baseline(active_proxy_baseline.as_ref());
                }
                return Err(err);
            }
        } else if let Some(ref prev_base) = active_proxy_baseline {
            let mut local_mutated = false;
            let restore_result: Result<(), String> = (|| {
                if Self::settings_proxy_aligned(&settings_local_path, &prev_base.applied_proxy) {
                    self.restore_settings_proxy_env_baseline(
                        &settings_local_path,
                        prev_base.settings_local_env.as_ref(),
                    )?;
                    local_mutated = true;
                }
                if Self::settings_proxy_aligned(&settings_path, &prev_base.applied_proxy) {
                    self.restore_settings_proxy_env_baseline(
                        &settings_path,
                        prev_base.settings_env.as_ref(),
                    )?;
                }
                Ok(())
            })();
            if let Err(err) = restore_result {
                if local_mutated {
                    let _ = self.restore_settings_proxy_env_baseline(
                        &settings_local_path,
                        pre_live_settings_local_env.as_ref(),
                    );
                }
                return Err(err);
            }
            self.save_proxy_baseline(None)?;
            changed = true;
        }
        if changed {
            if let Some(id) = valid_active_id {
                if let Ok(mut sums) = self.db.summaries() {
                    if let Some(mut sum) = sums.remove(id) {
                        sum.proxy = super::profile::read(&self.home).proxy;
                        let _ = self.db.set_summary(id, &sum);
                    }
                }
            }
        }
        Ok(changed)
    }
    pub fn apply_active_slot_proxy(&mut self) -> Result<bool, String> {
        self.apply_active_slot_proxy_with_stop_check(|store| store.stopped())
    }
    pub(super) fn apply_active_slot_proxy_with_stop_check(
        &mut self,
        check_stopped: impl FnOnce(&Self) -> Result<(), String>,
    ) -> Result<bool, String> {
        if self.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        check_stopped(self)?;
        let active_id = super::catalog::current_id(&self.vault, &self.home, &self.db)?
            .filter(|id| super::valid_id(id))
            .ok_or_else(|| "当前没有已保存的活跃正式身份，请先保存备份。".to_string())?;
        let _rec = self.record(&active_id)?;
        self.sync_active_settings_proxy(Some(&active_id))
    }
    fn finish_warming_promotion(&mut self, id: &str) -> Result<(), String> {
        let was_warming = self
            .db
            .get("browser.promotion")
            .ok()
            .flatten()
            .as_deref()
            == Some(id)
            || super::warming::contains(&self.vault, id).unwrap_or(false);
        if was_warming {
            self.inherit_warming_browser_proxy_into_slot_proxies(id);
        }
        // The archive/index is already committed. Keep inherited subscriptions and
        // browser bindings intact; a failed JSON cleanup is retried by State reads.
        super::warming::remove_card(&self.vault, id)?;
        self.db.clear_warming_promotion(id)
    }
    pub fn recover(&mut self, name: &str, reporter: &Reporter) -> Result<(), String> {
        let id = self.db.get("recovery")?.ok_or("没有需要恢复的身份事务。")?;
        let record = self.record(&id)?;
        reporter.log(
            "verify_archive",
            "running",
            "正在验收待恢复的身份归档。",
            0,
            None,
        );
        let outgoing = self.load(&record)?;
        reporter.log(
            "verify_archive",
            "ok",
            "待恢复的身份归档已验收。",
            1,
            Some(1),
        );
        let target = self.db.get("target")?.unwrap_or_else(|| "empty".into());
        let incoming = if target == "empty" {
            None
        } else {
            reporter.log(
                "verify_archive",
                "running",
                "正在验收未完成的目标归档。",
                0,
                None,
            );
            let stage = self.load(&self.record(&target)?)?;
            reporter.log(
                "verify_archive",
                "ok",
                "未完成的目标归档已验收。",
                1,
                Some(1),
            );
            Some(stage)
        };
        self.stopped()?;
        reporter.log("switch", "running", "正在恢复未完成的身份切换。", 0, None);
        // 恢复前再保存现状，避免崩溃后用户新产生的数据被恢复操作覆盖。
        let (checkpoint, current_stage) =
            self.save_checkpoint(name, &outgoing.manifest.policy, reporter)?;
        if checkpoint.empty {
            self.remove_unreferenced_archive_now(&checkpoint.archive);
        } else {
            let superseded = self
                .db
                .records()?
                .into_iter()
                .find(|r| r.id == checkpoint.id && r.archive != checkpoint.archive)
                .map(|r| r.archive);
            self.db.remember(&checkpoint)?;
            if let Some(old_archive) = superseded {
                self.remove_unreferenced_archive_now(&old_archive);
            }
            let _ = self.db.set_summary(
                &checkpoint.id,
                &super::profile::summarize_stage_with_ledger(&current_stage, &self.vault),
            );
        }
        self.clear(
            &Self::selected(&current_stage, &outgoing.manifest.policy),
            reporter,
            "clear",
        )?;
        let current = Self::selected(&outgoing, &outgoing.manifest.policy);
        self.clear(&current, reporter, "clear")?;
        if let Some(stage) = incoming.as_ref() {
            self.clear(
                &Self::selected(stage, &outgoing.manifest.policy),
                reporter,
                "clear",
            )?;
        }
        let live = self.snapshot_keys()?;
        reporter.log(
            "credentials",
            "running",
            "正在清除待恢复工作区的登录凭据。",
            0,
            None,
        );
        self.keys(&live, false, &outgoing.manifest.policy)?;
        reporter.log(
            "credentials",
            "ok",
            "待恢复工作区的登录凭据已清除。",
            1,
            Some(1),
        );
        self.restore(
            &outgoing,
            &current,
            &outgoing.manifest.policy,
            reporter,
            "restore",
            true,
        )?;
        let _ = identity::maintain_account_caches(&self.home);
        let _ = identity::sanitize_desktop_residue_for_switch(&self.home);
        if !record.empty {
            self.stamp_isolated_device_identity(&record.id)?;
        }
        reporter.log(
            "commit",
            "running",
            "正在提交恢复后的身份选择。",
            0,
            Some(1),
        );
        self.db.complete(&record.id)?;
        if !record.empty {
            let _ = self.db.set_summary(
                &record.id,
                &super::profile::summarize_stage_with_ledger(&outgoing, &self.vault),
            );
        }
        self.sync_active_settings_proxy((!record.empty).then_some(record.id.as_str()))?;
        self.db.compact()?;
        super::usage::commit_switch_boundary(
            &self.vault,
            &self.home,
            record.account_key.as_deref().filter(|key| !key.is_empty()),
        );
        let _ = self.collect_generations();
        reporter.log("commit", "ok", "恢复后的身份选择已提交。", 1, Some(1));
        reporter.log("verify", "ok", "原身份已恢复。", 1, Some(1));
        Ok(())
    }
    pub fn recover_clean(&mut self, reporter: &Reporter) -> Result<(), String> {
        let id = self.db.get("recovery")?.ok_or("没有需要恢复的身份事务。")?;
        let was_transient = self.db.get("recovery_transient")?.as_deref() == Some("1");
        let record = self.record(&id)?;
        reporter.log(
            "verify_archive",
            "running",
            "正在验收待恢复的身份归档。",
            0,
            None,
        );
        let outgoing = self.load(&record)?;
        reporter.log(
            "verify_archive",
            "ok",
            "待恢复的身份归档已验收。",
            1,
            Some(1),
        );
        let target = self.db.get("target")?.unwrap_or_else(|| "empty".into());
        let incoming = if target == "empty" {
            None
        } else {
            self.record(&target).ok().and_then(|r| self.load(&r).ok())
        };
        self.stopped()?;
        reporter.log("switch", "running", "正在恢复未完成的身份切换。", 0, None);
        // 仅当崩溃后工作区实际登录了不同于原身份与目标身份的全新第三账号时才暂存保护，普通半切换工作区不生成多余「恢复前状态」卡片。
        if let Some(live_key) = super::catalog::live_key(&self.home, &self.key)
            .ok()
            .flatten()
        {
            let is_outgoing = outgoing.manifest.account_key.as_deref() == Some(live_key.as_str());
            let is_incoming = incoming
                .as_ref()
                .and_then(|s| s.manifest.account_key.as_deref())
                == Some(live_key.as_str());
            if !is_outgoing && !is_incoming && self.db.by_account(&live_key)?.is_none() {
                let (rescued, rescued_stage) =
                    self.save("恢复前状态", &outgoing.manifest.policy, reporter)?;
                if rescued.empty {
                    self.remove_unreferenced_archive_now(&rescued.archive);
                } else {
                    self.db.remember(&rescued)?;
                    self.persist_stage_summary(
                        &rescued.id,
                        &rescued_stage,
                        super::profile::read(&self.home).proxy,
                    );
                }
            }
        }
        let current = Self::selected(&outgoing, &outgoing.manifest.policy);
        if let Some(stage) = incoming.as_ref() {
            self.clear(
                &Self::selected(stage, &outgoing.manifest.policy),
                reporter,
                "clear",
            )?;
        }
        self.clear(&current, reporter, "clear")?;
        identity::clear_stale_locks(&self.home);
        let live = self.snapshot_keys()?;
        reporter.log(
            "credentials",
            "running",
            "正在清除待恢复工作区的登录凭据。",
            0,
            None,
        );
        self.keys(&live, false, &outgoing.manifest.policy)?;
        reporter.log(
            "credentials",
            "ok",
            "待恢复工作区的登录凭据已清除。",
            1,
            Some(1),
        );
        self.restore(
            &outgoing,
            &current,
            &outgoing.manifest.policy,
            reporter,
            "restore",
            true,
        )?;
        let _ = identity::maintain_account_caches(&self.home);
        let _ = identity::sanitize_desktop_residue_for_switch(&self.home);
        let expected_key = outgoing
            .manifest
            .account_key
            .as_deref()
            .filter(|k| !k.is_empty());
        if let Some(expected) = expected_key {
            if super::catalog::live_key(&self.home, &self.key)?.as_deref() != Some(expected) {
                return Err("身份归档读写或验证失败；请保留暂存文件并重试。".into());
            }
        }
        reporter.log(
            "commit",
            "running",
            "正在提交恢复后的身份选择。",
            0,
            Some(1),
        );
        if was_transient {
            self.db.finish_transient_recovery(&id, record.empty)?;
            self.remove_unreferenced_archive_now(&record.archive);
        } else {
            self.db.complete(&record.id)?;
            if !record.empty {
                self.stamp_isolated_device_identity(&record.id)?;
                self.persist_stage_summary(
                    &record.id,
                    &outgoing,
                    super::profile::read(&self.home).proxy,
                );
            }
        }
        self.sync_active_settings_proxy(
            (!was_transient && !record.empty).then_some(record.id.as_str()),
        )?;
        self.db.compact()?;
        if record.empty {
            self.remove_unreferenced_archive_now(&record.archive);
        }
        super::usage::commit_switch_boundary(&self.vault, &self.home, expected_key);
        let _ = self.collect_generations();
        reporter.log("commit", "ok", "恢复后的身份选择已提交。", 1, Some(1));
        reporter.log("verify", "ok", "原身份已恢复。", 1, Some(1));
        Ok(())
    }
}
