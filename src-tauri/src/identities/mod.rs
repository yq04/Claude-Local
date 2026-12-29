// [INPUT]: SQLite 身份目录（`ImmediateWriteTx`）、加密压缩保险库、五阶段切号状态机（`switch_tx::SwitchTx`）、跨文件级联工作单元（`unit_of_work::VaultUnitOfWork`）、独立侧车（warming_cards.json / manual_subscriptions.json / banned_identities.json）、Cleaner 全局事务门与显式身份写入代次、Tauri 进度通道、SmartRelay 配置与 cli-slots 运行会话。
// [OUTPUT]: 有界归档加载、单次解析共享额度账本的身份/网页摘要（含 Ultra/Team/Enterprise 套餐消歧）、封禁归档状态投影（banned_accounts）与管理命令（identities_set_banned）、轻量实时会话快照（identities_live_sessions，分离主配置 sessions、子代理 slot_sessions、纯后台守护态 background_only 与后台待接管作业 active_adopt_jobs）、防封交接检查点（handoff 子模块与 identities_latest_handoff / identities_dismiss_handoff 命令）、一键无残留恢复接线（recover_clean 与句柄排空等待）、浏览器独立养号卡及受控转正、全局代理基线只读投影（effective_global_proxy / effective_global_proxy_with_db）、绑定浏览器槽位代理快照（slot_browser_proxies）、按账号同步浏览器代理（identities_sync_browser_proxy）与活跃正式身份代理即时对齐命令（identities_apply_active_slot_proxy）、手动订阅到期管理命令、原生 SmartRelay 接力与子代理隔离槽位编排（orchestrator）、轻量usage身份观察登记与唯一进程级唤醒owner。
// [POS]: GUI 身份管理与原生多路编排入口；在线子模块仅允许固定额度端点和白名单回执，不提供凭据读取或任意文件/网络接口。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
mod archive;
mod archive_limits;
pub mod backup;
pub(crate) mod banned;
pub(crate) mod browser_link;
#[cfg(test)]
mod browser_link_tests;
pub(crate) mod catalog;
mod codec;
mod compression;
mod credentials;
pub(crate) mod database;
#[cfg(test)]
mod database_tests;
pub(crate) mod handoff;
pub(crate) mod online;
#[cfg(test)]
mod optimization_tests;
pub(crate) mod orchestrator;
#[cfg_attr(test, allow(unused_imports))]
pub(crate) use orchestrator::config::read_claude_dir_http_proxy;
pub(crate) mod private;
pub(crate) mod profile;
pub(crate) mod store;
mod switch_tx;
pub(crate) use store::{
    effective_global_proxy, effective_global_proxy_with_db, resolve_active_cli_http_proxy_in,
    FULL_SAFE_NO_PROXY,
};

pub(crate) fn resolve_active_cli_http_proxy(app: &tauri::AppHandle) -> Option<String> {
    let vault_dir = vault(app).ok()?;
    let home = crate::cleaner::identity::root().ok()?;
    resolve_active_cli_http_proxy_in(&vault_dir, &home)
}
pub(crate) mod subscription;
#[cfg(test)]
mod tests;
pub(crate) mod unit_of_work;
pub(crate) mod usage;
#[cfg(test)]
mod usage_tests;
pub(crate) mod wakeup;
pub(crate) mod warming;
use crate::progress::{Progress, Reporter};
use serde::{Deserialize, Serialize};
use tauri::{ipc::Channel, Manager};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub skills: bool,
    pub plugins: bool,
    pub mcp: bool,
    pub settings: bool,
    pub projects: bool,
    pub history: bool,
    pub cache: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            skills: true,
            plugins: true,
            mcp: true,
            settings: true,
            projects: true,
            history: true,
            cache: false,
        }
    }
}
impl Policy {
    pub fn all() -> Self {
        Self {
            skills: false,
            plugins: false,
            mcp: false,
            settings: false,
            projects: false,
            history: false,
            cache: false,
        }
    }
    pub fn keeps(&self, category: &str) -> bool {
        match category {
            "skills" => self.skills,
            "plugins" => self.plugins,
            "mcp" => self.mcp,
            "settings" => self.settings,
            "history" => self.history,
            "cache" => self.cache,
            _ => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SlotBrowserProxy {
    pub proxy: String,
    pub running: bool,
}
#[derive(Serialize)]
pub struct State {
    pub warming_cards: Vec<warming::WarmingCardView>,
    pub active_browser_slot: String,
    pub browser: browser_link::BrowserLink,
    pub browser_warning: Option<String>,
    pub records: Vec<database::Record>,
    pub summaries: std::collections::BTreeMap<String, profile::Summary>,
    pub sessions: Vec<profile::LiveSession>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slot_sessions: std::collections::BTreeMap<String, Vec<profile::ActiveSession>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slot_browser_proxies: std::collections::BTreeMap<String, SlotBrowserProxy>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub banned_accounts: std::collections::BTreeMap<String, banned::BannedAccountEntry>,
    pub active: String,
    pub recovery: Option<String>,
    pub running: bool,
    pub cli_running: bool,
    #[serde(default)]
    pub background_only: bool,
    #[serde(default)]
    pub active_adopt_jobs: Vec<String>,
    pub current: profile::Current,
}
#[derive(Serialize)]
pub struct LiveSessionsSnapshot {
    pub running: bool,
    pub cli_running: bool,
    #[serde(default)]
    pub background_only: bool,
    #[serde(default)]
    pub active_adopt_jobs: Vec<String>,
    pub sessions: Vec<profile::LiveSession>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slot_sessions: std::collections::BTreeMap<String, Vec<profile::ActiveSession>>,
}
fn live_sessions_snapshot(
    app_data_dir: Option<&std::path::Path>,
    root_path: &std::path::Path,
    include_sessions: bool,
) -> Result<LiveSessionsSnapshot, String> {
    #[cfg(target_os = "windows")]
    let procs = crate::windows::claude_processes()?;
    #[cfg(not(target_os = "windows"))]
    let procs = if crate::cleaner::identity::processes_running()? {
        crate::cleaner::identity::running_processes()
    } else {
        Vec::new()
    };
    let slot_sessions = app_data_dir
        .map(|dir| orchestrator::slot_sessions_by_record(dir, &procs))
        .unwrap_or_default();
    let default_procs =
        crate::cleaner::identity::filter_non_slot_processes(app_data_dir, procs);
    let running = !default_procs.is_empty();
    let background_only =
        running && default_procs.iter().all(|p| p.role().is_background());
    let active_adopt_jobs = if include_sessions {
        profile::active_adopt_jobs(root_path)
    } else {
        Vec::new()
    };
    let sessions = if include_sessions || running {
        profile::active_sessions_from_processes(root_path, &default_procs)
    } else {
        Vec::new()
    };
    let cli_running = sessions.iter().any(|s| s.entrypoint != "Claude Desktop");
    Ok(LiveSessionsSnapshot {
        running,
        cli_running,
        background_only,
        active_adopt_jobs,
        sessions: if include_sessions {
            sessions
        } else {
            Vec::new()
        },
        slot_sessions: if include_sessions {
            slot_sessions
        } else {
            std::collections::BTreeMap::new()
        },
    })
}
pub(crate) fn new_id() -> Result<String, String> {
    Ok(codec::random::<16>()?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
pub(crate) fn valid_fingerprint(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn name(value: &str) -> Result<String, String> {
    let n = value.trim();
    if n.is_empty() || n.chars().count() > 64 || n.chars().any(char::is_control) {
        Err("身份名称需要 1–64 个字符。".into())
    } else {
        Ok(n.into())
    }
}
fn vault(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "身份保险库无法定位。")?
        .join("identity-vault"))
}
fn state(app: &tauri::AppHandle) -> Result<State, String> {
    state_for(app, true)
}
/// Archives whose opportunistic index/summary repair already ran in this process. A
/// permanently unrepairable archive (corrupt, no config source) would otherwise be
/// decrypted again on every identities_read; any change to the set retries once.
static REPAIR_ATTEMPTED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
fn state_for(app: &tauri::AppHandle, include_sessions: bool) -> Result<State, String> {
    let vault_path = vault(app)?;
    let root_path = crate::cleaner::identity::root()?;
    let mut db = database::Database::open(&vault_path)?;
    let _ = db.prune_orphan_summaries();
    let mut records: Vec<_> = db.records()?.into_iter().filter(|r| !r.empty).collect();
    let mut summaries = db.summaries()?;
    let repair_signature = records
        .iter()
        .filter(|r| {
            r.account_key.is_none()
                || !summaries
                    .get(&r.id)
                    .is_some_and(profile::Summary::has_quota_check)
        })
        .map(|r| format!("{}:{}", r.id, r.archive))
        .collect::<Vec<_>>()
        .join(",");
    let already_attempted = REPAIR_ATTEMPTED
        .lock()
        .map(|last| last.as_deref() == Some(repair_signature.as_str()))
        .unwrap_or(false);
    if !repair_signature.is_empty() && !already_attempted {
        let cleaner = app.state::<crate::cleaner::Cleaner>();
        if let Ok(_write_guard) = cleaner.acquire_write() {
            if let Some(app_dir) = vault_path.parent() {
                if let Ok(_orch_lock) = orchestrator::acquire_orchestrate_lock(app_dir) {
                    let _ = store::Store::open(&vault_path, &root_path);
                    drop(_orch_lock);
                    drop(_write_guard);
                    if let Ok(mut last) = REPAIR_ATTEMPTED.lock() {
                        *last = Some(repair_signature);
                    }
                    let _ = db.prune_orphan_summaries();
                    if let Ok(updated) = db.records() {
                        records = updated.into_iter().filter(|r| !r.empty).collect();
                    }
                    if let Ok(updated) = db.summaries() {
                        summaries = updated;
                    }
                }
            }
        };
    }
    let now_sec = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let active =
        catalog::current_id(&vault_path, &root_path, &db)?.unwrap_or_else(|| "current".into());
    let manual_subs = subscription::read_store(&vault_path);
    let ledger_root = profile::read_ledger_root(&vault_path);
    let web_metadata_root = online::read_metadata_root(&vault_path);
    let mut current = profile::read_live_with_ledger(&root_path, &vault_path, ledger_root.as_ref());
    if include_sessions {
        usage::observe_current(&vault_path, &root_path);
    }
    if current.present && active != "current" && records.iter().any(|r| r.id == active) {
        let live_has_verified_quota = matches!(
            current.quota_source,
            Some(
                crate::quota_core::QuotaSource::ServerAnchor
                    | crate::quota_core::QuotaSource::ResetInferred
            )
        ) || matches!(
            current.quota_5h_source,
            Some(
                crate::quota_core::QuotaSource::ServerAnchor
                    | crate::quota_core::QuotaSource::ResetInferred
            )
        ) || matches!(
            current.quota_7d_source,
            Some(
                crate::quota_core::QuotaSource::ServerAnchor
                    | crate::quota_core::QuotaSource::ResetInferred
            )
        ) || current.quota_no_5h_limit
            || current.quota_5h_rested;
        if live_has_verified_quota || !summaries.contains_key(&active) {
            let mut live_sum = profile::Summary::from_current(&current);
            if live_sum.proxy.is_none() {
                if let Some(prev) = summaries.get(&active) {
                    live_sum.proxy = prev.proxy.clone();
                }
            }
            if summaries.get(&active) != Some(&live_sum) {
                let _ = db.set_summary(&active, &live_sum);
                summaries.insert(active.clone(), live_sum);
            }
        }
    }
    online::apply_parsed_metadata(
        web_metadata_root.as_ref(),
        current.quota_identity.as_deref(),
        &mut current.web,
    );
    profile::apply_web_plan_tier(&mut current.plan, &current.web);
    profile::enforce_plan_quota_limits(current.plan.as_deref(), &mut current.quota_no_5h_limit);
    subscription::apply_manual_with_plan(
        &manual_subs,
        current.quota_identity.as_deref(),
        (active != "current").then_some(active.as_str()),
        &mut current.plan,
        &mut current.quota_no_5h_limit,
        &mut current.web,
        &mut current.subscription_expires_at,
    );
    let saved_map: std::collections::HashMap<String, u64> =
        records.iter().map(|r| (r.id.clone(), r.saved_at)).collect();
    for (id, summary) in summaries.iter_mut() {
        let saved_at = saved_map.get(id).copied().unwrap_or(0);
        profile::apply_parsed_ledger_to_summary(ledger_root.as_ref(), summary, saved_at, now_sec);
        summary.refresh_for_now(now_sec);
        online::apply_parsed_metadata(
            web_metadata_root.as_ref(),
            summary.quota_identity.as_deref(),
            &mut summary.web,
        );
        profile::apply_web_plan_tier(&mut summary.plan, &summary.web);
        profile::enforce_plan_quota_limits(
            summary.plan.as_deref(),
            &mut summary.quota_no_5h_limit,
        );
        summary.subscription_expires_at = None;
        subscription::apply_manual_with_plan(
            &manual_subs,
            summary.quota_identity.as_deref(),
            Some(id.as_str()),
            &mut summary.plan,
            &mut summary.quota_no_5h_limit,
            &mut summary.web,
            &mut summary.subscription_expires_at,
        );
    }
    // Read commands opportunistically repair an interrupted promotion cleanup.
    // Command-owned gates already run their own cleanup; never reverse lock order or run unlocked.
    {
        let cleaner = app.state::<crate::cleaner::Cleaner>();
        if let Ok(_write_guard) = cleaner.acquire_write() {
            if let Some(app_dir) = vault_path.parent() {
                if let Ok(_orch_lock) = orchestrator::acquire_orchestrate_lock(app_dir) {
                    warming::cleanup_promoted(&vault_path, &mut db)?;
                }
            }
        };
    }
    let slot_browser_proxies = vault_path
        .parent()
        .map(|d| crate::browser::bound_slot_browser_proxies(&d.join("browser"), &db, &records))
        .unwrap_or_default();
    let record_id_set: std::collections::HashSet<&str> =
        records.iter().map(|r| r.id.as_str()).collect();
    let mut banned_accounts = banned::load_map(&vault_path);
    banned_accounts.retain(|id, _| record_id_set.contains(id.as_str()));
    let live_sessions = live_sessions_snapshot(vault_path.parent(), &root_path, include_sessions)?;
    Ok(State {
        warming_cards: warming::views(&vault_path, &db)?,
        active_browser_slot: db.browser_slot()?,
        browser: db.browser_link()?,
        browser_warning: app
            .state::<crate::browser::Browser>()
            .warning
            .lock()
            .unwrap()
            .clone(),
        records,
        summaries,
        sessions: live_sessions.sessions,
        slot_sessions: live_sessions.slot_sessions,
        slot_browser_proxies,
        banned_accounts,
        active,
        recovery: db.get("recovery")?,
        running: live_sessions.running,
        cli_running: live_sessions.cli_running,
        background_only: live_sessions.background_only,
        active_adopt_jobs: live_sessions.active_adopt_jobs,
        current,
    })
}
#[tauri::command]
pub async fn identities_read(app: tauri::AppHandle) -> Result<State, String> {
    tauri::async_runtime::spawn_blocking(move || state(&app))
        .await
        .map_err(|_| "身份列表读取被中断。".to_string())?
}
#[tauri::command]
pub async fn identities_live_sessions(app: tauri::AppHandle) -> Result<LiveSessionsSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app.path().app_data_dir().ok();
        let root_path = crate::cleaner::identity::root()?;
        live_sessions_snapshot(app_dir.as_deref(), &root_path, true)
    })
    .await
    .map_err(|_| "实时会话读取被中断。".to_string())?
}
#[tauri::command]
pub async fn identities_stop(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    on_progress: Option<tauri::ipc::JavaScriptChannelId>,
) -> Result<(), String> {
    // Channel 本身不实现 Deserialize；官方可反序列化 ID 在当前 WebView 上绑定后可兼容无通道旧调用。
    let on_progress = on_progress.map(|id| id.channel_on(webview));
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let reporter = Reporter::channel(on_progress);
        reporter.log("stop", "running", "正在结束已识别的 Claude 进程。", 0, None);
        let app_dir = worker.path().app_data_dir().ok();
        let result = crate::cleaner::stop_processes_in(app_dir.as_deref());
        match &result {
            Ok(count) => reporter.log("stop", "ok", "Claude 进程已结束。", *count, Some(*count)),
            Err(error) => reporter.log("stop", "error", error, 0, None),
        }
        result
    })
    .await
    .map_err(|_| "结束进程被中断，请刷新。".to_string())
    .and_then(|r| r)
    .map(|_| ())
}
#[tauri::command]
pub async fn identities_save(
    app: tauri::AppHandle,
    current_name: String,
    policy: Policy,
    on_progress: Channel<Progress>,
) -> Result<State, String> {
    let current_name = name(&current_name)?;
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let reporter = Reporter::channel(Some(on_progress));
        let result = (|| {
            let app_dir = worker
                .path()
                .app_data_dir()
                .map_err(|_| "身份保险库无法定位。".to_string())?;
            {
                let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
                let root = crate::cleaner::identity::root()?;
                crate::cleaner::wait_claude_workspace_handles_released(&root, 600);
                let mut store = store::Store::open(&app_dir.join("identity-vault"), &root)?;
                store.save_current(&current_name, &policy, &reporter)?;
            }
            // Release .orchestrate.lock BEFORE taking Browser::gate to avoid lock-order inversion.
            crate::browser::sync_current_launch_args(&worker);
            state(&worker)
        })();
        if let Err(e) = &result {
            reporter.fail(e);
        }
        result
    })
    .await
    .map_err(|_| "身份备份中断，请重试。".to_string())
    .and_then(|r| r)
}
#[tauri::command]
pub async fn identities_switch(
    app: tauri::AppHandle,
    target_id: String,
    current_name: String,
    policy: Policy,
    recover: bool,
    on_progress: Channel<Progress>,
) -> Result<State, String> {
    let clean_recover = recover && current_name.trim().is_empty();
    let current_name = if clean_recover {
        String::new()
    } else {
        name(&current_name)?
    };
    if target_id != "empty" && !valid_id(&target_id) {
        return Err("身份编号无效。".into());
    }
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let reporter = Reporter::channel(Some(on_progress));
        let result = crate::browser::switch_identity(&worker, &reporter, || {
            let app_dir = worker
                .path()
                .app_data_dir()
                .map_err(|_| "身份保险库无法定位。".to_string())?;
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            let root = crate::cleaner::identity::root()?;
            crate::cleaner::wait_claude_workspace_handles_released(&root, 600);
            let mut store = store::Store::open(&app_dir.join("identity-vault"), &root)?;
            if clean_recover {
                store.recover_clean(&reporter)?;
            } else if recover {
                store.recover(&current_name, &reporter)?;
            } else {
                store.switch(&target_id, &current_name, &policy, &reporter)?;
            }
            Ok(())
        })
        .and_then(|_| state(&worker));
        if let Err(e) = &result {
            reporter.fail(e);
        }
        result
    })
    .await
    .map_err(|_| "身份切换中断；请使用恢复操作。".to_string())
    .and_then(|r| r)
}
#[tauri::command]
pub async fn identities_rename(
    app: tauri::AppHandle,
    id: String,
    value: String,
) -> Result<State, String> {
    if !valid_id(&id) {
        return Err("身份编号无效。".into());
    }
    let value = name(&value)?;
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let app_dir = worker
            .path()
            .app_data_dir()
            .map_err(|_| "身份保险库无法定位。".to_string())?;
        {
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            let db = database::Database::open(&app_dir.join("identity-vault"))?;
            if db.get("recovery")?.is_some() {
                return Err("请先恢复未完成的身份切换。".into());
            }
            db.rename(&id, &value)?;
        }
        state(&worker)
    })
    .await
    .map_err(|_| "身份名称保存被中断。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_delete(
    app: tauri::AppHandle,
    id: String,
    policy: Policy,
    delete_browser: Option<bool>,
    on_progress: Channel<Progress>,
) -> Result<State, String> {
    if id != "current" && !valid_id(&id) {
        return Err("身份编号无效。".into());
    }
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let reporter = Reporter::channel(Some(on_progress));
        let mut deleted_orphan_qi: Option<String> = None;
        let mut app_dir_opt: Option<std::path::PathBuf> = None;
        let action = || {
            let app_dir = worker
                .path()
                .app_data_dir()
                .map_err(|_| "身份保险库无法定位。".to_string())?;
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            let vault_path = app_dir.join("identity-vault");
            let root = crate::cleaner::identity::root()?;
            if id == "current" {
                crate::cleaner::wait_claude_workspace_handles_released(&root, 600);
            }
            let mut store = store::Store::open(&vault_path, &root)?;
            deleted_orphan_qi = store.delete_with_cascade(&id, &policy, &reporter)?;
            app_dir_opt = Some(app_dir);
            Ok(())
        };
        let result = if id == "current" {
            crate::browser::identity_action(&worker, &reporter, action)
        } else {
            crate::browser::delete_saved(&worker, &id, delete_browser.unwrap_or(false), action)
        };
        if result.is_ok() {
            if let (Some(app_dir), Some(qi)) = (app_dir_opt.as_deref(), deleted_orphan_qi.as_deref()) {
                wakeup::sync_banned_identity(&worker, app_dir, Some(qi), true);
            }
        }
        let result = result.and_then(|_| state(&worker));
        if let Err(e) = &result {
            reporter.fail(e);
        }
        result
    })
    .await
    .map_err(|_| "直接删除中断；请刷新检查剩余数据。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_browser(
    app: tauri::AppHandle,
    enabled: bool,
    use_existing: bool,
) -> Result<State, String> {
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let reporter = Reporter::channel(None);
        crate::browser::configure_identity(&worker, &reporter, || {
            let app_dir = worker
                .path()
                .app_data_dir()
                .map_err(|_| "身份保险库无法定位。".to_string())?;
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            let vault_path = app_dir.join("identity-vault");
            let mut db = database::Database::open(&vault_path)?;
            let current =
                catalog::current_id(&vault_path, &crate::cleaner::identity::root()?, &db)?;
            db.configure_browser(enabled, use_existing, current.as_deref())
        })?;
        state(&worker)
    })
    .await
    .map_err(|_| "浏览器联动设置被中断，请刷新。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_sync_browser_proxy(
    app: tauri::AppHandle,
    id: String,
) -> Result<State, String> {
    if !valid_id(&id) {
        return Err("身份编号无效。".into());
    }
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        crate::browser::sync_identity_browser_proxy(&worker, &id)?;
        state(&worker)
    })
    .await
    .map_err(|_| "浏览器代理同步被中断，请刷新。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_apply_active_slot_proxy(app: tauri::AppHandle) -> Result<State, String> {
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let app_dir = worker
            .path()
            .app_data_dir()
            .map_err(|_| "身份保险库无法定位。".to_string())?;
        {
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            let root = crate::cleaner::identity::root()?;
            let mut store = store::Store::open(&app_dir.join("identity-vault"), &root)?;
            store.apply_active_slot_proxy()?;
        }
        state(&worker)
    })
    .await
    .map_err(|_| "代理生效到 CLI 被中断，请刷新。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_set_banned(
    app: tauri::AppHandle,
    id: String,
    banned: bool,
    reason: Option<String>,
    note: Option<String>,
) -> Result<State, String> {
    if !valid_id(&id) {
        return Err("身份编号无效。".into());
    }
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    app.state::<crate::cleaner::Cleaner>().begin_identity_change();
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let app_dir = worker
            .path()
            .app_data_dir()
            .map_err(|_| "身份保险库无法定位。".to_string())?;
        let vault_path = app_dir.join("identity-vault");
        let root_opt = crate::cleaner::identity::root().ok();
        let now_sec = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let quota_identity = {
            let _orch_lock = orchestrator::acquire_orchestrate_lock(&app_dir)?;
            unit_of_work::VaultUnitOfWork::new(Some(&app_dir), &vault_path).cascade_set_banned(
                root_opt.as_deref(),
                &id,
                banned,
                reason.as_deref(),
                note.as_deref(),
                now_sec,
            )?
        };
        wakeup::sync_banned_identity(&worker, &app_dir, quota_identity.as_deref(), banned);
        state(&worker)
    })
    .await
    .map_err(|_| "封禁状态保存被中断，请刷新。".to_string())
    .and_then(|r| r)
}
