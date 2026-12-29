// [INPUT]: 受管伴生浏览器各启动入口（`launch`、`windows`、`linux`、`mod` macOS、`oauth_route`、`quota_connection`、`quota_existing`）的槽位、配置、机器快照与启动意图。
// [OUTPUT]: 统一冷启预检门面 `BrowserLauncher`（断路器告警态路线核验 + `preflight_browser_launch_policy` + MV3 `quota_bridge` 修订完整性防篡改校验）与 RAII `PendingLaunchGuard`（Drop 时自动清理未提交冷启的会话/快照并后台回收子进程句柄）。
// [POS]: `browser` 统一冷启安全门面；任何冷启动入口必须经 `BrowserLauncher::preflight` 并由 `PendingLaunchGuard` 托管子进程就绪，杜绝漏检与子进程句柄泄漏。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
use super::{config, kill_switch, launch, Browser, LaunchRuntimeSnapshot};
use std::path::{Path, PathBuf};

/// 统一冷启安全预检门面：集中强制执行断路器健康校验、出口国家/回环/TUN 预检与 MV3 扩展修订防篡改检查。
pub(super) struct BrowserLauncher;

impl BrowserLauncher {
    pub(super) fn preflight(
        app: &tauri::AppHandle,
        slot: Option<&str>,
        config: &config::Config,
        machine: &config::Machine,
        check_upstream_exit: bool,
        options: config::LaunchOptions,
    ) -> Result<(), String> {
        kill_switch::ensure_launch_route_healthy_when_triggered(app, slot, config, machine)?;
        config::preflight_browser_launch_policy(config, machine, check_upstream_exit)?;
        Self::verify_bridge_revision(options)?;
        Ok(())
    }

    pub(super) fn verify_bridge_revision(options: config::LaunchOptions) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        if options.enable_quota_bridge && config::current_quota_bridge_revision().is_empty() {
            return Err("quotaOnline.unavailable".into());
        }
        #[cfg(not(target_os = "windows"))]
        let _ = options;
        Ok(())
    }
}

/// RAII 冷启就绪守卫：托管新启动的子进程，直到显式调用 `commit()` 才记录 `launched_config` 并移交后台 `wait()`；
/// 任何提前返回、错误或 panic 均自动触发 `cleanup_unverified_pending` 清理未验证会话/快照并回收子进程句柄。
pub(super) struct PendingLaunchGuard<'a> {
    state: &'a Browser,
    scope: PathBuf,
    slot: String,
    child: Option<std::process::Child>,
    reap_on_drop: bool,
}

impl<'a> PendingLaunchGuard<'a> {
    pub(super) fn new(
        state: &'a Browser,
        scope: &Path,
        slot: &str,
        child: std::process::Child,
    ) -> Self {
        Self {
            state,
            scope: scope.to_path_buf(),
            slot: slot.to_string(),
            child: Some(child),
            reap_on_drop: true,
        }
    }

    pub(super) fn wait_ready_and_commit(
        mut self,
        profile: &Path,
        desired: &LaunchRuntimeSnapshot,
        record_snapshot: bool,
    ) -> Result<std::process::Child, String> {
        let child = self
            .child
            .as_mut()
            .expect("PendingLaunchGuard child present before commit");
        launch::wait_scope_launch_ready(profile, child)?;
        if record_snapshot {
            self.state
                .record_launched_config(&self.scope, &self.slot, desired);
        }
        Ok(self
            .child
            .take()
            .expect("PendingLaunchGuard child present on commit"))
    }
}

impl Drop for PendingLaunchGuard<'_> {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            launch::cleanup_unverified_pending(
                self.state,
                &self.scope,
                &self.slot,
                child,
                self.reap_on_drop,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn spawn_quick_exit() -> std::process::Child {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            Command::new("cmd")
                .creation_flags(0x0800_0000)
                .args(["/C", "exit", "0"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Command::new("sh")
                .args(["-c", "exit 0"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        }
    }

    #[test]
    fn pending_launch_guard_cleans_unverified_slot_state_on_drop() {
        let scope = crate::browser::tests::sample();
        let state = Browser::default();
        let snap = LaunchRuntimeSnapshot {
            proxy: String::new(),
            effective_proxy: String::new(),
            region_id: "US".into(),
            language: "en-US".into(),
            timezone: "America/New_York".into(),
            seed: 99,
            native_graphics: true,
            enable_quota_bridge: false,
            quota_bridge_doc_start: false,
            quota_bridge_spa_compat: false,
            quota_bridge_revision: String::new(),
            forbid_quota_bridge: false,
            disable_features: String::new(),
            ipv6_probe_false: true,
            ech_grease_preserved: true,
            login_attestation_compat: true,
        };
        state.record_launched_config(&scope, "slot-guard", &snap);
        state.publish_session(
            "tok-guard".into(),
            crate::browser::Session {
                order: 0,
                slot: "slot-guard".into(),
                config: config::Config::default(),
                report: None,
                received_at: None,
                shutdown: None,
            },
        );
        {
            let _guard = PendingLaunchGuard::new(&state, &scope, "slot-guard", spawn_quick_exit());
            // Drop without commit -> must invalidate session & clear launch snapshot!
        }
        assert!(state.read_launched_config(&scope, "slot-guard").is_none());
        assert!(!state.has_slot_session("slot-guard"));
        let _ = std::fs::remove_dir_all(scope);
    }

    #[test]
    fn launcher_bridge_revision_check_passes_for_non_bridge_purposes() {
        let opts = config::LaunchOptions::for_purpose(config::LaunchPurpose::OAuth);
        assert!(BrowserLauncher::verify_bridge_revision(opts).is_ok());
    }
}
