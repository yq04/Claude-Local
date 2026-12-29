// [INPUT]: 无头命令行参数（`--driver --sandbox-root <dir>` / `--driver-http <loopback_addr> --sandbox-root <dir>`）、严格隔离的沙箱目录与 stdio/HTTP JSON-RPC 2.0 请求。
// [OUTPUT]: 硬件级宿主防误伤门禁（强制拒绝 `USERPROFILE`/`APPDATA`/`LOCALAPPDATA`/`~/.claude`/真实应用数据目录与系统根路径）、零新依赖 stdio JSON-RPC 行协议与回环 HTTP 服务，暴露 `driver.ping`、`vault.status`、`vault.read`、`orchestrator.status`、`relay.rich_status`、`risk.inspect_mihomo`、`browser.ks_step`、`driver.shutdown`。
// [POS]: Phase 5 真后端离线沙箱验证驱动层；绝不启动 GUI、绝不枚举宿主 `claude.exe` 或读写宿主真实数据。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use crate::{
    browser::kill_switch_fsm::{
        self, FatalReason, FsmAlert, GuardEffect, GuardEvent, GuardState, SlotRouteSpec,
    },
    generated_specs::{PRODUCT_NAME, SPEC_SHA256},
    identities::{
        banned, database::Database, orchestrator, orchestrator::relay_engine, private,
    },
    risk_check::audit_mihomo_yaml_structure,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_RPC_BODY_BYTES: usize = 1024 * 1024;
const SANDBOX_MARKER_FILE: &str = ".claude-local-sandbox";

#[derive(Clone, Debug)]
pub(crate) struct SandboxPaths {
    pub root: PathBuf,
    pub app_data_dir: PathBuf,
    pub vault: PathBuf,
    pub home: PathBuf,
}

fn canonicalize_path(path: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        dunce::canonicalize(path).map_err(|e| format!("driver.sandboxInvalid: {e}"))
    }
    #[cfg(not(windows))]
    {
        fs::canonicalize(path).map_err(|e| format!("driver.sandboxInvalid: {e}"))
    }
}

fn norm_cmp_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    #[cfg(windows)]
    {
        trimmed.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        trimmed.to_string()
    }
}

fn is_same_or_descendant(child: &str, ancestor: &str) -> bool {
    if ancestor.is_empty() {
        return false;
    }
    child == ancestor
        || child
            .strip_prefix(ancestor)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn is_strict_descendant(child: &str, ancestor: &str) -> bool {
    if ancestor.is_empty() {
        return false;
    }
    child
        .strip_prefix(ancestor)
        .is_some_and(|rest| rest.starts_with('/') && rest.len() > 1)
}

fn has_explicit_sandbox_token(path: &Path) -> bool {
    if path.join(SANDBOX_MARKER_FILE).is_file() {
        return true;
    }
    path.components().any(|comp| {
        let low = comp.as_os_str().to_string_lossy().to_ascii_lowercase();
        low.contains("sandbox") || low.contains("claude-local-driver") || low == "tmp"
    })
}

/// Hardware-grade host protection gate: refuses any sandbox root that equals or contains
/// host profile/AppData directories, sits inside host `~/.claude` or real `%APPDATA%/ai.local.claude-local`,
/// is a filesystem root, is a symlink/junction, or is neither under `std::env::temp_dir()` nor an
/// explicitly isolated sandbox directory.
pub(crate) fn validate_sandbox_root(raw: &Path) -> Result<SandboxPaths, String> {
    let meta = fs::symlink_metadata(raw)
        .map_err(|_| "driver.sandboxRejected: sandbox root does not exist".to_string())?;
    if crate::cleaner::linked(&meta) || !meta.is_dir() {
        return Err("driver.sandboxRejected: sandbox root must be a real non-symlink directory".into());
    }
    let canon = canonicalize_path(raw)?;
    if canon.parent().is_none() {
        return Err("driver.sandboxRejected: filesystem root is forbidden".into());
    }
    let canon_norm = norm_cmp_path(&canon);

    let mut host_exact_or_ancestor_forbidden: Vec<PathBuf> = Vec::new();
    let mut host_protected_trees: Vec<PathBuf> = Vec::new();

    for key in [
        "USERPROFILE",
        "HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "PROGRAMDATA",
        "SYSTEMROOT",
        "WINDIR",
    ] {
        if let Some(val) = std::env::var_os(key).filter(|v| !v.is_empty()) {
            let p = PathBuf::from(val);
            let resolved = canonicalize_path(&p).unwrap_or(p);
            if matches!(key, "USERPROFILE" | "HOME") {
                let claude_dir = resolved.join(".claude");
                let claude_res = canonicalize_path(&claude_dir).unwrap_or(claude_dir);
                host_protected_trees.push(claude_res);
            }
            if key == "APPDATA" {
                let real_app = resolved.join("ai.local.claude-local");
                let app_res = canonicalize_path(&real_app).unwrap_or(real_app);
                host_protected_trees.push(app_res);
            }
            host_exact_or_ancestor_forbidden.push(resolved);
        }
    }

    for host in &host_exact_or_ancestor_forbidden {
        let host_norm = norm_cmp_path(host);
        if canon_norm == host_norm || is_same_or_descendant(&host_norm, &canon_norm) {
            return Err(format!(
                "driver.sandboxRejected: sandbox cannot equal or contain host directory ({})",
                host.display()
            ));
        }
    }
    for protected in &host_protected_trees {
        let prot_norm = norm_cmp_path(protected);
        if is_same_or_descendant(&canon_norm, &prot_norm)
            || is_same_or_descendant(&prot_norm, &canon_norm)
        {
            return Err(format!(
                "driver.sandboxRejected: sandbox overlaps protected host Claude tree ({})",
                protected.display()
            ));
        }
    }

    let temp_dir = std::env::temp_dir();
    let temp_canon = canonicalize_path(&temp_dir).unwrap_or(temp_dir);
    let temp_norm = norm_cmp_path(&temp_canon);
    if canon_norm == temp_norm {
        return Err("driver.sandboxRejected: sandbox cannot be the shared temp root itself".into());
    }
    let inside_temp = is_strict_descendant(&canon_norm, &temp_norm);
    if !inside_temp {
        // Outside temp_dir: must NOT reside inside APPDATA/LOCALAPPDATA and must carry an
        // explicit sandbox marker/token so arbitrary user folders can never be targeted.
        for key in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(val) = std::env::var_os(key).filter(|v| !v.is_empty()) {
                let p = PathBuf::from(val);
                let resolved = canonicalize_path(&p).unwrap_or(p);
                let norm = norm_cmp_path(&resolved);
                if is_same_or_descendant(&canon_norm, &norm) {
                    return Err(
                        "driver.sandboxRejected: non-temp sandbox inside AppData is forbidden"
                            .into(),
                    );
                }
            }
        }
        if !has_explicit_sandbox_token(&canon) {
            return Err(
                "driver.sandboxRejected: sandbox must be inside temp_dir or an explicit isolated sandbox directory"
                    .into(),
            );
        }
    }

    let app_data_dir = canon.join("app-data");
    let vault = app_data_dir.join("identity-vault");
    let home = canon.join("home");
    Ok(SandboxPaths {
        root: canon,
        app_data_dir,
        vault,
        home,
    })
}

fn now_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) struct DriverSession {
    sandbox: SandboxPaths,
    ks_state: GuardState,
    shutdown: bool,
}

impl DriverSession {
    pub(crate) fn new(sandbox: SandboxPaths) -> Self {
        Self {
            sandbox,
            ks_state: GuardState::default(),
            shutdown: false,
        }
    }

    fn ensure_sandbox_dirs(&self) -> Result<(), String> {
        private::directory(&self.sandbox.app_data_dir)?;
        private::directory(&self.sandbox.vault)?;
        private::directory(&self.sandbox.home)?;
        Ok(())
    }

    pub(crate) fn handle_rpc_value(&mut self, req: &Value) -> Value {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let Some(method) = req.get("method").and_then(Value::as_str) else {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32600, "message": "missing method" }
            });
        };
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
        match self.dispatch(method, &params) {
            Ok(result) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result,
            }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        }
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, (i32, String)> {
        match method {
            "driver.ping" => Ok(json!({
                "ok": true,
                "product": PRODUCT_NAME,
                "spec_sha256": SPEC_SHA256,
                "sandbox_root": self.sandbox.root.to_string_lossy(),
                "app_data_dir": self.sandbox.app_data_dir.to_string_lossy(),
                "home": self.sandbox.home.to_string_lossy(),
            })),
            "driver.shutdown" => {
                self.shutdown = true;
                Ok(json!({ "ok": true, "shutting_down": true }))
            }
            "vault.status" => self.rpc_vault_status(params),
            "vault.read" => self.rpc_vault_read(),
            "orchestrator.status" => self.rpc_orchestrator_status(params),
            "relay.rich_status" => self.rpc_relay_rich_status(params),
            "risk.inspect_mihomo" => self.rpc_risk_inspect_mihomo(params),
            "browser.ks_step" => self.rpc_browser_ks_step(params),
            _ => Err((-32601, format!("unknown method: {method}"))),
        }
    }

    fn rpc_vault_status(&self, params: &Value) -> Result<Value, (i32, String)> {
        let db_path = self.sandbox.vault.join("identities.sqlite");
        let init = params.get("init").and_then(Value::as_bool).unwrap_or(false);
        if !db_path.exists() && !init {
            return Ok(json!({
                "exists": false,
                "record_count": 0,
                "banned_count": banned::load_ids(&self.sandbox.vault).len(),
            }));
        }
        self.ensure_sandbox_dirs().map_err(|e| (-32000, e))?;
        let db = Database::open(&self.sandbox.vault).map_err(|e| (-32000, e))?;
        let records = db.records().map_err(|e| (-32000, e))?;
        let saved_count = records.iter().filter(|r| !r.empty).count();
        let banned_count = banned::load_ids(&self.sandbox.vault).len();
        let active = db.get("active").map_err(|e| (-32000, e))?;
        let recovery = db.get("recovery").map_err(|e| (-32000, e))?;
        let browser = db.browser_link().map_err(|e| (-32000, e))?;
        let active_browser_slot = db.browser_slot().map_err(|e| (-32000, e))?;
        Ok(json!({
            "exists": true,
            "active": active,
            "recovery": recovery,
            "record_count": saved_count,
            "banned_count": banned_count,
            "browser_enabled": browser.enabled,
            "active_browser_slot": active_browser_slot,
        }))
    }

    fn rpc_vault_read(&self) -> Result<Value, (i32, String)> {
        self.ensure_sandbox_dirs().map_err(|e| (-32000, e))?;
        let db = Database::open(&self.sandbox.vault).map_err(|e| (-32000, e))?;
        let records: Vec<_> = db
            .records()
            .map_err(|e| (-32000, e))?
            .into_iter()
            .filter(|r| !r.empty)
            .collect();
        let summaries = db.summaries().map_err(|e| (-32000, e))?;
        let active = db.get("active").map_err(|e| (-32000, e))?;
        let recovery = db.get("recovery").map_err(|e| (-32000, e))?;
        let browser_link = db.browser_link().map_err(|e| (-32000, e))?;
        let active_browser_slot = db.browser_slot().map_err(|e| (-32000, e))?;
        let banned_ids: Vec<String> = banned::load_ids(&self.sandbox.vault).into_iter().collect();
        Ok(json!({
            "active": active,
            "recovery": recovery,
            "records": records,
            "summaries": summaries,
            "banned_ids": banned_ids,
            "browser_link": browser_link,
            "active_browser_slot": active_browser_slot,
        }))
    }

    fn rpc_orchestrator_status(&self, params: &Value) -> Result<Value, (i32, String)> {
        self.ensure_sandbox_dirs().map_err(|e| (-32000, e))?;
        let now = params
            .get("now_sec")
            .and_then(Value::as_u64)
            .unwrap_or_else(now_sec);
        let threshold_override = params
            .get("threshold_pct")
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok());
        let strategy_override = params.get("strategy").and_then(Value::as_str);
        // Never enumerate host processes from sandbox driver.
        let view = orchestrator::orchestrator_state_with_overrides_in(
            &self.sandbox.app_data_dir,
            &self.sandbox.vault,
            &self.sandbox.home,
            now,
            &[],
            threshold_override,
            strategy_override,
        )
        .map_err(|e| (-32000, e))?;
        serde_json::to_value(&view).map_err(|e| (-32000, e.to_string()))
    }

    fn rpc_relay_rich_status(&self, params: &Value) -> Result<Value, (i32, String)> {
        let now = params
            .get("now_sec")
            .and_then(Value::as_u64)
            .unwrap_or_else(now_sec);
        let accounts: Vec<relay_engine::DashboardAccountRow> =
            if let Some(arr) = params.get("accounts").and_then(Value::as_array) {
                arr.iter()
                    .map(|item| relay_engine::DashboardAccountRow {
                        label: item
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or("account")
                            .to_string(),
                        is_current: item
                            .get("is_current")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        used_5h: item
                            .get("used_5h")
                            .and_then(Value::as_u64)
                            .and_then(|v| u32::try_from(v).ok()),
                        used_7d: item
                            .get("used_7d")
                            .and_then(Value::as_u64)
                            .and_then(|v| u32::try_from(v).ok()),
                        cooldown_remaining_sec: item
                            .get("cooldown_remaining_sec")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        banned: item
                            .get("banned")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    })
                    .collect()
            } else {
                self.ensure_sandbox_dirs().map_err(|e| (-32000, e))?;
                let state = orchestrator::orchestrator_state_in(
                    &self.sandbox.app_data_dir,
                    &self.sandbox.vault,
                    &self.sandbox.home,
                    now,
                    &[],
                )
                .map_err(|e| (-32000, e))?;
                state
                    .accounts
                    .iter()
                    .map(|a| relay_engine::DashboardAccountRow {
                        label: a.name.clone(),
                        is_current: a.is_current,
                        used_5h: a.used_5h.map(u32::from),
                        used_7d: a.used_7d.map(u32::from),
                        cooldown_remaining_sec: a
                            .cooldown_until_sec
                            .map(|until| until.saturating_sub(now))
                            .unwrap_or(0),
                        banned: false,
                    })
                    .collect()
            };
        let last_request_ts_sec = params.get("last_request_ts_sec").and_then(Value::as_u64);
        let input = relay_engine::StatusDashboardInput {
            accounts,
            last_switch_from: params
                .get("last_switch_from")
                .and_then(Value::as_str)
                .map(str::to_string),
            last_switch_to: params
                .get("last_switch_to")
                .and_then(Value::as_str)
                .map(str::to_string),
            last_switch_reason: params
                .get("last_switch_reason")
                .and_then(Value::as_str)
                .map(str::to_string),
            last_switch_age_sec: params.get("last_switch_age_sec").and_then(Value::as_u64),
            last_request_ts_sec,
            now_sec: now,
        };
        let text = relay_engine::format_rich_status_dashboard(&input);
        let prompt_cache = relay_engine::prompt_cache_warmth_label(last_request_ts_sec, now);
        Ok(json!({
            "text": text,
            "prompt_cache": prompt_cache,
        }))
    }

    fn rpc_risk_inspect_mihomo(&self, params: &Value) -> Result<Value, (i32, String)> {
        let Some(yaml) = params.get("yaml").and_then(Value::as_str) else {
            return Err((-32602, "missing string param `yaml`".into()));
        };
        let client_kind = params.get("client_kind").and_then(Value::as_str);
        let audit = audit_mihomo_yaml_structure(yaml, client_kind);
        serde_json::to_value(&audit).map_err(|e| (-32000, e.to_string()))
    }

    fn rpc_browser_ks_step(&mut self, params: &Value) -> Result<Value, (i32, String)> {
        if params.get("reset").and_then(Value::as_bool) == Some(true) {
            self.ks_state = GuardState::default();
        }
        let Some(event_val) = params.get("event") else {
            return Ok(json!({
                "state": serialize_guard_state(&self.ks_state),
                "effects": [],
            }));
        };
        let event = parse_guard_event(event_val)?;
        let effects = kill_switch_fsm::step(&mut self.ks_state, event);
        Ok(json!({
            "state": serialize_guard_state(&self.ks_state),
            "effects": effects.iter().map(serialize_guard_effect).collect::<Vec<_>>(),
        }))
    }
}

fn parse_slot_routes(val: Option<&Value>) -> Vec<SlotRouteSpec> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let slot = item.get("slot")?.as_str()?.to_string();
                    Some(SlotRouteSpec {
                        slot,
                        effective_proxy: item
                            .get("effective_proxy")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        explicit_proxy: item
                            .get("explicit_proxy")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        expected_country: item
                            .get("expected_country")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_string_vec(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_guard_event(v: &Value) -> Result<GuardEvent, (i32, String)> {
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "event.type is required".to_string()))?;
    match kind {
        "set_enabled" => Ok(GuardEvent::SetEnabled(
            v.get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| (-32602, "set_enabled requires boolean `enabled`".to_string()))?,
        )),
        "tick" => Ok(GuardEvent::Tick {
            routes: parse_slot_routes(v.get("routes")),
            tun_active: v.get("tun_active").and_then(Value::as_bool).unwrap_or(false),
            secondary_dns: v
                .get("secondary_dns")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        "tun_recheck" => Ok(GuardEvent::TunRecheck {
            routes: parse_slot_routes(v.get("routes")),
            recheck_slots: parse_string_vec(v.get("recheck_slots")),
            tun_active: v.get("tun_active").and_then(Value::as_bool).unwrap_or(false),
        }),
        "startup_tun_verify_failed" => Ok(GuardEvent::StartupTunVerifyFailed {
            slot: v
                .get("slot")
                .and_then(Value::as_str)
                .ok_or_else(|| (-32602, "missing `slot`".to_string()))?
                .to_string(),
            expected_country: v
                .get("expected_country")
                .and_then(Value::as_str)
                .map(str::to_string),
        }),
        "exit_probe" => {
            let observed = if let Some(err) = v.get("error").and_then(Value::as_str) {
                Err(err.to_string())
            } else if let Some(cc) = v.get("observed_country").and_then(Value::as_str) {
                Ok(cc.to_string())
            } else {
                return Err((
                    -32602,
                    "exit_probe requires `observed_country` or `error`".into(),
                ));
            };
            Ok(GuardEvent::ExitProbe {
                slot: v
                    .get("slot")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "missing `slot`".to_string()))?
                    .to_string(),
                expected_country: v
                    .get("expected_country")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                observed_country: observed,
                is_recheck: v.get("is_recheck").and_then(Value::as_bool).unwrap_or(false),
            })
        }
        "trip_completed" => Ok(GuardEvent::TripCompleted {
            revision: v.get("revision").and_then(Value::as_u64).unwrap_or(0),
            closed_slots: parse_string_vec(v.get("closed_slots")),
            failed_slots: parse_string_vec(v.get("failed_slots")),
        }),
        "rekill_attempted" => Ok(GuardEvent::RekillAttempted {
            revision: v.get("revision").and_then(Value::as_u64).unwrap_or(0),
            slot: v
                .get("slot")
                .and_then(Value::as_str)
                .ok_or_else(|| (-32602, "missing `slot`".to_string()))?
                .to_string(),
            closed: v.get("closed").and_then(Value::as_bool).unwrap_or(false),
        }),
        "prune_running_slots" => Ok(GuardEvent::PruneRunningSlots {
            running_slots: parse_string_vec(v.get("running_slots"))
                .into_iter()
                .collect::<BTreeSet<_>>(),
        }),
        "healthy_launch" => Ok(GuardEvent::HealthyLaunch {
            slot: v
                .get("slot")
                .and_then(Value::as_str)
                .ok_or_else(|| (-32602, "missing `slot`".to_string()))?
                .to_string(),
            target_explicit_proxy: v
                .get("target_explicit_proxy")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            origin_slot_deleted: v
                .get("origin_slot_deleted")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            tun_active: v.get("tun_active").and_then(Value::as_bool).unwrap_or(false),
            observed_country: v
                .get("observed_country")
                .and_then(Value::as_str)
                .map(str::to_string),
            expected_country: v
                .get("expected_country")
                .and_then(Value::as_str)
                .map(str::to_string),
        }),
        "dismiss_verified" => Ok(GuardEvent::DismissVerified {
            revision: v.get("revision").and_then(Value::as_u64).unwrap_or(0),
        }),
        other => Err((-32602, format!("unknown ks event type: {other}"))),
    }
}

fn serialize_fatal_reason(r: &FatalReason) -> Value {
    match r {
        FatalReason::TunDropped { expected_country } => json!({
            "kind": "tun_dropped",
            "reason_code": r.reason_code(),
            "expected_country": expected_country,
        }),
        FatalReason::RestrictedCountry {
            expected_country,
            observed,
        } => json!({
            "kind": "restricted_country",
            "reason_code": r.reason_code(),
            "expected_country": expected_country,
            "observed": observed,
        }),
        FatalReason::CrossCountry { expected, observed } => json!({
            "kind": "cross_country",
            "reason_code": r.reason_code(),
            "expected": expected,
            "observed": observed,
        }),
    }
}

fn serialize_alert(a: &FsmAlert) -> Value {
    json!({
        "revision": a.revision,
        "reason": serialize_fatal_reason(&a.reason),
        "origin_slot": a.origin_slot,
        "closed_slots": a.closed_slots,
        "failed_slots": a.failed_slots,
    })
}

fn serialize_guard_state(state: &GuardState) -> Value {
    match state {
        GuardState::Disabled => json!({ "kind": "disabled" }),
        GuardState::Idle => json!({ "kind": "idle" }),
        GuardState::Monitoring { slots } => json!({
            "kind": "monitoring",
            "slots": slots.keys().cloned().collect::<Vec<_>>(),
        }),
        GuardState::Tripping {
            alert,
            pending_slots,
        } => json!({
            "kind": "tripping",
            "alert": serialize_alert(alert),
            "pending_slots": pending_slots.iter().cloned().collect::<Vec<_>>(),
        }),
        GuardState::Tripped {
            alert,
            residual_slots,
        } => json!({
            "kind": "tripped",
            "alert": serialize_alert(alert),
            "residual_slots": residual_slots.iter().cloned().collect::<Vec<_>>(),
        }),
    }
}

fn serialize_guard_effect(effect: &GuardEffect) -> Value {
    match effect {
        GuardEffect::SchedulePollSecs(secs) => json!({
            "kind": "schedule_poll_secs",
            "secs": secs,
        }),
        GuardEffect::RekillSlots { revision, slots } => json!({
            "kind": "rekill_slots",
            "revision": revision,
            "slots": slots,
        }),
        GuardEffect::RecheckTunAfterDelay { slots } => json!({
            "kind": "recheck_tun_after_delay",
            "slots": slots,
        }),
        GuardEffect::ProbeExitSlots {
            probe_slots,
            startup_tun_verify_slots,
        } => json!({
            "kind": "probe_exit_slots",
            "probe_slots": probe_slots,
            "startup_tun_verify_slots": startup_tun_verify_slots,
        }),
        GuardEffect::RecheckExitAfterDelay {
            slot,
            observed_country,
        } => json!({
            "kind": "recheck_exit_after_delay",
            "slot": slot,
            "observed_country": observed_country,
        }),
        GuardEffect::TripManagedBrowsers { alert } => json!({
            "kind": "trip_managed_browsers",
            "alert": serialize_alert(alert),
        }),
        GuardEffect::PublishCleared => json!({ "kind": "publish_cleared" }),
        GuardEffect::RejectLaunch { reason } => json!({
            "kind": "reject_launch",
            "reason": reason,
        }),
    }
}

pub(crate) fn run_stdio_loop(
    session: &mut DriverSession,
    reader: impl BufRead,
    mut writer: impl Write,
) -> Result<(), String> {
    for line_res in reader.lines() {
        let line = line_res.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.len() > MAX_RPC_BODY_BYTES {
            let err = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32600, "message": "request exceeds 1 MiB limit" }
            });
            writeln!(writer, "{err}").map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
            continue;
        }
        let resp = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => session.handle_rpc_value(&req),
            Err(e) => json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("parse error: {e}") }
            }),
        };
        writeln!(writer, "{resp}").map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
        if session.shutdown {
            break;
        }
    }
    Ok(())
}

fn write_http_json(stream: &mut TcpStream, status: &str, body: &Value) {
    let payload = body.to_string();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{}",
        payload.len(),
        payload
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn handle_http_connection(session: &mut DriverSession, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(stream.try_clone().unwrap_or_else(|_| {
        // Fallback unreachable on valid loopback socket.
        panic!("clone tcp stream failed")
    }));
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        write_http_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "bad request line" }));
        return;
    }
    let (method, path) = (parts[0], parts[1]);
    let mut content_length: usize = 0;
    loop {
        let mut hline = String::new();
        let n = reader.read_line(&mut hline).unwrap_or(0);
        if n == 0 || hline == "\r\n" || hline == "\n" {
            break;
        }
        if let Some((k, v)) = hline.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vl = v.trim();
            if kl == "transfer-encoding" {
                write_http_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "chunked unsupported" }));
                return;
            }
            if kl == "content-length" {
                match vl.parse::<usize>() {
                    Ok(len) if len <= MAX_RPC_BODY_BYTES => content_length = len,
                    _ => {
                        write_http_json(&mut stream, "413 Payload Too Large", &json!({ "ok": false, "error": "body too large" }));
                        return;
                    }
                }
            }
        }
    }
    if method == "GET" && path == "/health" {
        let ping = session.handle_rpc_value(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "driver.ping",
            "params": {}
        }));
        write_http_json(&mut stream, "200 OK", &ping);
        return;
    }
    if method != "POST" || (path != "/rpc" && path != "/") {
        write_http_json(&mut stream, "404 Not Found", &json!({ "ok": false, "error": "not found" }));
        return;
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        write_http_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "incomplete body" }));
        return;
    }
    let resp = match serde_json::from_slice::<Value>(&body) {
        Ok(req) => session.handle_rpc_value(&req),
        Err(e) => json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": { "code": -32700, "message": format!("parse error: {e}") }
        }),
    };
    write_http_json(&mut stream, "200 OK", &resp);
}

pub(crate) fn run_http_server(
    session: &mut DriverSession,
    bind_addr: &str,
    mut ready_writer: impl Write,
) -> Result<(), String> {
    let addr: SocketAddr = bind_addr
        .parse()
        .map_err(|e| format!("driver.invalidBindAddr: {e}"))?;
    if !addr.ip().is_loopback() {
        return Err("driver.nonLoopbackForbidden: --driver-http only allows loopback addresses".into());
    }
    let listener = TcpListener::bind(addr).map_err(|e| format!("driver.bindFailed: {e}"))?;
    let actual = listener
        .local_addr()
        .map_err(|e| format!("driver.localAddrFailed: {e}"))?;
    let banner = json!({
        "schema": 1,
        "ok": true,
        "mode": "driver-http",
        "addr": actual.to_string(),
        "sandbox_root": session.sandbox.root.to_string_lossy(),
    });
    writeln!(ready_writer, "{banner}").map_err(|e| e.to_string())?;
    ready_writer.flush().map_err(|e| e.to_string())?;
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                handle_http_connection(session, stream);
                if session.shutdown {
                    break;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("driver.acceptFailed: {e}")),
        }
    }
    Ok(())
}

pub(crate) fn run_driver(args: &[String]) -> i32 {
    let mut http_bind: Option<String> = None;
    let mut sandbox_raw: Option<String> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--driver-http" => {
                if let Some(addr) = args.get(i + 1) {
                    http_bind = Some(addr.clone());
                    i += 2;
                    continue;
                }
                eprintln!(
                    "{}",
                    json!({ "ok": false, "error": "missing address after --driver-http" })
                );
                return 2;
            }
            "--sandbox-root" => {
                if let Some(dir) = args.get(i + 1) {
                    sandbox_raw = Some(dir.clone());
                    i += 2;
                    continue;
                }
                eprintln!(
                    "{}",
                    json!({ "ok": false, "error": "missing directory after --sandbox-root" })
                );
                return 2;
            }
            _ => i += 1,
        }
    }
    let Some(raw_dir) = sandbox_raw else {
        println!(
            "{}",
            json!({ "ok": false, "error": "driver.missingSandboxRoot: --sandbox-root <dir> is mandatory" })
        );
        return 2;
    };
    let sandbox = match validate_sandbox_root(Path::new(&raw_dir)) {
        Ok(s) => s,
        Err(err) => {
            println!("{}", json!({ "ok": false, "error": err }));
            return 2;
        }
    };
    let mut session = DriverSession::new(sandbox);
    let res = if let Some(bind) = http_bind {
        run_http_server(&mut session, &bind, io::stdout().lock())
    } else {
        run_stdio_loop(&mut session, io::stdin().lock(), io::stdout().lock())
    };
    match res {
        Ok(()) => 0,
        Err(err) => {
            println!("{}", json!({ "ok": false, "error": err }));
            1
        }
    }
}

pub fn headless(args: &[String]) -> Option<i32> {
    let wants_driver = args
        .iter()
        .skip(1)
        .any(|a| a == "--driver" || a == "--driver-http");
    if !wants_driver {
        return None;
    }
    Some(run_driver(args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct TempSandbox(PathBuf);

    impl TempSandbox {
        fn new() -> Self {
            static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "claude-local-driver-test-{}-{}-{}",
                std::process::id(),
                ts,
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempSandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sandbox_gate_rejects_host_profile_appdata_claude_and_temp_root() {
        for key in ["USERPROFILE", "HOME", "APPDATA", "LOCALAPPDATA"] {
            if let Some(val) = std::env::var_os(key).filter(|v| !v.is_empty()) {
                let host = PathBuf::from(val);
                if host.is_dir() {
                    assert!(
                        validate_sandbox_root(&host).is_err(),
                        "host env dir {key} ({}) must be rejected",
                        host.display()
                    );
                }
                if matches!(key, "USERPROFILE" | "HOME") {
                    let claude = host.join(".claude");
                    if claude.is_dir() {
                        assert!(validate_sandbox_root(&claude).is_err());
                    }
                }
                if key == "APPDATA" {
                    let app = host.join("ai.local.claude-local");
                    if app.is_dir() {
                        assert!(validate_sandbox_root(&app).is_err());
                    }
                }
            }
        }
        assert!(
            validate_sandbox_root(&std::env::temp_dir()).is_err(),
            "shared temp_dir root itself must be rejected"
        );
        let ok_sandbox = TempSandbox::new();
        let validated = validate_sandbox_root(&ok_sandbox.0).expect("dedicated temp sandbox ok");
        assert!(validated.app_data_dir.starts_with(&validated.root));
        assert!(validated.home.starts_with(&validated.root));
    }

    #[test]
    fn stdio_json_rpc_roundtrip_covers_all_core_methods() {
        let fx = TempSandbox::new();
        let sandbox = validate_sandbox_root(&fx.0).unwrap();
        let mut session = DriverSession::new(sandbox);

        let requests = [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "driver.ping", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "vault.status", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "vault.read", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "orchestrator.status", "params": { "now_sec": 1_700_000_000u64 } }),
            json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "relay.rich_status",
                "params": {
                    "now_sec": 1_700_000_500u64,
                    "last_request_ts_sec": 1_700_000_440u64,
                    "accounts": [{ "label": "acct-a", "is_current": true, "used_5h": 12, "used_7d": 20, "cooldown_remaining_sec": 0, "banned": false }]
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "risk.inspect_mihomo",
                "params": {
                    "yaml": "tun:\n  enable: true\nrules:\n  - DOMAIN-SUFFIX,anthropic.com,PROXY\n  - MATCH,PROXY\n"
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "browser.ks_step",
                "params": { "reset": true, "event": { "type": "set_enabled", "enabled": true } }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 8,
                "method": "browser.ks_step",
                "params": {
                    "event": {
                        "type": "tick",
                        "tun_active": true,
                        "secondary_dns": false,
                        "routes": [{ "slot": "slot-a", "effective_proxy": "", "explicit_proxy": false, "expected_country": "US" }]
                    }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 9,
                "method": "browser.ks_step",
                "params": {
                    "event": {
                        "type": "startup_tun_verify_failed",
                        "slot": "slot-a",
                        "expected_country": "US"
                    }
                }
            }),
            json!({ "jsonrpc": "2.0", "id": 10, "method": "driver.shutdown", "params": {} }),
        ];

        let input = requests
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let mut out = Vec::new();
        run_stdio_loop(&mut session, Cursor::new(input.as_bytes()), &mut out).unwrap();
        let responses: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(responses.len(), 10);
        assert_eq!(responses[0]["result"]["ok"], Value::Bool(true));
        assert_eq!(responses[0]["result"]["product"], json!(PRODUCT_NAME));
        assert_eq!(responses[1]["result"]["exists"], Value::Bool(false));
        assert!(responses[2]["result"]["records"].is_array());
        assert_eq!(responses[3]["result"]["ok"], Value::Bool(true));
        assert!(responses[4]["result"]["prompt_cache"]
            .as_str()
            .unwrap()
            .starts_with("HOT"));
        assert!(responses[5]["result"]["tun_enabled"].is_boolean());
        assert_eq!(responses[6]["result"]["state"]["kind"], json!("idle"));
        assert_eq!(responses[7]["result"]["state"]["kind"], json!("monitoring"));
        assert_eq!(responses[8]["result"]["state"]["kind"], json!("tripping"));
        assert_eq!(responses[9]["result"]["shutting_down"], Value::Bool(true));
    }

    #[test]
    fn driver_http_loopback_roundtrip_and_non_loopback_rejection() {
        let fx = TempSandbox::new();
        let sandbox = validate_sandbox_root(&fx.0).unwrap();
        let mut bad_session = DriverSession::new(sandbox.clone());
        let mut sink = Vec::new();
        assert!(
            run_http_server(&mut bad_session, "0.0.0.0:0", &mut sink).is_err(),
            "non-loopback bind must be rejected"
        );

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        struct ChannelWriter(std::sync::mpsc::Sender<String>, String);
        impl Write for ChannelWriter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.1.push_str(&String::from_utf8_lossy(buf));
                if let Some(pos) = self.1.find('\n') {
                    let line = self.1[..pos].to_string();
                    let _ = self.0.send(line);
                    self.1.clear();
                }
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let handle = std::thread::spawn(move || {
            let mut session = DriverSession::new(sandbox);
            run_http_server(&mut session, "127.0.0.1:0", ChannelWriter(tx, String::new()))
        });
        let banner_line = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let banner: Value = serde_json::from_str(&banner_line).unwrap();
        let addr = banner["addr"].as_str().unwrap().to_string();

        // GET /health
        let mut s1 = TcpStream::connect(&addr).unwrap();
        s1.write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut raw1 = String::new();
        s1.read_to_string(&mut raw1).unwrap();
        assert!(raw1.starts_with("HTTP/1.1 200 OK"));
        assert!(raw1.contains(PRODUCT_NAME));

        // POST /rpc driver.shutdown
        let body = json!({ "jsonrpc": "2.0", "id": 99, "method": "driver.shutdown", "params": {} })
            .to_string();
        let mut s2 = TcpStream::connect(&addr).unwrap();
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        s2.write_all(req.as_bytes()).unwrap();
        let mut raw2 = String::new();
        s2.read_to_string(&mut raw2).unwrap();
        assert!(raw2.contains("\"shutting_down\":true"));

        handle.join().unwrap().unwrap();
    }
}
