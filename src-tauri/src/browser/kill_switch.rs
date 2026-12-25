// [INPUT]: 受管伴侣浏览器全部运行中资料目录（legacy/profile 与 contexts/*/profile）、各槽位独立 config.json 有效代理/预期国家、本机 TUN/DNS 快照及用户解警/开关动作。
// [OUTPUT]: per-slot 独立追踪、磁盘 `exit-baseline.json` 持久化水合与探活的伴侣浏览器分级熔断守护（消除跨槽位 120s 降级、消除第 0 秒/初始 !tun_active 盲窗并遍历所有待复核 TUN 槽位、首次基线 IP 与运行中 IP 跳变统一执行多源纯净度与基线 ASN 复核 `classify_kill_switch_exit_violation_with_ack`，支持单槽位 IP 精准放行 `acknowledged_purity_ip` 与 `browser_kill_switch_acknowledge_purity` 以允许用户对非受限区指定 IP 确认继续使用并同步更新基线，同时保持 TUN 掉线/受限区/跨国/未确认新 IP/ASN 漂移强熔断且显式代理纯净度告警仅关闭违规槽位不连坐其他健康槽位）；触发时按 `SlotGate(字典序) < Browser::gate` 关闭目标/受管资料并在 `WM_CLOSE` 超时后升级至 5 重校验 `terminate_browser_profile_tree` 强杀兜底、禁止未确认退出前清除残留且维持 `triggered=true` 与 `failed_slots` 并在 `failed_slots` 非空时严格保持 3s 重杀；告警态重开经 `ensure_launch_route_healthy_when_triggered` 无条件核验 TUN 与真实出口健康（对齐 `evaluate_dismiss_probe_with_ack` 含多源纯净度与 `expected_country`），健康探针绑定 `clear_alert()` 与 `browser_kill_switch_dismiss` 及全启动入口 `notify_browser_activity()`。
// [POS]: 伴侣浏览器运行期强熔断守护；无受管浏览器运行时 60s 空闲退避并由活动信号即时唤醒，绝不触碰 claude.exe 或系统其他 Chrome。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tauri::{Emitter, Manager};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotKillSwitchAlert {
    pub reason_code: String,
    pub expected_country: Option<String>,
    pub observed_country: Option<String>,
    pub triggered_at: u64,
    pub observed_ip: Option<String>,
    pub closed_slots: Vec<String>,
    pub failed_slots: Vec<String>,
    #[serde(skip)]
    revision: u64,
    #[serde(skip)]
    closing: bool,
    #[serde(skip)]
    probe_slot: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KillSwitchState {
    pub enabled: bool,
    pub triggered: bool,
    pub reason_code: Option<String>, // "tun_dropped" | "country_drift" | "exit_datacenter" | "exit_broadcast" | "exit_non_residential" | "exit_asn_drift"
    pub expected_country: Option<String>,
    pub observed_country: Option<String>,
    pub triggered_at: Option<u64>,
    pub closed_slots: Vec<String>,
    #[serde(default)]
    pub failed_slots: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggered_slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_ip: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slot_alerts: BTreeMap<String, SlotKillSwitchAlert>,
    #[serde(skip)]
    global_alert: Option<SlotKillSwitchAlert>,
}

impl Default for KillSwitchState {
    fn default() -> Self {
        Self {
            enabled: true,
            triggered: false,
            reason_code: None,
            expected_country: None,
            observed_country: None,
            triggered_at: None,
            closed_slots: Vec::new(),
            failed_slots: Vec::new(),
            triggered_slot: None,
            observed_ip: None,
            slot_alerts: BTreeMap::new(),
            global_alert: None,
        }
    }
}

impl KillSwitchState {
    fn alert(&self, slot: Option<&str>) -> Option<&SlotKillSwitchAlert> {
        match slot {
            Some(slot) => self.slot_alerts.get(slot),
            None => self.global_alert.as_ref(),
        }
    }

    fn alert_mut(&mut self, slot: Option<&str>) -> Option<&mut SlotKillSwitchAlert> {
        match slot {
            Some(slot) => self.slot_alerts.get_mut(slot),
            None => self.global_alert.as_mut(),
        }
    }

    fn sync_projection(&mut self) {
        let (slot, alert) = if let Some(alert) = &self.global_alert {
            (None, Some(alert))
        } else if let Some((slot, alert)) = self.slot_alerts.first_key_value() {
            (Some(slot.clone()), Some(alert))
        } else {
            (None, None)
        };
        self.triggered = alert.is_some();
        self.triggered_slot = slot;
        self.reason_code = alert.map(|a| a.reason_code.clone());
        self.expected_country = alert.and_then(|a| a.expected_country.clone());
        self.observed_country = alert.and_then(|a| a.observed_country.clone());
        self.triggered_at = alert.map(|a| a.triggered_at);
        self.observed_ip = alert.and_then(|a| a.observed_ip.clone());
        self.closed_slots = alert.map_or_else(Vec::new, |a| a.closed_slots.clone());
        self.failed_slots = alert.map_or_else(Vec::new, |a| a.failed_slots.clone());
    }

    fn put_alert(&mut self, slot: Option<String>, alert: SlotKillSwitchAlert) {
        if let Some(slot) = slot {
            self.slot_alerts.insert(slot, alert);
        } else {
            self.global_alert = Some(alert);
        }
        self.sync_projection();
    }

    fn prune_exited_failed_slots<'a>(
        &mut self,
        running_slots: impl IntoIterator<Item = &'a str>,
    ) -> bool {
        let running: std::collections::BTreeSet<&str> = running_slots.into_iter().collect();
        let mut changed = false;
        let prune_alert = |alert: &mut SlotKillSwitchAlert, changed: &mut bool| {
            if alert.closing || alert.failed_slots.is_empty() {
                return;
            }
            let mut remaining = Vec::with_capacity(alert.failed_slots.len());
            for slot in alert.failed_slots.drain(..) {
                if running.contains(slot.as_str()) {
                    remaining.push(slot);
                } else {
                    *changed = true;
                    if !alert.closed_slots.contains(&slot) {
                        alert.closed_slots.push(slot);
                    }
                }
            }
            alert.failed_slots = remaining;
        };
        if let Some(alert) = self.global_alert.as_mut() {
            prune_alert(alert, &mut changed);
        }
        for alert in self.slot_alerts.values_mut() {
            prune_alert(alert, &mut changed);
        }
        if changed {
            self.sync_projection();
        }
        changed
    }

    fn clear_healthy_launch_alerts(&mut self, slot: &str) -> bool {
        let mut changed = false;
        if let Some(rev) = self
            .slot_alerts
            .get(slot)
            .filter(|a| !a.closing && a.failed_slots.is_empty())
            .map(|a| a.revision)
        {
            changed |= self.remove_alert(Some(slot), rev);
        }
        if let Some(rev) = self
            .global_alert
            .as_ref()
            .filter(|a| !a.closing && a.failed_slots.is_empty())
            .map(|a| a.revision)
        {
            changed |= self.remove_alert(None, rev);
        }
        changed
    }

    fn remove_alert(&mut self, slot: Option<&str>, revision: u64) -> bool {
        if !self.alert(slot).is_some_and(|a| a.revision == revision && !a.closing) {
            return false;
        }
        if let Some(slot) = slot {
            self.slot_alerts.remove(slot);
        } else {
            self.global_alert = None;
        }
        self.sync_projection();
        true
    }
}

pub fn is_acknowledgeable_exit_reason(reason_code: &str) -> bool {
    matches!(
        reason_code,
        "exit_non_residential" | "exit_broadcast" | "exit_datacenter" | "exit_asn_drift"
    )
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
pub fn apply_trigger(
    state: &mut KillSwitchState,
    reason_code: &str,
    expected_country: Option<String>,
    observed_country: Option<String>,
    closed_slots: Vec<String>,
    timestamp: u64,
) {
    apply_trigger_with_failures(
        state,
        reason_code,
        expected_country,
        observed_country,
        closed_slots,
        Vec::new(),
        timestamp,
    );
}

#[cfg(test)]
pub fn apply_trigger_with_failures(
    state: &mut KillSwitchState,
    reason_code: &str,
    expected_country: Option<String>,
    observed_country: Option<String>,
    closed_slots: Vec<String>,
    failed_slots: Vec<String>,
    timestamp: u64,
) {
    state.put_alert(None, SlotKillSwitchAlert {
        reason_code: reason_code.into(),
        expected_country,
        observed_country,
        triggered_at: timestamp.max(1),
        observed_ip: None,
        closed_slots,
        failed_slots,
        revision: 0,
        closing: false,
        probe_slot: None,
    });
}

fn apply_clear_alert(state: &mut KillSwitchState) -> bool {
    let changed = state.triggered;
    state.global_alert = None;
    state.slot_alerts.clear();
    state.sync_projection();
    changed
}

pub fn tint_rgba_alert_red(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        if px[3] > 32 {
            px[0] = 220;
            px[1] = 38;
            px[2] = 38;
        }
    }
}

pub(crate) fn update_tray_alert(app: &tauri::AppHandle, alert: bool) {
    let Some(tray) = app.tray_by_id("main") else {
        return;
    };
    if alert {
        if let Some(icon) = app.default_window_icon() {
            let mut rgba = icon.rgba().to_vec();
            tint_rgba_alert_red(&mut rgba);
            let _ = tray.set_icon(Some(tauri::image::Image::new_owned(
                rgba,
                icon.width(),
                icon.height(),
            )));
        }
        let _ = tray.set_tooltip(Some("Claude-Local - 伴侣浏览器断线保护已触发"));
    } else {
        let _ = tray.set_icon(app.default_window_icon().cloned());
        let _ = tray.set_tooltip(Some("Claude-Local"));
    }
}

fn publish_alert_state(app: &tauri::AppHandle, snapshot: &KillSwitchState) {
    update_tray_alert(app, snapshot.triggered);
    let _ = app.emit("kill-switch-state", snapshot);
}

pub(crate) fn clear_slot_alert_after_probe(app: &tauri::AppHandle, slot: &str) {
    let state = app.state::<super::Browser>();
    let (slot_alert, global_alert) = {
        let ks = state.kill_switch.lock().unwrap();
        let scoped = ks.alert(Some(slot)).cloned();
        let global = ks
            .global_alert
            .as_ref()
            .filter(|a| a.probe_slot.as_deref() == Some(slot))
            .cloned();
        (scoped, global)
    };
    let root = super::root(app).ok();
    let failed_still_running = |failed: &[String]| -> bool {
        if failed.is_empty() {
            return false;
        }
        let Some(root) = root.as_deref() else {
            return true;
        };
        failed.iter().any(|s| {
            super::workspaces::slot_path(root, s)
                .and_then(|scope| super::profile::running_uncached(&scope.join("profile")))
                .map_or(true, |running| running)
        })
    };
    let mut changed = false;
    if let Some(alert) = slot_alert {
        if !failed_still_running(&alert.failed_slots) {
            let mut ks = state.kill_switch.lock().unwrap();
            changed |= ks.remove_alert(Some(slot), alert.revision);
        }
    }
    if let Some(alert) = global_alert {
        if !failed_still_running(&alert.failed_slots) {
            let mut ks = state.kill_switch.lock().unwrap();
            changed |= ks.remove_alert(None, alert.revision);
        }
    }
    if changed {
        let ks = state.kill_switch.lock().unwrap();
        publish_alert_state(app, &ks);
    }
}

pub(crate) fn on_managed_browser_spawned(app: &tauri::AppHandle, slot: &str, route_healthy: bool) {
    notify_browser_activity();
    if route_healthy {
        let state = app.state::<super::Browser>();
        let mut ks = state.kill_switch.lock().unwrap();
        if ks.clear_healthy_launch_alerts(slot) {
            publish_alert_state(app, &ks);
        }
    }
}

pub(crate) fn slot_expected_country(
    root: Option<&Path>,
    slot: Option<&str>,
    config: &super::config::Config,
    machine: &super::config::Machine,
) -> Option<String> {
    let registered = root
        .zip(slot)
        .and_then(|(r, s)| resolve_slot_registered_country(r, s));
    let fallback = if config.follow_machine {
        config
            .region(machine)
            .map(|r| r.country.to_string())
            .or_else(|| crate::regions::timezone_country(&machine.timezone).map(str::to_string))
            .filter(|cc| !crate::regions::is_unsupported_exit_country(cc))
    } else {
        config
            .region(machine)
            .map(|r| r.country.to_string())
            .or_else(|| crate::regions::timezone_country(&config.timezone).map(str::to_string))
            .filter(|cc| !crate::regions::is_unsupported_exit_country(cc))
    };
    registered.or(fallback)
}

pub(crate) fn evaluate_triggered_launch_route(
    has_residual_failed_profiles: bool,
    config: &super::config::Config,
    tun_active: bool,
    exit_probe: Option<&super::network::Exit>,
    expected_country: Option<&str>,
) -> Result<(), String> {
    if has_residual_failed_profiles {
        return Err("断线保护处于告警状态，仍有受管浏览器进程未关闭，已阻止启动。".into());
    }
    let tun_mode = config.proxy.trim().is_empty();
    if tun_mode && !tun_active {
        return Err("断线保护处于告警状态，当前未检测到活跃 TUN 通道，已阻止启动。".into());
    }
    if !evaluate_dismiss_probe_with_ack(
        false,
        tun_mode && !tun_active,
        exit_probe,
        expected_country,
        config.acknowledged_purity_ip.as_deref(),
    ) {
        if let Some(exit) = exit_probe {
            let purity_ack = !crate::regions::is_unsupported_exit_country(&exit.country)
                && super::config::ip_matches_acknowledged(
                    config.acknowledged_purity_ip.as_deref(),
                    &exit.ip,
                );
            if !purity_ack {
                if let Some(reason) = super::network::exit_purity_risk_reason(exit) {
                    return Err(match reason {
                        "broadcast" => {
                            "断线保护处于告警状态，当前出口仍为商业租赁/广播段 IP，已阻止启动。"
                                .into()
                        }
                        "non_residential" | "dirty_subnet" | "rir_geo_mismatch" => {
                            "断线保护处于告警状态，当前出口未通过多源家宽纯净度核验，已阻止启动。"
                                .into()
                        }
                        _ => {
                            "断线保护处于告警状态，当前出口仍为机房/数据中心网络，已阻止启动。"
                                .into()
                        }
                    });
                }
            }
            let obs = exit.country.trim();
            if crate::regions::is_unsupported_exit_country(obs) {
                return Err("browser.error.unsupportedExitCountry".into());
            }
            if let Some(exp) = expected_country.map(str::trim).filter(|s| !s.is_empty()) {
                if !obs.eq_ignore_ascii_case(exp) {
                    return Err(
                        "断线保护处于告警状态，当前出口国家与预期地区不一致，已阻止启动。".into(),
                    );
                }
            }
        }
        return Err("断线保护处于告警状态，出口健康复核未通过，已阻止启动。".into());
    }
    Ok(())
}

pub(crate) fn ensure_launch_route_healthy_when_triggered(
    app: &tauri::AppHandle,
    slot: Option<&str>,
    config: &super::config::Config,
    machine: &super::config::Machine,
) -> Result<(), String> {
    let state = app.state::<super::Browser>();
    let (global, scoped) = {
        let ks = state.kill_switch.lock().unwrap();
        (ks.global_alert.clone(), slot.and_then(|slot| ks.slot_alerts.get(slot).cloned()))
    };
    if global.is_none() && scoped.is_none() {
        return Ok(());
    }
    super::config::invalidate_exit_country_cache(None);
    let root = super::root(app).ok();
    let alerts = global.iter().chain(scoped.iter());
    if alerts.clone().any(|a| a.closing) {
        return Err("断线保护正在关闭受管浏览器，请稍后重试。".into());
    }
    let failed: Vec<_> = alerts.flat_map(|a| a.failed_slots.iter()).collect();
    let has_residual_failed = !failed.is_empty()
        && root.as_deref().is_some_and(|r| {
            running_managed_profiles(r)
                .iter()
                .any(|(s, _)| failed.contains(&s))
        });
    if has_residual_failed {
        return Err("断线保护处于告警状态，仍有受管浏览器进程未关闭，已阻止启动。".into());
    }
    let tun_mode = config.proxy.trim().is_empty();
    let global_tun_drop = global.as_ref().is_some_and(|a| a.reason_code == "tun_dropped");
    let tun_active = if tun_mode || global_tun_drop {
        crate::risk_check::system_tun_and_dns_status().0
    } else {
        super::config::preflight_loopback_proxy(&config.proxy)?;
        true
    };
    if (tun_mode || global_tun_drop) && !tun_active {
        return Err("断线保护处于告警状态，当前未检测到活跃 TUN 通道，已阻止启动。".into());
    }
    if let Some(alert) = global.as_ref() {
        let origin = resolve_recovery_slot(app, None, alert)?;
        if Some(origin.as_str()) != slot {
            let route = recovery_route(app, &origin, alert)?;
            let proxy = route.route.effective_proxy.clone();
            let exit = super::config::block_on_exit_probe(async move {
                super::network::probe_fresh(&proxy).await
            })
            .and_then(Result::ok);
            if !recovery_exit_is_healthy(alert, &route, exit.as_ref()) {
                return Err("断线保护处于全局告警状态，触发槽位出口复核未通过。".into());
            }
        }
    }
    let expected_country = global.as_ref().filter(|alert| alert.reason_code == "country_drift")
        .filter(|alert| alert.probe_slot.as_deref() == slot)
        .and_then(|alert| alert.expected_country.clone())
        .or_else(|| slot_expected_country(root.as_deref(), slot, config, machine));
    let probe_proxy = config.proxy.trim().to_string();
    let mut effective_config = config.clone();
    if global.as_ref().is_some_and(|alert| !is_acknowledgeable_exit_reason(&alert.reason_code)) {
        effective_config.acknowledged_purity_ip = None;
    }
    let exit_probe = super::config::block_on_exit_probe(async move {
        super::network::probe_fresh(&probe_proxy).await
    })
    .and_then(Result::ok);
    evaluate_triggered_launch_route(
        has_residual_failed,
        &effective_config,
        tun_active,
        exit_probe.as_ref(),
        expected_country.as_deref(),
    )?;
    if let (Some(root), Some(slot), Some(exit)) = (root.as_deref(), slot, exit_probe.as_ref()) {
        let scope = super::workspaces::slot_path(root, slot)?;
        let baseline = super::workspaces::load_slot_exit_baseline(root, &scope);
        if scoped.iter().chain(global.iter().filter(|a| a.probe_slot.as_deref() == Some(slot)))
            .any(|alert| !asn_recovery_is_verified(Some(alert), exit, baseline.as_ref())) {
            return Err("断线保护处于告警状态，当前出口 ASN 尚未通过复核。".into());
        }
    }
    super::config::preflight_browser_launch_policy(config, machine, true)
}

pub(crate) fn running_managed_profiles(root: &Path) -> Vec<(String, PathBuf)> {
    let mut candidates = Vec::new();
    let legacy = root.join("profile");
    if super::profile::check_path(root, &legacy).is_ok() && legacy.is_dir() {
        candidates.push(("legacy".to_string(), legacy));
    }
    let contexts = root.join("contexts");
    if let Ok(entries) = fs::read_dir(&contexts) {
        for item in entries.flatten() {
            let Some(slot) = item.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !crate::identities::browser_link::valid_slot(&slot) || slot == "legacy" {
                continue;
            }
            let profile_dir = item.path().join("profile");
            if super::profile::check_path(root, &profile_dir).is_ok() && profile_dir.is_dir() {
                candidates.push((slot, profile_dir));
            }
        }
    }
    let mut running = filter_running_profiles(candidates);
    running.sort_by(|a, b| a.0.cmp(&b.0));
    running
}

/// Windows: one batched Toolhelp snapshot for every candidate profile (cached Chrome probes).
#[cfg(windows)]
fn filter_running_profiles(candidates: Vec<(String, PathBuf)>) -> Vec<(String, PathBuf)> {
    if candidates.is_empty() {
        return candidates;
    }
    let paths: Vec<PathBuf> = candidates.iter().map(|(_, p)| p.clone()).collect();
    let Ok(flags) = crate::windows::running_chrome_profiles(&paths) else {
        return Vec::new();
    };
    candidates
        .into_iter()
        .zip(flags)
        .filter_map(|(item, running)| running.then_some(item))
        .collect()
}

#[cfg(not(windows))]
fn filter_running_profiles(candidates: Vec<(String, PathBuf)>) -> Vec<(String, PathBuf)> {
    candidates
        .into_iter()
        .filter(|(_, p)| super::profile::running(p).unwrap_or(false))
        .collect()
}

// ----- 受管浏览器启动唤醒：空闲 60s 退避期间也能立即进入 15s 守护节奏 -----
static BROWSER_ACTIVITY: std::sync::OnceLock<std::sync::Arc<tokio::sync::Notify>> =
    std::sync::OnceLock::new();

fn browser_activity() -> std::sync::Arc<tokio::sync::Notify> {
    BROWSER_ACTIVITY
        .get_or_init(|| std::sync::Arc::new(tokio::sync::Notify::new()))
        .clone()
}

/// Call after launching any managed/companion browser so the idle monitor wakes immediately.
pub(crate) fn notify_browser_activity() {
    browser_activity().notify_one();
}

const ACTIVE_POLL: Duration = Duration::from_secs(15);
const IDLE_POLL: Duration = Duration::from_secs(60);

/// 15s while any managed browser runs; 60s backoff when none run.
pub fn monitor_poll_interval(running_managed: usize) -> Duration {
    if running_managed == 0 {
        IDLE_POLL
    } else {
        ACTIVE_POLL
    }
}

/// Sleep for `interval`, returning early when a browser launch is signalled.
async fn wait_for_next_tick(interval: Duration) {
    let notify = browser_activity();
    let _ = tokio::time::timeout(interval, notify.notified()).await;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct QuitManagedOutcome {
    pub closed_slots: Vec<String>,
    pub failed_slots: Vec<String>,
}

fn force_quit_with_hooks(
    graceful: impl FnOnce() -> Result<(), String>,
    is_running: impl Fn() -> Result<bool, String>,
    force_kill: impl FnOnce() -> Result<bool, String>,
) -> Result<(), String> {
    let graceful_res = graceful();
    if graceful_res.is_ok() && matches!(is_running(), Ok(false)) {
        return Ok(());
    }
    let _ = force_kill()?;
    match is_running() {
        Ok(false) => Ok(()),
        Ok(true) => Err("受管浏览器资料在强制终止后仍在运行。".into()),
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn unix_terminate_profile(profile_dir: &Path) -> Result<bool, String> {
    let lock_path = profile_dir.join("SingletonLock");
    let mut killed = false;
    if let Ok(target) = fs::read_link(&lock_path) {
        if let Some(pid_str) = target
            .to_string_lossy()
            .rsplit('-')
            .next()
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            if let Ok(pid) = pid_str.parse::<u32>() {
                if pid > 1 && pid != std::process::id() {
                    let _ = std::process::Command::new("kill")
                        .args(["-KILL", &pid.to_string()])
                        .status();
                    killed = true;
                }
            }
        }
    }
    for _ in 0..30 {
        if !super::profile::running_uncached(profile_dir)? {
            return Ok(killed);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if super::profile::running_uncached(profile_dir)? {
        return Err("无法强制终止 Unix 浏览器进程。".into());
    }
    Ok(killed)
}

fn force_quit_managed_profile(app: &tauri::AppHandle, profile_dir: &Path) -> Result<(), String> {
    let expected_exe = {
        #[cfg(windows)]
        {
            super::engine(app).ok().map(|e| super::binary(&e))
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            None::<PathBuf>
        }
    };
    force_quit_with_hooks(
        || super::profile::quit(profile_dir),
        || super::profile::running_uncached(profile_dir),
        || {
            #[cfg(windows)]
            {
                crate::windows::terminate_browser_profile_tree(
                    profile_dir,
                    expected_exe.as_deref(),
                )
            }
            #[cfg(not(windows))]
            {
                let _ = expected_exe;
                unix_terminate_profile(profile_dir)
            }
        },
    )
}

fn quit_all_managed_profiles(
    app: &tauri::AppHandle,
    should_close: impl Fn() -> bool,
) -> QuitManagedOutcome {
    let state = app.state::<super::Browser>();
    let Ok(root) = super::root(app) else {
        return QuitManagedOutcome::default();
    };
    let perform_quit = || -> Result<QuitManagedOutcome, String> {
        if !should_close() {
            return Ok(QuitManagedOutcome::default());
        }
        let profiles = running_managed_profiles(&root);
        let mut outcome = QuitManagedOutcome {
            closed_slots: Vec::with_capacity(profiles.len()),
            failed_slots: Vec::new(),
        };
        for (slot, profile_dir) in profiles {
            if force_quit_managed_profile(app, &profile_dir).is_ok() {
                let scope = profile_dir.parent().unwrap_or(&root);
                state.last_observations.lock().unwrap().remove(&slot);
                state.clear_launched_config(scope, &slot);
                state.invalidate_slot_sessions(&slot);
                outcome.closed_slots.push(slot);
            } else {
                outcome.failed_slots.push(slot);
            }
        }
        if outcome.failed_slots.is_empty() {
            *state.host.lock().unwrap() = None;
            super::renew_session(app);
        }
        Ok(outcome)
    };

    state.with_slots_then_gate(
        || Ok(running_managed_profiles(&root).into_iter().map(|(slot, _)| slot).collect()),
        perform_quit,
    ).unwrap_or_else(|_| QuitManagedOutcome {
        closed_slots: Vec::new(),
        failed_slots: running_managed_profiles(&root).into_iter().map(|(slot, _)| slot).collect(),
    })
}

fn quit_managed_slot(
    app: &tauri::AppHandle,
    slot: &str,
    should_close: impl Fn() -> bool,
) -> QuitManagedOutcome {
    let failed = || QuitManagedOutcome { closed_slots: Vec::new(), failed_slots: vec![slot.to_string()] };
    let state = app.state::<super::Browser>();
    let Ok(root) = super::root(app) else {
        return failed();
    };
    state.with_slot_then_gate(
        || Ok(slot.to_string()),
        |_| {
            let mut outcome = QuitManagedOutcome::default();
            if !should_close() {
                return Ok(outcome);
            }
            let scope = super::workspaces::slot_path(&root, slot)?;
            let profile_dir = scope.join("profile");
            super::profile::check_path(&root, &profile_dir)?;
            if profile_dir.is_dir() && super::profile::running_uncached(&profile_dir)? {
                if force_quit_managed_profile(app, &profile_dir).is_ok() {
                    state.last_observations.lock().unwrap().remove(slot);
                    state.clear_launched_config(&scope, slot);
                    state.invalidate_slot_sessions(slot);
                    outcome.closed_slots.push(slot.to_string());
                } else {
                    outcome.failed_slots.push(slot.to_string());
                }
            }
            if outcome.failed_slots.is_empty() && running_managed_profiles(&root).is_empty() {
                *state.host.lock().unwrap() = None;
                super::renew_session(app);
            }
            Ok(outcome)
        },
    ).unwrap_or_else(|_| failed())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningSlotRoute {
    pub slot: String,
    pub effective_proxy: String,
    pub explicit_proxy: bool,
    pub expected_country: Option<String>,
    pub acknowledged_purity_ip: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlotMonitorState {
    pub tick_count: u64,
    pub last_route: Option<(bool, bool, String)>,
    pub tun_baseline_active: bool,
    pub tun_drop_streak: u32,
    pub drift_streak: u32,
    pub baseline_ip: Option<String>,
    pub baseline_ip_verified: bool,
    pub baseline_asn: Option<String>,
    pub baseline_city: Option<String>,
    pub baseline_country: Option<String>,
    pub baseline_rir: Option<String>,
    pub baseline_loaded_from_disk: bool,
}

#[cfg(test)]
pub fn classify_kill_switch_exit_violation(
    exit: &super::network::Exit,
    baseline: Option<&super::network::ExitBaseline>,
) -> Option<&'static str> {
    classify_kill_switch_exit_violation_with_ack(exit, baseline, None)
}

pub fn classify_kill_switch_exit_violation_with_ack(
    exit: &super::network::Exit,
    baseline: Option<&super::network::ExitBaseline>,
    acknowledged_purity_ip: Option<&str>,
) -> Option<&'static str> {
    let purity_acknowledged = !crate::regions::is_unsupported_exit_country(&exit.country)
        && super::config::ip_matches_acknowledged(acknowledged_purity_ip, &exit.ip);
    if !purity_acknowledged {
        if exit.is_broadcast == Some(true) {
            return Some("exit_broadcast");
        }
        if exit.is_residential == Some(false)
            || exit.subnet_proxy_count.is_some_and(|n| n > 0)
            || super::network::has_rir_geo_conflict(&exit.country, exit.rir.as_deref())
        {
            return Some("exit_non_residential");
        }
        if super::network::is_hard_datacenter_exit(exit) {
            return Some("exit_datacenter");
        }
    }
    if let Some(base) = baseline {
        let base_asn = super::network::parse_asn_number(base.asn.as_deref());
        let obs_asn = super::network::parse_asn_number(exit.asn.as_deref())
            .or_else(|| super::network::parse_asn_number(Some(&exit.isp)));
        if let (Some(b), Some(o)) = (base_asn, obs_asn) {
            if b != o {
                return Some("exit_asn_drift");
            }
        }
    }
    None
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlotsTickPlan {
    pub trigger_tun_dropped: Option<Option<String>>,
    pub recheck_tun_slots: Vec<String>,
    pub startup_tun_verify_slots: Vec<String>,
    pub probe_exit_slots: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IpObservation {
    Unchanged,
    InitialBaseline(String),
    Changed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonitorTracker {
    pub slot_states: std::collections::BTreeMap<String, SlotMonitorState>,
    pub tun_baseline_active: bool,
    pub tun_drop_streak: u32,
    pub country_drift_streak: u32,
    pub slot_drift_streaks: std::collections::BTreeMap<String, u32>,
    pub slot_baseline_ips: std::collections::BTreeMap<String, String>,
    pub tick_count: u64,
    pub last_local_net: Option<(bool, bool, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExitProbeAction {
    Healthy,
    IgnoredTransientError,
    RecheckExitAfterDelay { observed_country: String },
    TriggerCountryDrift {
        expected_country: String,
        observed_country: String,
    },
}

impl MonitorTracker {
    pub fn reset(&mut self) {
        self.slot_states.clear();
        self.tun_baseline_active = false;
        self.tun_drop_streak = 0;
        self.country_drift_streak = 0;
        self.slot_drift_streaks.clear();
        self.slot_baseline_ips.clear();
        self.tick_count = 0;
        self.last_local_net = None;
    }

    /// Per-slot 独立追踪：
    /// - 显式代理槽位永远保持第 0 秒基线 + 每 2 tick（30s）独立探测，绝不被同机运行的 TUN 槽位降级为 120s；
    /// - TUN 槽位保持第 0 秒基线 + 每 8 tick（120s）独立探测；
    /// - 若 TUN 槽位启动首轮即处于 `!tun_active`，将其纳入 `startup_tun_verify_slots` 与 `probe_exit_slots` 消除初始盲窗。
    pub fn on_slots_tick(
        &mut self,
        enabled: bool,
        routes: &[RunningSlotRoute],
        tun_active: bool,
        secondary_dns_active: bool,
    ) -> SlotsTickPlan {
        if !enabled || routes.is_empty() {
            self.reset();
            return SlotsTickPlan::default();
        }
        let active_slots: std::collections::BTreeSet<&str> =
            routes.iter().map(|r| r.slot.as_str()).collect();
        self.slot_states
            .retain(|slot, _| active_slots.contains(slot.as_str()));
        self.slot_drift_streaks
            .retain(|slot, _| active_slots.contains(slot.as_str()));
        self.slot_baseline_ips
            .retain(|slot, _| active_slots.contains(slot.as_str()));

        let mut plan = SlotsTickPlan::default();
        for route in routes {
            let st = self.slot_states.entry(route.slot.clone()).or_default();
            st.tick_count = st.tick_count.saturating_add(1);
            let proxy = route.effective_proxy.trim().to_string();
            let current_route = (tun_active, secondary_dns_active, proxy.clone());
            let route_changed = st
                .last_route
                .as_ref()
                .is_some_and(|prev| prev != &current_route);
            st.last_route = Some(current_route);

            let mut force_exit_probe = false;
            if route.explicit_proxy {
                st.tun_baseline_active = false;
                st.tun_drop_streak = 0;
            } else if tun_active {
                st.tun_baseline_active = true;
                st.tun_drop_streak = 0;
            } else if st.tun_baseline_active {
                st.tun_drop_streak = st.tun_drop_streak.saturating_add(1);
                if st.tun_drop_streak >= 2 && plan.trigger_tun_dropped.is_none() {
                    plan.trigger_tun_dropped = Some(route.expected_country.clone());
                } else {
                    plan.recheck_tun_slots.push(route.slot.clone());
                }
            } else if st.tick_count == 1 {
                plan.startup_tun_verify_slots.push(route.slot.clone());
                force_exit_probe = true;
            }

            let exit_probe_mod = if route.explicit_proxy { 2 } else { 8 };
            if force_exit_probe
                || st.tick_count == 1
                || st.tick_count % exit_probe_mod == 0
                || route_changed
            {
                plan.probe_exit_slots.push(route.slot.clone());
            }
        }
        plan
    }

    pub fn on_slots_tun_recheck(
        &mut self,
        enabled: bool,
        routes: &[RunningSlotRoute],
        recheck_slots: &[String],
        tun_active: bool,
    ) -> Option<Option<String>> {
        if !enabled || routes.is_empty() {
            self.reset();
            return None;
        }
        for slot in recheck_slots {
            let Some(route) = routes.iter().find(|r| &r.slot == slot) else {
                continue;
            };
            let Some(st) = self.slot_states.get_mut(slot) else {
                continue;
            };
            if route.explicit_proxy || tun_active {
                if tun_active && !route.explicit_proxy {
                    st.tun_baseline_active = true;
                }
                st.tun_drop_streak = 0;
            } else if st.tun_baseline_active {
                st.tun_drop_streak = st.tun_drop_streak.saturating_add(1);
                if st.tun_drop_streak >= 2 {
                    return Some(route.expected_country.clone());
                }
            }
        }
        None
    }

    /// 首次观测或未核验通过的基线 IP 返回 `InitialBaseline`，变更返回 `Changed`（且在核验前保持未核验状态）。
    pub fn observe_slot_ip_status(&mut self, slot: &str, observed_ip: Option<&str>) -> IpObservation {
        let Some(ip) = observed_ip.map(str::trim).filter(|s| !s.is_empty()) else {
            return IpObservation::Unchanged;
        };
        let st = self.slot_states.entry(slot.to_string()).or_default();
        match st.baseline_ip.as_deref() {
            None => IpObservation::InitialBaseline(ip.to_string()),
            Some(_) if !st.baseline_ip_verified => IpObservation::InitialBaseline(ip.to_string()),
            Some(prev) if prev == ip => IpObservation::Unchanged,
            Some(_) => {
                st.baseline_ip_verified = false;
                IpObservation::Changed(ip.to_string())
            }
        }
    }

    pub fn hydrate_slot_baseline(
        &mut self,
        slot: &str,
        baseline: &super::network::ExitBaseline,
    ) {
        let st = self.slot_states.entry(slot.to_string()).or_default();
        if st.baseline_loaded_from_disk {
            return;
        }
        st.baseline_loaded_from_disk = true;
        if st.baseline_ip.is_none() && !baseline.ip.trim().is_empty() {
            st.baseline_ip = Some(baseline.ip.trim().to_string());
        }
        if st.baseline_asn.is_none() {
            st.baseline_asn = baseline.asn.clone();
        }
        if st.baseline_city.is_none() {
            st.baseline_city = baseline.city.clone();
        }
        if st.baseline_country.is_none() {
            st.baseline_country = baseline.country.clone();
        }
        if st.baseline_rir.is_none() {
            st.baseline_rir = baseline.rir.clone();
        }
    }

    pub fn slot_baseline(&self, slot: &str) -> Option<super::network::ExitBaseline> {
        let st = self.slot_states.get(slot)?;
        if st.baseline_ip.is_none() && st.baseline_asn.is_none() && st.baseline_country.is_none() {
            return None;
        }
        Some(super::network::ExitBaseline {
            ip: st.baseline_ip.clone().unwrap_or_default(),
            asn: st.baseline_asn.clone(),
            city: st.baseline_city.clone(),
            country: st.baseline_country.clone(),
            rir: st.baseline_rir.clone(),
            is_residential: Some(true),
            is_broadcast: Some(false),
            subnet_proxy_count: None,
            observed_at: None,
        })
    }

    pub fn accept_slot_ip_verified(&mut self, slot: &str, ip: &str) {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            let st = self.slot_states.entry(slot.to_string()).or_default();
            st.baseline_ip = Some(trimmed.to_string());
            st.baseline_ip_verified = true;
            self.slot_baseline_ips
                .insert(slot.to_string(), trimmed.to_string());
        }
    }

    pub fn accept_slot_exit_verified(&mut self, slot: &str, exit: &super::network::Exit) {
        let ip = exit.ip.trim();
        if !ip.is_empty() {
            self.accept_slot_ip_verified(slot, ip);
        }
        let base = super::network::ExitBaseline::from_exit(exit, now());
        let st = self.slot_states.entry(slot.to_string()).or_default();
        if st.baseline_asn.is_none() {
            st.baseline_asn = base.asn;
        }
        if st.baseline_city.is_none() {
            st.baseline_city = base.city;
        }
        if st.baseline_country.is_none() {
            st.baseline_country = base.country;
        }
        if st.baseline_rir.is_none() {
            st.baseline_rir = base.rir;
        }
    }

    #[cfg(test)]
    pub fn on_exit_probe(
        &mut self,
        expected_country: Option<&str>,
        probe_result: Result<&str, &str>,
        is_recheck: bool,
    ) -> ExitProbeAction {
        Self::evaluate_exit_probe(
            &mut self.country_drift_streak,
            expected_country,
            probe_result,
            is_recheck,
        )
    }

    pub fn on_slot_exit_probe(
        &mut self,
        slot: &str,
        expected_country: Option<&str>,
        probe_result: Result<&str, &str>,
        is_recheck: bool,
    ) -> ExitProbeAction {
        let st = self.slot_states.entry(slot.to_string()).or_default();
        let action = Self::evaluate_exit_probe(
            &mut st.drift_streak,
            expected_country,
            probe_result,
            is_recheck,
        );
        self.slot_drift_streaks
            .insert(slot.to_string(), st.drift_streak);
        self.country_drift_streak = self.slot_drift_streaks.values().copied().max().unwrap_or(0);
        action
    }

    fn evaluate_exit_probe(
        streak: &mut u32,
        expected_country: Option<&str>,
        probe_result: Result<&str, &str>,
        is_recheck: bool,
    ) -> ExitProbeAction {
        let expected_clean = expected_country
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_uppercase);
        match probe_result {
            Err(_) => {
                if is_recheck {
                    *streak = 0;
                }
                ExitProbeAction::IgnoredTransientError
            }
            Ok(observed) => {
                let obs = observed.trim().to_ascii_uppercase();
                if crate::regions::is_unsupported_exit_country(&obs) {
                    *streak = 2;
                    return ExitProbeAction::TriggerCountryDrift {
                        expected_country: expected_clean.unwrap_or_else(|| "US".into()),
                        observed_country: obs,
                    };
                }
                let Some(exp) = expected_clean else {
                    *streak = 0;
                    return ExitProbeAction::Healthy;
                };
                if !obs.is_empty() && obs != exp {
                    *streak = streak.saturating_add(1);
                    if *streak >= 2 {
                        ExitProbeAction::TriggerCountryDrift {
                            expected_country: exp,
                            observed_country: obs,
                        }
                    } else {
                        ExitProbeAction::RecheckExitAfterDelay {
                            observed_country: obs,
                        }
                    }
                } else {
                    *streak = 0;
                    ExitProbeAction::Healthy
                }
            }
        }
    }
}

fn resolve_slot_registered_country(root: &Path, slot: &str) -> Option<String> {
    let vault = root.parent()?.join("identity-vault");
    let cards = crate::identities::warming::read_cards(&vault).ok()?;
    let db_path = vault.join("identities.sqlite");
    crate::identities::private::safe(&db_path).ok()?;
    let conn = rusqlite::Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(100));
    for card in cards {
        let card_slot: Option<String> = conn
            .query_row(
                "SELECT slot FROM browser_bindings WHERE identity=?1",
                [&card.id],
                |row| row.get(0),
            )
            .ok();
        if card_slot.as_deref() == Some(slot) {
            if let Some(cc) = card
                .registered_country
                .filter(|c| !c.trim().is_empty() && !crate::regions::is_unsupported_exit_country(c))
            {
                return Some(cc);
            }
        }
    }
    None
}

pub(crate) fn inspect_slot_routes_for_profiles(
    root: &Path,
    profiles: &[(String, PathBuf)],
    machine: Option<&super::config::Machine>,
) -> Vec<RunningSlotRoute> {
    let mut routes = Vec::with_capacity(profiles.len());
    for (slot, profile_dir) in profiles {
        let scope = profile_dir.parent().unwrap_or(root);
        let (effective_proxy, explicit_proxy, fallback_country, acknowledged_purity_ip) =
            match super::config::load(scope) {
                Ok(cfg) => {
                    let configured = cfg.proxy.trim();
                    let effective = configured.to_string();
                    let fallback = if cfg.follow_machine {
                        machine
                            .and_then(|m| cfg.region(m))
                            .map(|r| r.country.to_string())
                            .or_else(|| {
                                machine.and_then(|m| {
                                    crate::regions::timezone_country(&m.timezone)
                                        .map(str::to_string)
                                })
                            })
                            .filter(|cc| !crate::regions::is_unsupported_exit_country(cc))
                    } else {
                        machine
                            .and_then(|m| cfg.region(m))
                            .map(|r| r.country.to_string())
                            .or_else(|| {
                                crate::regions::timezone_country(&cfg.timezone).map(str::to_string)
                            })
                            .filter(|cc| !crate::regions::is_unsupported_exit_country(cc))
                    };
                    (effective, !configured.is_empty(), fallback, cfg.acknowledged_purity_ip)
                }
                Err(_) => (String::new(), false, None, None),
            };
        let expected_country = resolve_slot_registered_country(root, slot).or(fallback_country);
        routes.push(RunningSlotRoute {
            slot: slot.clone(),
            effective_proxy,
            explicit_proxy,
            expected_country,
            acknowledged_purity_ip,
        });
    }
    routes
}

static ALERT_REVISION: AtomicU64 = AtomicU64::new(1);

fn trigger_kill_switch_with_target(
    app: &tauri::AppHandle,
    target_slot: Option<String>,
    mut alert: SlotKillSwitchAlert,
) -> bool {
    let state = app.state::<super::Browser>();
    let target_slot = target_slot.filter(|_| is_acknowledgeable_exit_reason(&alert.reason_code));
    {
        let mut ks = state.kill_switch.lock().unwrap();
        if !ks.enabled {
            return true;
        }
        alert.closing = true;
        ks.put_alert(target_slot.clone(), alert.clone());
    }
    let still_active = || {
        let ks = state.kill_switch.lock().unwrap();
        ks.enabled && ks.alert(target_slot.as_deref()).is_some_and(|a| a.revision == alert.revision)
    };
    let outcome = match &target_slot {
        Some(slot) => quit_managed_slot(app, slot, still_active),
        None => quit_all_managed_profiles(app, still_active),
    };
    let all_closed = outcome.failed_slots.is_empty();
    let mut ks = state.kill_switch.lock().unwrap();
    if let Some(current) = ks.alert_mut(target_slot.as_deref()).filter(|a| a.revision == alert.revision) {
        current.closing = false;
        current.closed_slots = outcome.closed_slots;
        current.failed_slots = outcome.failed_slots;
        ks.sync_projection();
        publish_alert_state(app, &ks);
        let _ = app.emit("kill-switch-triggered", &*ks);
    }
    all_closed
}

async fn execute_trigger(
    app: &tauri::AppHandle,
    tracker: &mut MonitorTracker,
    next_interval: &mut Duration,
    reason_code: &str,
    expected_country: Option<String>,
    observed_country: Option<String>,
    origin_slot: Option<String>,
) {
    execute_trigger_with_target(
        app, tracker, next_interval, reason_code, expected_country, observed_country,
        None, origin_slot, None,
    ).await;
}

#[allow(clippy::too_many_arguments)]
async fn execute_trigger_with_target(
    app: &tauri::AppHandle,
    tracker: &mut MonitorTracker,
    next_interval: &mut Duration,
    reason_code: &str,
    expected_country: Option<String>,
    observed_country: Option<String>,
    target_slot: Option<String>,
    origin_slot: Option<String>,
    observed_ip: Option<String>,
) {
    let trig_app = app.clone();
    let slot_for_tracker = target_slot.clone();
    let alert = SlotKillSwitchAlert {
        reason_code: reason_code.into(),
        expected_country,
        observed_country,
        observed_ip,
        triggered_at: now().max(1),
        closed_slots: Vec::new(),
        failed_slots: Vec::new(),
        revision: ALERT_REVISION.fetch_add(1, Ordering::Relaxed),
        closing: false,
        probe_slot: origin_slot,
    };
    let all_closed = tauri::async_runtime::spawn_blocking(move || {
        trigger_kill_switch_with_target(&trig_app, target_slot, alert)
    })
    .await
    .unwrap_or(false);
    if all_closed {
        if let Some(slot) = slot_for_tracker {
            tracker.slot_states.remove(&slot);
            tracker.slot_drift_streaks.remove(&slot);
            tracker.slot_baseline_ips.remove(&slot);
        } else {
            tracker.reset();
        }
    } else {
        *next_interval = Duration::from_secs(3);
    }
}

fn pending_failed_slot_rekill<'a>(
    ks: &KillSwitchState,
    active_slots: impl IntoIterator<Item = &'a str>,
) -> Vec<(Option<String>, u64, String)> {
    if !ks.enabled {
        return Vec::new();
    }
    let active: std::collections::BTreeSet<_> = active_slots.into_iter().collect();
    let mut covered = std::collections::BTreeSet::new();
    let alerts = ks.global_alert.iter().map(|alert| (None, alert)).chain(
        ks.slot_alerts.iter().map(|(slot, alert)| (Some(slot.clone()), alert)),
    );
    let mut retries = Vec::new();
    for (scope, alert) in alerts.filter(|(_, a)| !a.closing) {
        for slot in &alert.failed_slots {
            if active.contains(slot.as_str()) && covered.insert(slot) {
                retries.push((scope.clone(), alert.revision, slot.clone()));
            }
        }
    }
    retries
}

pub(crate) fn select_startup_tun_verify_route(
    routes: &[RunningSlotRoute],
    startup_tun_verify_slots: &[String],
    host_restricted: bool,
) -> Option<RunningSlotRoute> {
    routes
        .iter()
        .find(|r| {
            startup_tun_verify_slots.contains(&r.slot)
                && (host_restricted || r.expected_country.is_some())
        })
        .cloned()
}

pub fn spawn_monitor(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tracker = MonitorTracker::default();
        // First tick keeps the historical 15s cadence; afterwards idle (0 managed browsers) backs off to 60s.
        let mut next_interval = ACTIVE_POLL;
        loop {
            wait_for_next_tick(next_interval).await;
            next_interval = IDLE_POLL;

            let enabled = app
                .try_state::<super::Browser>()
                .map(|s| s.kill_switch.lock().unwrap().enabled)
                .unwrap_or(false);
            if !enabled {
                tracker.reset();
                continue;
            }

            let snap_app = app.clone();
            let Some((
                tun_active,
                secondary_dns,
                mut routes,
                running_count,
                host_restricted,
                mut slot_baselines,
            )) = tauri::async_runtime::spawn_blocking(move || {
                let Ok(root) = super::root(&snap_app) else {
                    return (
                        false,
                        false,
                        Vec::new(),
                        0,
                        false,
                        std::collections::BTreeMap::new(),
                    );
                };
                let profiles = running_managed_profiles(&root);
                if profiles.is_empty() {
                    return (
                        false,
                        false,
                        Vec::new(),
                        0,
                        false,
                        std::collections::BTreeMap::new(),
                    );
                }
                let (tun_active, secondary_dns) = crate::risk_check::system_tun_and_dns_status();
                let machine = super::config::machine().ok();
                let restricted = machine
                    .as_ref()
                    .is_some_and(super::config::machine_is_restricted_region);
                let routes =
                    inspect_slot_routes_for_profiles(&root, &profiles, machine.as_ref());
                let mut baselines = std::collections::BTreeMap::new();
                for (slot, profile_dir) in &profiles {
                    let scope = profile_dir.parent().unwrap_or(&root);
                    if let Some(base) = super::workspaces::load_slot_exit_baseline(&root, scope) {
                        baselines.insert(slot.clone(), base);
                    }
                }
                (
                    tun_active,
                    secondary_dns,
                    routes,
                    profiles.len(),
                    restricted,
                    baselines,
                )
            })
            .await
            .ok()
            else {
                continue;
            };
            next_interval = monitor_poll_interval(running_count);

            if let Some(state) = app.try_state::<super::Browser>() {
                let mut ks = state.kill_switch.lock().unwrap();
                if ks.prune_exited_failed_slots(routes.iter().map(|route| route.slot.as_str())) {
                    publish_alert_state(&app, &ks);
                }
            }
            if routes.is_empty() {
                tracker.reset();
                continue;
            }
            for (slot, base) in &slot_baselines {
                tracker.hydrate_slot_baseline(slot, base);
            }

            let pending_rekill = app.try_state::<super::Browser>().map_or_else(Vec::new, |s| {
                pending_failed_slot_rekill(
                    &s.kill_switch.lock().unwrap(),
                    routes.iter().map(|route| route.slot.as_str()),
                )
            });
            if !pending_rekill.is_empty() {
                let retried: std::collections::BTreeSet<String> =
                    pending_rekill.iter().map(|(_, _, slot)| slot.clone()).collect();
                let retry_app = app.clone();
                let still_failed = tauri::async_runtime::spawn_blocking(move || {
                    let state = retry_app.state::<super::Browser>();
                    let mut still_failed = false;
                    for (scope, revision, slot) in pending_rekill {
                        let outcome = quit_managed_slot(&retry_app, &slot, || {
                            let ks = state.kill_switch.lock().unwrap();
                            ks.enabled && ks.alert(scope.as_deref())
                                .is_some_and(|a| a.revision == revision && a.failed_slots.contains(&slot))
                        });
                        let mut ks = state.kill_switch.lock().unwrap();
                        if !outcome.failed_slots.is_empty() {
                            still_failed = true;
                        } else if let Some(alert) = ks.alert_mut(scope.as_deref())
                            .filter(|a| a.revision == revision)
                        {
                            alert.failed_slots.retain(|s| s != &slot);
                            if !alert.closed_slots.contains(&slot) {
                                alert.closed_slots.push(slot);
                            }
                            ks.sync_projection();
                            publish_alert_state(&retry_app, &ks);
                        }
                    }
                    still_failed
                }).await.unwrap_or(true);
                next_interval = if still_failed { Duration::from_secs(3) } else { ACTIVE_POLL };
                routes.retain(|route| !retried.contains(&route.slot));
                if routes.is_empty() {
                    continue;
                }
            }

            let plan = tracker.on_slots_tick(enabled, &routes, tun_active, secondary_dns);

            if let Some(exp) = plan.trigger_tun_dropped {
                execute_trigger(&app, &mut tracker, &mut next_interval, "tun_dropped", exp, None, routes.iter().find(|r| !r.explicit_proxy).map(|r| r.slot.clone()))
                    .await;
                continue;
            }

            if !plan.recheck_tun_slots.is_empty() {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let re_app = app.clone();
                let Some((still_enabled, tun2, routes2)) =
                    tauri::async_runtime::spawn_blocking(move || {
                        let en = re_app
                            .try_state::<super::Browser>()
                            .map(|s| s.kill_switch.lock().unwrap().enabled)
                            .unwrap_or(false);
                        if !en {
                            return (false, false, Vec::new());
                        }
                        let Ok(root) = super::root(&re_app) else {
                            return (en, false, Vec::new());
                        };
                        let profiles = running_managed_profiles(&root);
                        if profiles.is_empty() {
                            return (en, false, Vec::new());
                        }
                        let (tun2, _) = crate::risk_check::system_tun_and_dns_status();
                        let machine = super::config::machine().ok();
                        let routes2 = inspect_slot_routes_for_profiles(
                            &root,
                            &profiles,
                            machine.as_ref(),
                        );
                        (en, tun2, routes2)
                    })
                    .await
                    .ok()
                else {
                    continue;
                };
                if let Some(exp) = tracker.on_slots_tun_recheck(
                    still_enabled,
                    &routes2,
                    &plan.recheck_tun_slots,
                    tun2,
                ) {
                    execute_trigger(
                        &app,
                        &mut tracker,
                        &mut next_interval,
                        "tun_dropped",
                        exp,
                        None,
                        routes2.iter().find(|r| !r.explicit_proxy && plan.recheck_tun_slots.contains(&r.slot)).map(|r| r.slot.clone()),
                    )
                    .await;
                    continue;
                }
            }

            if !plan.probe_exit_slots.is_empty() {
                let probe_set: std::collections::BTreeSet<&str> =
                    plan.probe_exit_slots.iter().map(String::as_str).collect();
                let mut probe_cache: std::collections::BTreeMap<
                    String,
                    Result<super::network::ExitTrace, String>,
                > = std::collections::BTreeMap::new();
                for route in routes.iter().filter(|r| probe_set.contains(r.slot.as_str())) {
                    let key = route.effective_proxy.trim().to_string();
                    if !probe_cache.contains_key(&key) {
                        let res = super::network::probe_exit_trace(&key).await;
                        probe_cache.insert(key, res);
                    }
                }

                // TUN launch explicitly ignores system proxy settings.
                if let Some(vr) = select_startup_tun_verify_route(
                    &routes, &plan.startup_tun_verify_slots, host_restricted,
                ) {
                    let key = vr.effective_proxy.trim();
                    if probe_cache.get(key).is_some_and(Result::is_err) {
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        let tun2 = tauri::async_runtime::spawn_blocking(|| {
                            crate::risk_check::system_tun_and_dns_status().0
                        }).await.unwrap_or(false);
                        let trace2 = super::network::probe_exit_trace(key).await;
                        if !tun2 && trace2.is_err() {
                            execute_trigger(
                                &app, &mut tracker, &mut next_interval, "tun_dropped",
                                vr.expected_country, None, Some(vr.slot),
                            ).await;
                            continue;
                        }
                        if trace2.is_ok() {
                            probe_cache.insert(key.to_string(), trace2);
                        }
                    }
                }

                let mut immediate_drift: Option<(String, String, String)> = None;
                let mut recheck_slots: Vec<String> = Vec::new();
                let mut ip_verify_slots: Vec<(
                    String,
                    String,
                    Option<String>,
                    String,
                    Option<String>,
                )> = Vec::new();
                for route in routes.iter().filter(|r| probe_set.contains(r.slot.as_str())) {
                    let key = route.effective_proxy.trim();
                    let Some(res) = probe_cache.get(key) else {
                        continue;
                    };
                    let res_ref = res
                        .as_ref()
                        .map(|t| t.country.as_str())
                        .map_err(|e| e.as_str());
                    match tracker.on_slot_exit_probe(
                        &route.slot,
                        route.expected_country.as_deref(),
                        res_ref,
                        false,
                    ) {
                        ExitProbeAction::TriggerCountryDrift {
                            expected_country: exp,
                            observed_country: obs,
                        } => {
                            immediate_drift = Some((exp, obs, route.slot.clone()));
                            break;
                        }
                        ExitProbeAction::RecheckExitAfterDelay { .. } => {
                            recheck_slots.push(route.slot.clone());
                        }
                        ExitProbeAction::Healthy => {
                            if let Ok(trace) = res {
                                match tracker
                                    .observe_slot_ip_status(&route.slot, trace.ip.as_deref())
                                {
                                    IpObservation::InitialBaseline(ip)
                                    | IpObservation::Changed(ip) => {
                                        ip_verify_slots.push((
                                            route.slot.clone(),
                                            key.to_string(),
                                            route.expected_country.clone(),
                                            ip,
                                            route.acknowledged_purity_ip.clone(),
                                        ));
                                    }
                                    IpObservation::Unchanged => {}
                                }
                            }
                        }
                        ExitProbeAction::IgnoredTransientError => {}
                    }
                }

                if let Some((exp, obs, slot)) = immediate_drift {
                    execute_trigger(
                        &app,
                        &mut tracker,
                        &mut next_interval,
                        "country_drift",
                        Some(exp),
                        Some(obs),
                        Some(slot),
                    )
                    .await;
                    continue;
                }

                if !recheck_slots.is_empty() {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    let re_app = app.clone();
                    let Some((still_enabled, routes2)) =
                        tauri::async_runtime::spawn_blocking(move || {
                            let en = re_app
                                .try_state::<super::Browser>()
                                .map(|s| s.kill_switch.lock().unwrap().enabled)
                                .unwrap_or(false);
                            if !en {
                                return (false, Vec::new());
                            }
                            let Ok(root) = super::root(&re_app) else {
                                return (en, Vec::new());
                            };
                            let profiles = running_managed_profiles(&root);
                            if profiles.is_empty() {
                                return (en, Vec::new());
                            }
                            let machine = super::config::machine().ok();
                            let routes2 = inspect_slot_routes_for_profiles(
                                &root,
                                &profiles,
                                machine.as_ref(),
                            );
                            (en, routes2)
                        })
                        .await
                        .ok()
                    else {
                        continue;
                    };
                    if !still_enabled || routes2.is_empty() {
                        tracker.reset();
                        continue;
                    }
                    let mut reprobe_cache: std::collections::BTreeMap<
                        String,
                        Result<super::network::ExitTrace, String>,
                    > = std::collections::BTreeMap::new();
                    let mut confirmed_drift: Option<(String, String, String)> = None;
                    for slot_name in &recheck_slots {
                        let Some(route2) = routes2.iter().find(|r| &r.slot == slot_name) else {
                            continue;
                        };
                        let Some(ref exp_country) = route2.expected_country else {
                            continue;
                        };
                        let key = route2.effective_proxy.trim().to_string();
                        if !reprobe_cache.contains_key(&key) {
                            let res = super::network::probe_exit_trace(&key).await;
                            reprobe_cache.insert(key.clone(), res);
                        }
                        let res_ref = reprobe_cache[&key]
                            .as_ref()
                            .map(|t| t.country.as_str())
                            .map_err(|e| e.as_str());
                        if let ExitProbeAction::TriggerCountryDrift {
                            expected_country: exp,
                            observed_country: obs,
                        } = tracker.on_slot_exit_probe(
                            &route2.slot,
                            Some(exp_country.as_str()),
                            res_ref,
                            true,
                        ) {
                            confirmed_drift = Some((exp, obs, slot_name.clone()));
                            break;
                        }
                    }
                    if let Some((exp, obs, slot)) = confirmed_drift {
                        execute_trigger(
                            &app,
                            &mut tracker,
                            &mut next_interval,
                            "country_drift",
                            Some(exp),
                            Some(obs),
                            Some(slot),
                        )
                        .await;
                        continue;
                    }
                }

                // 首次基线 IP 与运行中 IP 跳变统一执行 `network::is_hosting_exit` 与国家复核；未核验通过前绝不置 `baseline_ip_verified = true`。
                if !ip_verify_slots.is_empty() {
                    let mut hosting_cache: std::collections::BTreeMap<
                        String,
                        Result<super::network::Exit, String>,
                    > = std::collections::BTreeMap::new();
                    for (_, key, _, _, _) in &ip_verify_slots {
                        if !hosting_cache.contains_key(key) {
                            hosting_cache.insert(key.clone(), super::network::probe(key).await);
                        }
                    }
                    let mut immediate_country_drift: Option<(Option<String>, String, String)> = None;
                    let mut suspect_purity_slots: Vec<(String, Option<String>, String, &'static str)> =
                        Vec::new();
                    let mut suspect_country_slots: Vec<(String, String, String)> = Vec::new();
                    let mut persist_baselines: Vec<(String, super::network::ExitBaseline)> =
                        Vec::new();

                    for (slot, key, exp, observed_ip, ack_ip) in &ip_verify_slots {
                        match hosting_cache.get(key) {
                            Some(Ok(exit)) => {
                                let obs_cc = exit.country.trim().to_ascii_uppercase();
                                if crate::regions::is_unsupported_exit_country(&obs_cc) {
                                    immediate_country_drift = Some((exp.clone(), obs_cc, slot.clone()));
                                    break;
                                }
                                if let Some(expected_cc) =
                                    exp.as_deref().map(str::trim).filter(|s| !s.is_empty())
                                {
                                    if !obs_cc.is_empty()
                                        && !obs_cc.eq_ignore_ascii_case(expected_cc)
                                    {
                                        suspect_country_slots.push((
                                            slot.clone(),
                                            expected_cc.to_ascii_uppercase(),
                                            observed_ip.clone(),
                                        ));
                                        continue;
                                    }
                                }
                                let baseline = tracker.slot_baseline(slot);
                                if let Some(reason) = classify_kill_switch_exit_violation_with_ack(
                                    exit,
                                    baseline.as_ref(),
                                    ack_ip.as_deref(),
                                ) {
                                    suspect_purity_slots.push((
                                        slot.clone(),
                                        exp.clone(),
                                        observed_ip.clone(),
                                        reason,
                                    ));
                                } else {
                                    tracker.accept_slot_exit_verified(slot, exit);
                                    if !slot_baselines.contains_key(slot) {
                                        let new_base =
                                            super::network::ExitBaseline::from_exit(exit, now());
                                        slot_baselines.insert(slot.clone(), new_base.clone());
                                        persist_baselines.push((slot.clone(), new_base));
                                    }
                                }
                            }
                            Some(Err(_)) | None => {
                                // 429/瞬态失败时不标记 baseline_ip_verified = true，留待下轮继续核验。
                            }
                        }
                    }

                    if !persist_baselines.is_empty() {
                        let save_app = app.clone();
                        let _ = tauri::async_runtime::spawn_blocking(move || {
                            if let Ok(root) = super::root(&save_app) {
                                for (slot, base) in persist_baselines {
                                    if let Ok(scope) = super::workspaces::slot_path(&root, &slot) {
                                        if super::workspaces::load_slot_exit_baseline(&root, &scope)
                                            .is_none()
                                        {
                                            let _ = super::workspaces::save_slot_exit_baseline(
                                                &root, &scope, &base,
                                            );
                                        }
                                    }
                                }
                            }
                        })
                        .await;
                    }

                    if let Some((exp, obs, slot)) = immediate_country_drift {
                        execute_trigger(
                            &app,
                            &mut tracker,
                            &mut next_interval,
                            "country_drift",
                            Some(exp.unwrap_or_else(|| "US".into())),
                            Some(obs),
                            Some(slot),
                        )
                        .await;
                        continue;
                    }

                    if !suspect_country_slots.is_empty() || !suspect_purity_slots.is_empty() {
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        let re_app = app.clone();
                        let Some((still_enabled, routes2)) =
                            tauri::async_runtime::spawn_blocking(move || {
                                let en = re_app
                                    .try_state::<super::Browser>()
                                    .map(|s| s.kill_switch.lock().unwrap().enabled)
                                    .unwrap_or(false);
                                if !en {
                                    return (false, Vec::new());
                                }
                                let Ok(root) = super::root(&re_app) else {
                                    return (en, Vec::new());
                                };
                                let profiles = running_managed_profiles(&root);
                                if profiles.is_empty() {
                                    return (en, Vec::new());
                                }
                                let machine = super::config::machine().ok();
                                let routes2 = inspect_slot_routes_for_profiles(
                                    &root,
                                    &profiles,
                                    machine.as_ref(),
                                );
                                (en, routes2)
                            })
                            .await
                            .ok()
                        else {
                            continue;
                        };
                        if !still_enabled || routes2.is_empty() {
                            tracker.reset();
                            continue;
                        }
                        let mut rehosting_cache: std::collections::BTreeMap<
                            String,
                            Result<super::network::Exit, String>,
                        > = std::collections::BTreeMap::new();

                        let mut confirmed_country: Option<(String, String, String)> = None;
                        for (slot_name, expected_cc, _observed_ip) in &suspect_country_slots {
                            let Some(route2) = routes2.iter().find(|r| &r.slot == slot_name)
                            else {
                                continue;
                            };
                            let key = route2.effective_proxy.trim().to_string();
                            if !rehosting_cache.contains_key(&key) {
                                rehosting_cache
                                    .insert(key.clone(), super::network::probe_fresh(&key).await);
                            }
                            if let Some(Ok(exit2)) = rehosting_cache.get(&key) {
                                let obs2 = exit2.country.trim().to_ascii_uppercase();
                                if crate::regions::is_unsupported_exit_country(&obs2)
                                    || (!obs2.is_empty() && !obs2.eq_ignore_ascii_case(expected_cc))
                                {
                                    confirmed_country = Some((expected_cc.clone(), obs2, slot_name.clone()));
                                    break;
                                }
                                let baseline = tracker.slot_baseline(slot_name);
                                if classify_kill_switch_exit_violation_with_ack(
                                    exit2,
                                    baseline.as_ref(),
                                    route2.acknowledged_purity_ip.as_deref(),
                                )
                                .is_none()
                                {
                                    tracker.accept_slot_exit_verified(slot_name, exit2);
                                }
                            }
                        }
                        if let Some((exp, obs, slot)) = confirmed_country {
                            execute_trigger(
                                &app,
                                &mut tracker,
                                &mut next_interval,
                                "country_drift",
                                Some(exp),
                                Some(obs),
                                Some(slot),
                            )
                            .await;
                            continue;
                        }

                        for (slot_name, exp, _new_ip, _initial_reason) in &suspect_purity_slots {
                            let Some(route2) = routes2.iter().find(|r| &r.slot == slot_name) else {
                                continue;
                            };
                            let key = route2.effective_proxy.trim().to_string();
                            if !rehosting_cache.contains_key(&key) {
                                rehosting_cache.insert(key.clone(), super::network::probe_fresh(&key).await);
                            }
                            let Some(Ok(exit2)) = rehosting_cache.get(&key) else {
                                continue;
                            };
                            let expected = route2.expected_country.as_ref().or(exp.as_ref());
                            let observed = exit2.country.trim();
                            if crate::regions::is_unsupported_exit_country(observed)
                                || expected.is_some_and(|cc| !observed.is_empty() && !observed.eq_ignore_ascii_case(cc))
                            {
                                execute_trigger(
                                    &app, &mut tracker, &mut next_interval, "country_drift",
                                    expected.cloned(), Some(observed.to_string()), Some(slot_name.clone()),
                                ).await;
                                break;
                            }
                            let baseline = tracker.slot_baseline(slot_name);
                            if let Some(reason) = classify_kill_switch_exit_violation_with_ack(
                                exit2, baseline.as_ref(), route2.acknowledged_purity_ip.as_deref(),
                            ) {
                                let scoped_slot = (!route2.effective_proxy.trim().is_empty()).then(|| slot_name.clone());
                                let global = scoped_slot.is_none();
                                execute_trigger_with_target(
                                    &app, &mut tracker, &mut next_interval, reason,
                                    expected.cloned(), Some(exit2.country.clone()), scoped_slot,
                                    Some(slot_name.clone()), Some(exit2.ip.trim().to_string()),
                                ).await;
                                if global {
                                    break;
                                }
                            } else {
                                tracker.accept_slot_exit_verified(slot_name, exit2);
                            }
                        }
                    }
                }
            }
        }
    });
}

#[tauri::command]
pub fn browser_kill_switch_state(app: tauri::AppHandle) -> KillSwitchState {
    app.state::<super::Browser>()
        .kill_switch
        .lock()
        .unwrap()
        .clone()
}

#[cfg(test)]
pub(crate) fn evaluate_dismiss_probe(
    has_residual_failed_profiles: bool,
    tun_required_and_down: bool,
    exit_probe: Option<&super::network::Exit>,
    expected_country: Option<&str>,
) -> bool {
    evaluate_dismiss_probe_with_ack(
        has_residual_failed_profiles,
        tun_required_and_down,
        exit_probe,
        expected_country,
        None,
    )
}

pub(crate) fn evaluate_dismiss_probe_with_ack(
    has_residual_failed_profiles: bool,
    tun_required_and_down: bool,
    exit_probe: Option<&super::network::Exit>,
    expected_country: Option<&str>,
    acknowledged_purity_ip: Option<&str>,
) -> bool {
    if has_residual_failed_profiles || tun_required_and_down {
        return false;
    }
    let Some(exit) = exit_probe else {
        return false;
    };
    let obs = exit.country.trim();
    if obs.is_empty() || crate::regions::is_unsupported_exit_country(obs) {
        return false;
    }
    if let Some(exp) = expected_country.map(str::trim).filter(|s| !s.is_empty()) {
        if !obs.eq_ignore_ascii_case(exp) {
            return false;
        }
    }
    if super::network::is_hosting_exit(exit)
        && !super::config::ip_matches_acknowledged(acknowledged_purity_ip, &exit.ip)
    {
        return false;
    }
    true
}

fn asn_recovery_is_verified(
    alert: Option<&SlotKillSwitchAlert>,
    exit: &super::network::Exit,
    baseline: Option<&super::network::ExitBaseline>,
) -> bool {
    if !alert.is_some_and(|a| a.reason_code == "exit_asn_drift") {
        return true;
    }
    let previous = baseline.and_then(|b| super::network::parse_asn_number(b.asn.as_deref()));
    let actual = super::network::parse_asn_number(exit.asn.as_deref())
        .or_else(|| super::network::parse_asn_number(Some(&exit.isp)));
    previous.is_some() && previous == actual
}

#[derive(PartialEq, Eq)]
struct RecoveryRoute {
    slot: String,
    route: RunningSlotRoute,
    baseline: Option<super::network::ExitBaseline>,
}

fn recovery_route(
    app: &tauri::AppHandle,
    slot: &str,
    alert: &SlotKillSwitchAlert,
) -> Result<RecoveryRoute, String> {
    let root = super::root(app)?;
    if alert.closing || (!alert.failed_slots.is_empty() && running_managed_profiles(&root)
        .iter().any(|(s, _)| alert.failed_slots.contains(s)))
    {
        return Err("仍有未关闭的受管浏览器进程，请稍后重试。".into());
    }
    let scope = super::workspaces::slot_path(&root, slot)?;
    super::config::load(&scope)?;
    let machine = super::config::machine()?;
    let mut route = inspect_slot_routes_for_profiles(
        &root, &[(slot.to_string(), scope.join("profile"))], Some(&machine),
    ).pop().ok_or_else(|| "无法确定触发告警的浏览器槽位。".to_string())?;
    if (!route.explicit_proxy || alert.reason_code == "tun_dropped")
        && !crate::risk_check::system_tun_and_dns_status().0
    {
        return Err("当前未检测到活跃 TUN 通道。".into());
    }
    if alert.reason_code == "country_drift" || alert.reason_code == "tun_dropped" {
        route.expected_country = alert.expected_country.clone().or(route.expected_country);
    }
    Ok(RecoveryRoute {
        slot: slot.to_string(),
        route,
        baseline: super::workspaces::load_slot_exit_baseline(&root, &scope),
    })
}

fn resolve_recovery_slot(
    app: &tauri::AppHandle,
    scope: Option<&str>,
    alert: &SlotKillSwitchAlert,
) -> Result<String, String> {
    if let Some(slot) = scope.or(alert.probe_slot.as_deref()) {
        return Ok(slot.to_string());
    }
    super::workspaces::selected_slot_readonly(&super::root(app)?)
}

fn recovery_alert(
    app: &tauri::AppHandle,
    target_slot: Option<String>,
) -> Option<(Option<String>, SlotKillSwitchAlert)> {
    let state = app.state::<super::Browser>();
    let ks = state.kill_switch.lock().unwrap();
    let scope = target_slot.or_else(|| ks.triggered_slot.clone()).filter(|slot| !slot.is_empty());
    ks.alert(scope.as_deref()).cloned().map(|alert| (scope, alert))
}

async fn probe_recovery_route(route: &RecoveryRoute) -> Result<super::network::Exit, String> {
    tokio::time::timeout(Duration::from_secs(8), super::network::probe_fresh(&route.route.effective_proxy))
        .await
        .map_err(|_| "复核出口超时，请稍后重试。".to_string())?
}

fn recovery_still_current(
    app: &tauri::AppHandle,
    scope: Option<&str>,
    alert: &SlotKillSwitchAlert,
    route: &RecoveryRoute,
) -> Result<(), String> {
    let state = app.state::<super::Browser>();
    if !state.kill_switch.lock().unwrap().alert(scope).is_some_and(|a| a.revision == alert.revision)
        || resolve_recovery_slot(app, scope, alert)? != route.slot
        || recovery_route(app, &route.slot, alert)? != *route
    {
        return Err("告警或代理配置已变化，请刷新后重试。".into());
    }
    Ok(())
}

fn recovery_exit_is_healthy(
    alert: &SlotKillSwitchAlert,
    route: &RecoveryRoute,
    exit: Option<&super::network::Exit>,
) -> bool {
    let ack = if is_acknowledgeable_exit_reason(&alert.reason_code) {
        route.route.acknowledged_purity_ip.as_deref()
    } else {
        None
    };
    evaluate_dismiss_probe_with_ack(false, false, exit, route.route.expected_country.as_deref(), ack)
        && exit.is_some_and(|exit| asn_recovery_is_verified(Some(alert), exit, route.baseline.as_ref()))
}

#[tauri::command]
pub async fn browser_kill_switch_dismiss(
    app: tauri::AppHandle,
    target_slot: Option<String>,
) -> KillSwitchState {
    if let Some((scope, alert)) = recovery_alert(&app, target_slot) {
        let check_app = app.clone();
        let check_alert = alert.clone();
        let check_scope = scope.clone();
        let prep = tauri::async_runtime::spawn_blocking(move || {
            let slot = resolve_recovery_slot(&check_app, check_scope.as_deref(), &check_alert)?;
            recovery_route(&check_app, &slot, &check_alert)
        }).await;
        if let Ok(Ok(route)) = prep {
            if let Ok(exit) = probe_recovery_route(&route).await {
                if recovery_exit_is_healthy(&alert, &route, Some(&exit)) {
                    let clear_app = app.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        let state = clear_app.state::<super::Browser>();
                        state.with_slot_then_gate(|| Ok(route.slot.clone()), |_| {
                            recovery_still_current(&clear_app, scope.as_deref(), &alert, &route)?;
                            let mut ks = state.kill_switch.lock().unwrap();
                            if ks.remove_alert(scope.as_deref(), alert.revision) {
                                publish_alert_state(&clear_app, &ks);
                            }
                            Ok(())
                        })
                    }).await;
                }
            }
        }
    }
    browser_kill_switch_state(app)
}

#[tauri::command]
pub async fn browser_kill_switch_acknowledge_purity(
    app: tauri::AppHandle,
    target_slot: Option<String>,
    observed_ip: Option<String>,
) -> Result<KillSwitchState, String> {
    let Some((Some(slot), alert)) = recovery_alert(&app, target_slot) else {
        return Err("仅显式代理槽位的出口纯净度或 ASN 告警支持放行。".into());
    };
    if !is_acknowledgeable_exit_reason(&alert.reason_code) {
        return Err("当前告警不可放行。".into());
    }
    if let Some(ip) = observed_ip.as_deref() {
        if !alert.observed_ip.as_deref().is_some_and(|expected| super::config::ip_matches_acknowledged(Some(expected), ip)) {
            return Err("告警 IP 已变化，请刷新后重试。".into());
        }
    }
    let check_app = app.clone();
    let check_alert = alert.clone();
    let check_slot = slot.clone();
    let route = tauri::async_runtime::spawn_blocking(move || {
        recovery_route(&check_app, &check_slot, &check_alert)
    }).await.map_err(|_| "放行操作中断，请重试。".to_string())??;
    if !route.route.explicit_proxy {
        return Err("当前槽位未配置显式代理。".into());
    }
    let exit = probe_recovery_route(&route).await?;
    if !evaluate_dismiss_probe_with_ack(
        false, false, Some(&exit), route.route.expected_country.as_deref(), Some(&exit.ip),
    ) {
        return Err("当前出口地区与槽位预期不一致或不受支持。".into());
    }
    if alert.observed_country.as_deref().is_some_and(|country| !country.eq_ignore_ascii_case(exit.country.trim())) {
        return Err("当前出口国家与触发告警时不一致，不可放行。".into());
    }
    if !super::config::ip_matches_acknowledged(alert.observed_ip.as_deref(), &exit.ip) {
        return Err("当前出口 IP 与触发告警的 IP 不一致，请重新核验。".into());
    }

    let save_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || super::with_identity_write(&save_app, || {
        let state = save_app.state::<super::Browser>();
        state.with_slot_then_gate(
            || Ok(slot.clone()),
            |locked_slot| {
                recovery_still_current(&save_app, Some(locked_slot), &alert, &route)?;
                let root = super::root(&save_app)?;
                let scope = super::workspaces::slot_path(&root, locked_slot)?;
                let previous = super::config::load(&scope)?;
                let mut cfg = previous.clone();
                let base = super::network::ExitBaseline::from_exit(&exit, now().max(1));
                let ack_ip = if super::network::exit_purity_risk_reason(&exit).is_some()
                    || super::network::is_hosting_exit(&exit)
                {
                    super::config::normalize_acknowledged_purity_ip(Some(&exit.ip))?
                } else {
                    None
                };
                cfg.acknowledged_purity_ip = ack_ip;
                {
                    let mut ks = state.kill_switch.lock().unwrap();
                    if !ks.alert(Some(locked_slot)).is_some_and(|a| a.revision == alert.revision && !a.closing) {
                        return Err("告警已变化，请刷新后重试。".into());
                    }
                    super::config::save(&scope, &cfg)?;
                    if let Err(err) = super::save_bound_exit_baseline(&root, &scope, locked_slot, Some(&base)) {
                        super::config::save(&scope, &previous)?;
                        return Err(err);
                    }
                    if ks.remove_alert(Some(locked_slot), alert.revision) {
                        publish_alert_state(&save_app, &ks);
                    }
                }
                super::config::invalidate_exit_country_cache(Some(&cfg.proxy));
                state.last_observations.lock().unwrap().remove(locked_slot);
                state.invalidate_slot_sessions(locked_slot);
                if super::workspaces::selected_slot_readonly(&root).as_deref() == Ok(locked_slot) {
                    super::renew_session(&save_app);
                }
                Ok(())
            },
        )
    })).await.map_err(|_| "保存放行配置中断，请重试。".to_string())??;
    Ok(browser_kill_switch_state(app))
}

#[tauri::command]
pub fn browser_kill_switch_set_enabled(
    app: tauri::AppHandle,
    enabled: bool,
) -> KillSwitchState {
    let snapshot = {
        let state = app.state::<super::Browser>();
        let mut ks = state.kill_switch.lock().unwrap();
        ks.enabled = enabled;
        if !enabled {
            apply_clear_alert(&mut ks);
        }
        publish_alert_state(&app, &ks);
        ks.clone()
    };
    if enabled {
        notify_browser_activity();
    }
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_monitor_backs_off_and_browser_launch_wakes_it_immediately() {
        assert_eq!(monitor_poll_interval(0), Duration::from_secs(60));
        assert_eq!(monitor_poll_interval(1), Duration::from_secs(15));
        assert_eq!(monitor_poll_interval(4), Duration::from_secs(15));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            // A launch signalled before the wait stores a permit: the 60s idle wait returns at once.
            notify_browser_activity();
            let started = std::time::Instant::now();
            wait_for_next_tick(IDLE_POLL).await;
            assert!(started.elapsed() < Duration::from_secs(5));
            // Without a signal the wait honours its interval.
            let started = std::time::Instant::now();
            wait_for_next_tick(Duration::from_millis(120)).await;
            assert!(started.elapsed() >= Duration::from_millis(100));
        });
    }

    #[test]
    fn managed_profile_scan_without_profiles_is_empty() {
        let root = std::env::temp_dir().join(format!(
            "claude-local-kill-switch-empty-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&root);
        assert!(running_managed_profiles(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn state_trigger_dismiss_and_auto_clear_never_block_relaunch() {
        let mut state = KillSwitchState::default();
        assert!(state.enabled);
        assert!(!state.triggered);
        assert!(!apply_clear_alert(&mut state));

        apply_trigger(
            &mut state,
            "tun_dropped",
            Some("US".into()),
            None,
            vec!["slot-a".into(), "slot-b".into()],
            1_700_000_000,
        );
        assert!(state.triggered);
        assert_eq!(state.reason_code.as_deref(), Some("tun_dropped"));
        assert_eq!(state.expected_country.as_deref(), Some("US"));
        assert_eq!(state.closed_slots, vec!["slot-a", "slot-b"]);

        assert!(apply_clear_alert(&mut state));
        assert!(!state.triggered);
        assert_eq!(state.reason_code, None);
        assert_eq!(state.expected_country, None);
        assert_eq!(state.observed_country, None);
        assert_eq!(state.triggered_at, None);
        assert!(state.closed_slots.is_empty());
        assert!(state.enabled);
    }

    #[test]
    fn tun_drop_requires_baseline_and_two_consecutive_confirmations() {
        let mut tracker = MonitorTracker::default();
        let tun_route = vec![RunningSlotRoute {
            slot: "slot-tun".into(),
            effective_proxy: String::new(),
            explicit_proxy: false,
            expected_country: Some("US".into()),
            acknowledged_purity_ip: None,
        }];

        // No browser running -> zero action, baseline stays false.
        let empty = tracker.on_slots_tick(true, &[], false, false);
        assert!(empty.trigger_tun_dropped.is_none());
        assert!(empty.recheck_tun_slots.is_empty());
        assert!(empty.probe_exit_slots.is_empty());

        // Tick 1 with TUN initially off -> eliminates 120s blind window via startup_tun_verify_slots + 0s exit probe!
        let init_off = tracker.on_slots_tick(true, &tun_route, false, false);
        assert!(init_off.trigger_tun_dropped.is_none());
        assert_eq!(init_off.startup_tun_verify_slots, vec!["slot-tun"]);
        assert_eq!(init_off.probe_exit_slots, vec!["slot-tun"]);

        // TUN observed active -> establishes per-slot baseline.
        let active_plan = tracker.on_slots_tick(true, &tun_route, true, false);
        assert!(active_plan.trigger_tun_dropped.is_none());
        assert!(tracker.slot_states["slot-tun"].tun_baseline_active);

        // First TUN drop -> requests 3s recheck, does not trigger immediately.
        let drop1 = tracker.on_slots_tick(true, &tun_route, false, true);
        assert!(drop1.trigger_tun_dropped.is_none());
        assert_eq!(drop1.recheck_tun_slots, vec!["slot-tun"]);
        assert_eq!(tracker.slot_states["slot-tun"].tun_drop_streak, 1);

        // Transient recovery on 3s recheck -> resets streak, no trigger.
        assert!(tracker
            .on_slots_tun_recheck(true, &tun_route, &drop1.recheck_tun_slots, true)
            .is_none());
        assert_eq!(tracker.slot_states["slot-tun"].tun_drop_streak, 0);

        // Another TUN drop followed by confirmed drop on recheck -> triggers Kill-Switch.
        let drop2 = tracker.on_slots_tick(true, &tun_route, false, true);
        assert_eq!(drop2.recheck_tun_slots, vec!["slot-tun"]);
        assert_eq!(
            tracker.on_slots_tun_recheck(true, &tun_route, &drop2.recheck_tun_slots, false),
            Some(Some("US".into()))
        );
    }

    #[test]
    fn explicit_proxy_bypasses_tun_drop_and_429_or_timeouts_never_trigger_drift() {
        let mut tracker = MonitorTracker::default();
        let proxy_route = vec![RunningSlotRoute {
            slot: "slot-proxy".into(),
            effective_proxy: "socks5://127.0.0.1:7899".into(),
            explicit_proxy: true,
            expected_country: Some("US".into()),
            acknowledged_purity_ip: None,
        }];

        // Explicit SOCKS5/HTTP proxy does not rely on TUN adapter and probes at 0s (tick 1) + every 2 ticks (30s).
        let p1 = tracker.on_slots_tick(true, &proxy_route, true, false);
        assert!(p1.trigger_tun_dropped.is_none());
        assert!(!tracker.slot_states["slot-proxy"].tun_baseline_active);
        assert_eq!(p1.probe_exit_slots, vec!["slot-proxy"]);

        let p2 = tracker.on_slots_tick(true, &proxy_route, false, false);
        assert!(p2.trigger_tun_dropped.is_none());
        assert_eq!(p2.probe_exit_slots, vec!["slot-proxy"]);

        // Transient errors (timeout, DNS failure, HTTP 429 rate_limited) never increment drift streak.
        for err in ["timeout", "network_error", "HTTP 429", "rate_limited"] {
            assert_eq!(
                tracker.on_exit_probe(Some("US"), Err(err), false),
                ExitProbeAction::IgnoredTransientError
            );
            assert_eq!(tracker.country_drift_streak, 0);
        }

        // First country mismatch -> requests recheck after 3s.
        assert_eq!(
            tracker.on_exit_probe(Some("US"), Ok("JP"), false),
            ExitProbeAction::RecheckExitAfterDelay {
                observed_country: "JP".into()
            }
        );
        assert_eq!(tracker.country_drift_streak, 1);

        // If recheck hits HTTP 429 / timeout -> resets streak instead of false triggering.
        assert_eq!(
            tracker.on_exit_probe(Some("US"), Err("rate_limited"), true),
            ExitProbeAction::IgnoredTransientError
        );
        assert_eq!(tracker.country_drift_streak, 0);

        // Two consecutive confirmed country mismatches -> triggers country_drift.
        assert_eq!(
            tracker.on_exit_probe(Some("US"), Ok("DE"), false),
            ExitProbeAction::RecheckExitAfterDelay {
                observed_country: "DE".into()
            }
        );
        assert_eq!(
            tracker.on_exit_probe(Some("US"), Ok("DE"), true),
            ExitProbeAction::TriggerCountryDrift {
                expected_country: "US".into(),
                observed_country: "DE".into(),
            }
        );

        // Unsupported exit countries (CN/HK/MO/RU/etc.) trigger immediately on first hit even when expected_country is None!
        for unsupported in ["CN", "HK", "RU"] {
            assert_eq!(
                tracker.on_exit_probe(None, Ok(unsupported), false),
                ExitProbeAction::TriggerCountryDrift {
                    expected_country: "US".into(),
                    observed_country: unsupported.into(),
                }
            );
        }
        // Supported US exit with expected_country == None (e.g. unaligned CN host with follow_machine=true) stays Healthy.
        assert_eq!(
            tracker.on_exit_probe(None, Ok("US"), false),
            ExitProbeAction::Healthy
        );
    }

    #[test]
    fn tray_icon_tinting_colors_opaque_pixels_and_preserves_transparent_background() {
        let mut rgba = vec![
            10, 20, 30, 0,   // transparent
            50, 60, 70, 32,  // threshold alpha (<= 32 untouched)
            80, 90, 100, 255 // opaque pixel -> tinted alert red
        ];
        tint_rgba_alert_red(&mut rgba);
        assert_eq!(&rgba[0..4], &[10, 20, 30, 0]);
        assert_eq!(&rgba[4..8], &[50, 60, 70, 32]);
        assert_eq!(&rgba[8..12], &[220, 38, 38, 255]);
    }

    #[test]
    fn per_slot_explicit_proxy_keeps_30s_cadence_alongside_tun_slot() {
        let dir = std::env::temp_dir().join(format!(
            "claude-local-ks-slots-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = dir.join("browser");
        let slot_a = "10000000000000000000000000000001";
        let slot_b = "10000000000000000000000000000002";
        let scope_a = root.join("contexts").join(slot_a);
        let scope_b = root.join("contexts").join(slot_b);
        fs::create_dir_all(scope_a.join("profile")).unwrap();
        fs::create_dir_all(scope_b.join("profile")).unwrap();
        fs::create_dir_all(root.join("profile")).unwrap();

        let mut cfg_a = super::super::config::Config::default();
        cfg_a.proxy = "socks5://127.0.0.1:7899".into();
        cfg_a.follow_machine = false;
        cfg_a.language = "en-US".into();
        cfg_a.timezone = "America/New_York".into();
        super::super::config::save(&scope_a, &cfg_a).unwrap();

        let mut cfg_b = super::super::config::Config::default();
        cfg_b.proxy = String::new(); // TUN-dependent slot
        cfg_b.follow_machine = false;
        cfg_b.language = "ja".into();
        cfg_b.timezone = "Asia/Tokyo".into();
        super::super::config::save(&scope_b, &cfg_b).unwrap();

        let mut cfg_legacy = super::super::config::Config::default();
        cfg_legacy.proxy = "http://127.0.0.1:7897".into();
        super::super::config::save(&root, &cfg_legacy).unwrap();

        let machine = super::super::config::Machine {
            platform: "windows".into(),
            version: "10.0.22631".into(),
            cores: 8,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en-US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into(), "Asia/Tokyo".into()],
            system_proxy: String::new(),
        };

        let profiles = vec![
            ("legacy".to_string(), root.join("profile")),
            (slot_a.to_string(), scope_a.join("profile")),
            (slot_b.to_string(), scope_b.join("profile")),
        ];
        let routes = inspect_slot_routes_for_profiles(&root, &profiles, Some(&machine));
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(routes.len(), 3);
        assert_eq!(routes[0].effective_proxy, "http://127.0.0.1:7897");
        assert_eq!(routes[1].effective_proxy, "socks5://127.0.0.1:7899");
        assert_eq!(routes[1].expected_country.as_deref(), Some("US"));
        assert_eq!(routes[2].effective_proxy, "");
        assert_eq!(routes[2].expected_country.as_deref(), Some("JP"));

        let mut tracker = MonitorTracker::default();
        // Tick 1 (0s): all 3 slots probe immediately (zero blind window).
        let t1 = tracker.on_slots_tick(true, &routes, true, false);
        assert_eq!(t1.probe_exit_slots, vec!["legacy", slot_a, slot_b]);
        // Tick 2 (30s): explicit proxy slots keep 30s cadence even while slot_b uses TUN!
        let t2 = tracker.on_slots_tick(true, &routes, true, false);
        assert_eq!(t2.probe_exit_slots, vec!["legacy", slot_a]);
        // Tick 3: none. Tick 4: explicit proxy slots only.
        let t3 = tracker.on_slots_tick(true, &routes, true, false);
        assert!(t3.probe_exit_slots.is_empty());
        let t4 = tracker.on_slots_tick(true, &routes, true, false);
        assert_eq!(t4.probe_exit_slots, vec!["legacy", slot_a]);
        // Ticks 5..=7: slot_b (TUN) does not probe until tick 8 (120s).
        let _ = tracker.on_slots_tick(true, &routes, true, false);
        let _ = tracker.on_slots_tick(true, &routes, true, false);
        let _ = tracker.on_slots_tick(true, &routes, true, false);
        let t8 = tracker.on_slots_tick(true, &routes, true, false);
        assert_eq!(t8.probe_exit_slots, vec!["legacy", slot_a, slot_b]);

        // Only slot_b (TUN) requests TUN recheck when tun_active drops; slot_a stays unaffected.
        let drop1 = tracker.on_slots_tick(true, &routes, false, false);
        assert_eq!(drop1.recheck_tun_slots, vec![slot_b]);
        assert_eq!(
            tracker.on_slots_tun_recheck(true, &routes, &drop1.recheck_tun_slots, false),
            Some(Some("JP".into()))
        );
    }

    #[test]
    fn initial_baseline_ip_and_dismiss_probe_verify_hosting_and_beforeunload_escalation() {
        let mut tracker = MonitorTracker::default();
        // First baseline IP must be verified before baseline_ip_verified becomes true.
        assert_eq!(
            tracker.observe_slot_ip_status("slot-a", Some("198.51.100.10")),
            IpObservation::InitialBaseline("198.51.100.10".into())
        );
        // Transient probe failure does NOT mark verified -> next tick retries verification!
        assert_eq!(
            tracker.observe_slot_ip_status("slot-a", Some("198.51.100.10")),
            IpObservation::InitialBaseline("198.51.100.10".into())
        );
        tracker.accept_slot_ip_verified("slot-a", "198.51.100.10");
        assert_eq!(
            tracker.observe_slot_ip_status("slot-a", Some("198.51.100.10")),
            IpObservation::Unchanged
        );
        assert_eq!(
            tracker.observe_slot_ip_status("slot-a", Some("198.51.100.20")),
            IpObservation::Changed("198.51.100.20".into())
        );

        // Simulated beforeunload blocking WM_CLOSE -> force_kill escalation closes process.
        let mut killed = false;
        let running = std::cell::Cell::new(true);
        force_quit_with_hooks(
            || Err("beforeunload timeout".into()),
            || Ok(running.get()),
            || {
                killed = true;
                running.set(false);
                Ok(true)
            },
        )
        .unwrap();
        assert!(killed);

        // If force_kill fails to clear running process, force_quit_with_hooks returns Err (no silent reset!).
        assert!(force_quit_with_hooks(
            || Ok(()),
            || Ok(true),
            || Ok(false),
        )
        .is_err());

        let mut ks = KillSwitchState::default();
        apply_trigger_with_failures(
            &mut ks,
            "exit_datacenter",
            Some("US".into()),
            Some("US".into()),
            vec![],
            vec!["slot-a".into()],
            1_700_000_001,
        );
        assert!(ks.triggered);
        assert_eq!(ks.failed_slots, vec!["slot-a"]);

        // Dismiss probe checks: hosting ISP (even with hosting: None) or TUN down or residual failed slots refuses dismiss.
        let dc_exit = super::super::network::Exit {
            ip: "104.18.0.1".into(),
            country: "US".into(),
            city: "Los Angeles".into(),
            timezone: "America/Los_Angeles".into(),
            isp: "DigitalOcean LLC".into(),
            asn: Some("AS14061".into()),
            hosting: None,
            hosting_source: None,
            hosting_error: None,
            ..Default::default()
        };
        assert!(!evaluate_dismiss_probe(false, false, Some(&dc_exit), Some("US")));
        let res_exit = super::super::network::Exit {
            ip: "73.1.2.3".into(),
            country: "US".into(),
            city: "San Jose".into(),
            timezone: "America/Los_Angeles".into(),
            isp: "Comcast Cable".into(),
            asn: Some("AS7922".into()),
            hosting: Some(false),
            hosting_source: Some("ipquery".into()),
            hosting_error: None,
            ..Default::default()
        };
        assert!(!evaluate_dismiss_probe(true, false, Some(&res_exit), Some("US")));
        assert!(!evaluate_dismiss_probe(false, true, Some(&res_exit), Some("US")));
        assert!(!evaluate_dismiss_probe(false, false, Some(&res_exit), Some("JP")));
        assert!(!evaluate_dismiss_probe(false, false, None, Some("US")));
        assert!(evaluate_dismiss_probe(false, false, Some(&res_exit), Some("US")));

        assert!(apply_clear_alert(&mut ks));
        assert!(!ks.triggered);
        assert!(ks.failed_slots.is_empty());
    }

    #[test]
    fn triggered_relaunch_blocks_aligned_tun_down_datacenter_drift_and_allows_healthy_recovery() {
        let mut tun_cfg = super::super::config::Config::default();
        tun_cfg.proxy = String::new();
        tun_cfg.follow_machine = true;

        let mut proxy_cfg = super::super::config::Config::default();
        proxy_cfg.proxy = "socks5://127.0.0.1:7899".into();
        proxy_cfg.follow_machine = false;
        proxy_cfg.language = "en-US".into();
        proxy_cfg.timezone = "America/New_York".into();

        let aligned_machine = super::super::config::Machine {
            platform: "Win32".into(),
            version: "10.0.26100".into(),
            cores: 8,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en-US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into()],
            system_proxy: "http://127.0.0.1:7897".into(),
        };
        assert!(!super::super::config::machine_is_restricted_region(&aligned_machine));

        let res_us = super::super::network::Exit {
            ip: "73.1.2.3".into(),
            country: "US".into(),
            city: "New York".into(),
            timezone: "America/New_York".into(),
            isp: "Comcast Cable".into(),
            asn: Some("AS7922".into()),
            hosting: Some(false),
            hosting_source: Some("ipquery".into()),
            hosting_error: None,
            ..Default::default()
        };
        let dc_us = super::super::network::Exit {
            ip: "198.51.100.99".into(),
            country: "US".into(),
            city: "Los Angeles".into(),
            timezone: "America/Los_Angeles".into(),
            isp: "Google Cloud".into(),
            asn: Some("AS15169".into()),
            hosting: Some(true),
            hosting_source: Some("ipquery".into()),
            hosting_error: None,
            ..Default::default()
        };
        let res_jp = super::super::network::Exit {
            country: "JP".into(),
            ..res_us.clone()
        };

        let expected = slot_expected_country(None, None, &tun_cfg, &aligned_machine);
        assert_eq!(expected.as_deref(), Some("US"));

        // G1-A: Aligned host (!machine_is_restricted_region) with non-empty system_proxy MUST STILL block TUN launch when !tun_active.
        assert!(evaluate_triggered_launch_route(
            false,
            &tun_cfg,
            false,
            Some(&res_us),
            expected.as_deref(),
        )
        .is_err());

        // G1-B: Datacenter exit, country drift, missing probe, or residual failed slots MUST block relaunch.
        assert!(evaluate_triggered_launch_route(
            false,
            &proxy_cfg,
            true,
            Some(&dc_us),
            Some("US"),
        )
        .is_err());
        assert!(evaluate_triggered_launch_route(
            false,
            &proxy_cfg,
            true,
            Some(&res_jp),
            Some("US"),
        )
        .is_err());
        assert!(evaluate_triggered_launch_route(false, &proxy_cfg, true, None, Some("US")).is_err());
        assert!(evaluate_triggered_launch_route(
            true,
            &proxy_cfg,
            true,
            Some(&res_us),
            Some("US"),
        )
        .is_err());

        // Healthy residential exit matching expected country passes for both TUN (tun_active=true) and explicit proxy.
        assert!(evaluate_triggered_launch_route(
            false,
            &tun_cfg,
            true,
            Some(&res_us),
            expected.as_deref(),
        )
        .is_ok());
        assert!(evaluate_triggered_launch_route(
            false,
            &proxy_cfg,
            false,
            Some(&res_us),
            Some("US"),
        )
        .is_ok());
    }

    #[test]
    fn failed_slots_rekill_spec_fires_independently_of_tick_parity_and_dual_tun_finds_later_expected_slot() {
        let mut ks = KillSwitchState::default();
        assert!(pending_failed_slot_rekill(&ks, ["slot-stuck"]).is_empty());
        apply_trigger_with_failures(
            &mut ks, "exit_datacenter", Some("US".into()), Some("US".into()),
            vec![], vec!["slot-stuck".into()], 1_700_000_010,
        );
        assert_eq!(pending_failed_slot_rekill(&ks, ["healthy", "slot-stuck"]),
            vec![(None, 0, "slot-stuck".into())]);
        assert!(pending_failed_slot_rekill(&ks, ["healthy"]).is_empty());
        ks.enabled = false;
        assert!(pending_failed_slot_rekill(&ks, ["slot-stuck"]).is_empty());

        // G4: !host_restricted with dual TUN slots where first slot has expected_country=None and second has Some("US").
        let routes = vec![
            RunningSlotRoute {
                slot: "aaa-no-country".into(),
                effective_proxy: String::new(),
                explicit_proxy: false,
                expected_country: None,
                acknowledged_purity_ip: None,
            },
            RunningSlotRoute {
                slot: "bbb-us".into(),
                effective_proxy: String::new(),
                explicit_proxy: false,
                expected_country: Some("US".into()),
                acknowledged_purity_ip: None,
            },
        ];
        let mut tracker = MonitorTracker::default();
        let plan = tracker.on_slots_tick(true, &routes, false, false);
        assert_eq!(
            plan.startup_tun_verify_slots,
            vec!["aaa-no-country", "bbb-us"]
        );
        let selected = select_startup_tun_verify_route(&routes, &plan.startup_tun_verify_slots, false)
            .expect("second TUN slot with expected_country must be selected when !host_restricted");
        assert_eq!(selected.slot, "bbb-us");
        assert_eq!(selected.expected_country.as_deref(), Some("US"));

        // When no TUN slot has expected_country and !host_restricted, selection returns None.
        let routes_none = vec![RunningSlotRoute {
            slot: "aaa-no-country".into(),
            effective_proxy: String::new(),
            explicit_proxy: false,
            expected_country: None,
            acknowledged_purity_ip: None,
        }];
        assert!(select_startup_tun_verify_route(
            &routes_none,
            &["aaa-no-country".into()],
            false
        )
        .is_none());
        assert!(select_startup_tun_verify_route(
            &routes_none,
            &["aaa-no-country".into()],
            true
        )
        .is_some());
    }

    #[test]
    fn p1_2_kill_switch_persisted_baseline_hydration_and_purity_or_asn_drift_classification() {
        let base = super::super::network::ExitBaseline {
            ip: "203.0.113.10".into(),
            asn: Some("AS7922".into()),
            city: Some("San Jose".into()),
            country: Some("US".into()),
            rir: Some("ARIN".into()),
            is_residential: Some(true),
            is_broadcast: Some(false),
            subnet_proxy_count: Some(0),
            observed_at: Some(1_700_000_000),
        };
        let mut tracker = MonitorTracker::default();
        tracker.hydrate_slot_baseline("slot-a", &base);
        let hydrated = tracker.slot_baseline("slot-a").unwrap();
        assert_eq!(hydrated.asn.as_deref(), Some("AS7922"));
        assert_eq!(hydrated.city.as_deref(), Some("San Jose"));

        let clean = super::super::network::Exit {
            ip: "203.0.113.10".into(),
            country: "US".into(),
            city: "San Jose".into(),
            timezone: "America/Los_Angeles".into(),
            isp: "Comcast Cable".into(),
            asn: Some("AS7922".into()),
            hosting: Some(false),
            is_residential: Some(true),
            is_broadcast: Some(false),
            rir: Some("ARIN".into()),
            ..Default::default()
        };
        assert_eq!(classify_kill_switch_exit_violation(&clean, Some(&hydrated)), None);

        let bcast = super::super::network::Exit {
            is_broadcast: Some(true),
            ..clean.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation(&bcast, Some(&hydrated)),
            Some("exit_broadcast")
        );
        assert!(!evaluate_dismiss_probe(false, false, Some(&bcast), Some("US")));

        let non_res = super::super::network::Exit {
            is_residential: Some(false),
            ..clean.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation(&non_res, Some(&hydrated)),
            Some("exit_non_residential")
        );
        let dirty_sub = super::super::network::Exit {
            subnet_proxy_count: Some(5),
            ..clean.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation(&dirty_sub, Some(&hydrated)),
            Some("exit_non_residential")
        );
        let rir_bad = super::super::network::Exit {
            rir: Some("RIPE".into()),
            ..clean.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation(&rir_bad, Some(&hydrated)),
            Some("exit_non_residential")
        );

        let asn_drifted = super::super::network::Exit {
            isp: "AT&T Services".into(),
            asn: Some("AS7018".into()),
            ..clean.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation(&asn_drifted, Some(&hydrated)),
            Some("exit_asn_drift")
        );

        let mut proxy_cfg = super::super::config::Config::default();
        proxy_cfg.proxy = "socks5://127.0.0.1:7901".into();
        let err = evaluate_triggered_launch_route(false, &proxy_cfg, true, Some(&bcast), Some("US"))
            .unwrap_err();
        assert!(err.contains("广播段"));
    }

    #[test]
    fn acknowledged_purity_ip_waives_pinned_non_residential_only_without_weakening_hard_guards() {
        let non_res_ny = super::super::network::Exit {
            ip: "198.51.100.57".into(),
            country: "US".into(),
            city: "New York".into(),
            timezone: "America/New_York".into(),
            isp: "GTT Communications".into(),
            asn: Some("AS3257".into()),
            hosting: Some(true),
            is_residential: Some(false),
            is_broadcast: Some(false),
            subnet_proxy_count: Some(4),
            rir: Some("ARIN".into()),
            ..Default::default()
        };
        let ny_baseline = super::super::network::ExitBaseline::from_exit(&non_res_ny, 1_700_000_000);

        // Without acknowledgement -> strictly blocked as exit_non_residential.
        assert_eq!(
            classify_kill_switch_exit_violation_with_ack(&non_res_ny, Some(&ny_baseline), None),
            Some("exit_non_residential")
        );
        assert!(!evaluate_dismiss_probe_with_ack(
            false,
            false,
            Some(&non_res_ny),
            Some("US"),
            None
        ));

        // With exact acknowledged IP on a supported US exit -> purity waived cleanly.
        assert_eq!(
            classify_kill_switch_exit_violation_with_ack(
                &non_res_ny,
                Some(&ny_baseline),
                Some("198.51.100.57")
            ),
            None
        );
        assert!(evaluate_dismiss_probe_with_ack(
            false,
            false,
            Some(&non_res_ny),
            Some("US"),
            Some("198.51.100.57")
        ));

        let mut ack_cfg = super::super::config::Config::default();
        ack_cfg.proxy = "socks5://127.0.0.1:7901".into();
        ack_cfg.acknowledged_purity_ip = Some("198.51.100.57".into());
        assert!(evaluate_triggered_launch_route(
            false,
            &ack_cfg,
            false,
            Some(&non_res_ny),
            Some("US")
        )
        .is_ok());

        // Different IP -> STILL blocked immediately!
        let other_dirty = super::super::network::Exit {
            ip: "198.51.100.99".into(),
            ..non_res_ny.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation_with_ack(
                &other_dirty,
                Some(&ny_baseline),
                Some("198.51.100.57")
            ),
            Some("exit_non_residential")
        );
        assert!(evaluate_triggered_launch_route(
            false,
            &ack_cfg,
            false,
            Some(&other_dirty),
            Some("US")
        )
        .is_err());

        // Restricted country (HK/CN) -> NEVER waived even if IP matches!
        let hk_exit = super::super::network::Exit {
            country: "HK".into(),
            ..non_res_ny.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation_with_ack(
                &hk_exit,
                Some(&ny_baseline),
                Some("198.51.100.57")
            ),
            Some("exit_non_residential")
        );
        assert!(evaluate_triggered_launch_route(
            false,
            &ack_cfg,
            false,
            Some(&hk_exit),
            Some("US")
        )
        .is_err());

        // Cross-country drift (US -> JP) -> STILL blocked!
        let jp_exit = super::super::network::Exit {
            country: "JP".into(),
            ..non_res_ny.clone()
        };
        assert!(evaluate_triggered_launch_route(
            false,
            &ack_cfg,
            false,
            Some(&jp_exit),
            Some("US")
        )
        .is_err());

        // ASN drift -> STILL triggers exit_asn_drift even on acknowledged IP!
        let asn_drifted = super::super::network::Exit {
            asn: Some("AS7018".into()),
            isp: "AT&T Services".into(),
            ..non_res_ny.clone()
        };
        assert_eq!(
            classify_kill_switch_exit_violation_with_ack(
                &asn_drifted,
                Some(&ny_baseline),
                Some("198.51.100.57")
            ),
            Some("exit_asn_drift")
        );

        // TUN down without explicit proxy -> STILL blocked even with acknowledged_purity_ip!
        let mut tun_ack_cfg = super::super::config::Config::default();
        tun_ack_cfg.proxy = String::new();
        tun_ack_cfg.acknowledged_purity_ip = Some("198.51.100.57".into());
        assert!(evaluate_triggered_launch_route(
            false,
            &tun_ack_cfg,
            false,
            Some(&non_res_ny),
            Some("US")
        )
        .is_err());

        // Only purity / ASN reasons are acknowledgeable; TUN drop and country drift never are.
        assert!(is_acknowledgeable_exit_reason("exit_non_residential"));
        assert!(is_acknowledgeable_exit_reason("exit_broadcast"));
        assert!(is_acknowledgeable_exit_reason("exit_datacenter"));
        assert!(is_acknowledgeable_exit_reason("exit_asn_drift"));
        assert!(!is_acknowledgeable_exit_reason("tun_dropped"));
        assert!(!is_acknowledgeable_exit_reason("country_drift"));
    }

    #[test]
    fn healthy_relaunch_clears_global_alert_without_wiping_other_slot_and_prunes_exited_failed_slots() {
        let mut ks = KillSwitchState::default();
        ks.put_alert(
            None,
            SlotKillSwitchAlert {
                reason_code: "tun_dropped".into(),
                expected_country: Some("US".into()),
                observed_country: None,
                triggered_at: 100,
                closed_slots: vec!["slot-tun".into()],
                failed_slots: vec!["slot-stuck".into()],
                observed_ip: None,
                probe_slot: Some("slot-tun".into()),
                revision: 1,
                closing: false,
            },
        );
        ks.put_alert(
            Some("slot-b".into()),
            SlotKillSwitchAlert {
                reason_code: "exit_non_residential".into(),
                expected_country: Some("US".into()),
                observed_country: Some("US".into()),
                triggered_at: 101,
                closed_slots: vec!["slot-b".into()],
                failed_slots: Vec::new(),
                observed_ip: Some("198.51.100.42".into()),
                probe_slot: Some("slot-b".into()),
                revision: 2,
                closing: false,
            },
        );

        // Residual failed slot still running -> healthy launch must NOT clear global_alert yet.
        assert!(!ks.clear_healthy_launch_alerts("slot-tun"));
        assert!(ks.global_alert.is_some());

        // Once slot-stuck exits on its own, pruning removes it from failed_slots and adds to closed_slots.
        assert!(ks.prune_exited_failed_slots(["slot-other"]));
        assert!(ks.global_alert.as_ref().unwrap().failed_slots.is_empty());
        assert!(ks
            .global_alert
            .as_ref()
            .unwrap()
            .closed_slots
            .contains(&"slot-stuck".to_string()));
        assert!(ks.failed_slots.is_empty());

        // Now healthy relaunch clears global_alert while preserving unrelated slot-b alert.
        assert!(ks.clear_healthy_launch_alerts("slot-tun"));
        assert!(ks.global_alert.is_none());
        assert!(ks.triggered);
        assert_eq!(ks.triggered_slot.as_deref(), Some("slot-b"));
        assert_eq!(ks.reason_code.as_deref(), Some("exit_non_residential"));
        assert_eq!(ks.observed_ip.as_deref(), Some("198.51.100.42"));
    }
}
