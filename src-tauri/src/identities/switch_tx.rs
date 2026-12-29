// [INPUT]: Store 引用、目标身份 ID（32-hex 或 "empty"）、出站保存名、Policy、Reporter 与可选交接范围 HandoffScope。
// [OUTPUT]: 编译期五阶段 Typestate 状态机 `SwitchTx<'a, S>`（`PreflightChecked -> BaselinePersisted -> OutgoingArchived -> WorkspaceMutated -> Committed`），在类型系统层面令「未先落盘 `proxy_baseline` 就修改 `settings(.local).json` / 工作区」不可表达，并 100% 保持既有切号、同号快路径、回滚与进度日志语义。
// [POS]: 身份切换五阶段工作区事务状态机；由 `store.rs::Store::switch_with_handoff_scope` 委托执行。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{
    archive::{Manifest, Stage},
    database::{PreSwitchSnapshot, Record},
    store::{
        extract_http_proxy_from_env_map, problem, ProxyBaselineSnapshot, Store,
        PROXY_BASELINE_STATE_KEY,
    },
    Policy,
};
use crate::{
    cleaner::identity::{self, Source},
    progress::Reporter,
};
use std::path::PathBuf;

/// Stage 1: Preflight checks passed (no pending recovery, target not banned,
/// background-only daemon parked, idle target slot synced, incoming archive verified,
/// and proxy baseline plan computed).
pub(super) struct PreflightChecked {
    live_key: Option<String>,
    incoming: Option<Stage>,
    settings_path: PathBuf,
    settings_local_path: PathBuf,
    outgoing_live: super::profile::Current,
    outgoing_summary: super::profile::Summary,
    active_proxy_baseline: Option<ProxyBaselineSnapshot>,
    pre_switch_live_settings_env: Option<serde_json::Map<String, serde_json::Value>>,
    pre_switch_live_settings_local_env: Option<serde_json::Map<String, serde_json::Value>>,
    incoming_slot_proxy: Option<String>,
    pre_switch_proxy: Option<serde_json::Map<String, serde_json::Value>>,
    next_proxy_baseline: Option<ProxyBaselineSnapshot>,
}

/// Stage 2: Incoming slot proxy baseline persisted into SQLite `state.proxy_baseline`
/// strictly BEFORE any outgoing archive mutation or live workspace/settings edit can
/// compile.
pub(super) struct BaselinePersisted {
    preflight: PreflightChecked,
    next_proxy_baseline_encoded: Option<String>,
    baseline_written: bool,
}

/// Stage 3: Outgoing live workspace archived & verified (`.baga`), `PreSwitchSnapshot`
/// captured, `db.pending` installed, live process & source-fingerprint guards verified,
/// and handoff/usage pre-switch boundaries captured.
pub(super) struct OutgoingArchived {
    baseline: BaselinePersisted,
    record: Record,
    outgoing_manifest: Manifest,
    pre_snap: PreSwitchSnapshot,
    current: Vec<(usize, Source)>,
    next: Vec<(usize, Source)>,
    handoff_draft: Option<super::handoff::HandoffDraft>,
}

/// Stage 4: Live workspace cleared, credentials scrubbed, incoming archive restored,
/// proxy env aligned/restored, cleanroom caches & desktop residue sanitized, isolated
/// device identity stamped, and pre-commit `verify_switch_isolation` passed.
pub(super) struct WorkspaceMutated {
    archived: OutgoingArchived,
    proxy_env_mutated: bool,
    pending_empty_device_id: Option<String>,
}

/// Stage 5: Single `BEGIN IMMEDIATE` transaction committed, handoff/usage finalized,
/// database compacted, superseded archives reclaimed, warming promotion finished,
/// and post-commit isolation verified.
pub(super) struct Committed;

pub(super) enum PreflightOutcome<'a> {
    AlreadyActive,
    Proceed(Box<SwitchTx<'a, PreflightChecked>>),
}

/// Five-stage Typestate transaction for `Store::switch`.
///
/// The type system enforces:
/// `PreflightChecked` -> `BaselinePersisted` -> `OutgoingArchived` -> `WorkspaceMutated` -> `Committed`.
/// Because `mutate_workspace` is defined ONLY on `SwitchTx<'a, OutgoingArchived>` (which
/// can only be produced from `SwitchTx<'a, BaselinePersisted>`), mutating `~/.claude/settings.json`
/// before persisting `proxy_baseline` is unrepresentable at compile time.
pub(super) struct SwitchTx<'a, S> {
    store: &'a mut Store,
    target: &'a str,
    name: &'a str,
    policy: &'a Policy,
    reporter: &'a Reporter,
    scope: super::handoff::HandoffScope<'a>,
    state: S,
}

impl<'a> SwitchTx<'a, ()> {
    pub(super) fn execute(
        store: &'a mut Store,
        target: &'a str,
        name: &'a str,
        policy: &'a Policy,
        reporter: &'a Reporter,
        scope: super::handoff::HandoffScope<'a>,
    ) -> Result<(), String> {
        match SwitchTx::preflight(store, target, name, policy, reporter, scope)? {
            PreflightOutcome::AlreadyActive => Ok(()),
            PreflightOutcome::Proceed(tx) => {
                let _committed: SwitchTx<'_, Committed> = tx
                    .persist_baseline()?
                    .archive_outgoing()?
                    .mutate_workspace()?
                    .commit()?;
                Ok(())
            }
        }
    }

    pub(super) fn preflight(
        store: &'a mut Store,
        target: &'a str,
        name: &'a str,
        policy: &'a Policy,
        reporter: &'a Reporter,
        scope: super::handoff::HandoffScope<'a>,
    ) -> Result<PreflightOutcome<'a>, String> {
        store.last_handoff = None;
        if store.db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        if target != "empty" && super::banned::load_ids_strict(&store.vault)?.contains(target) {
            return Err(
                "该账号已移入封禁归档区；如需切入 CLI，请先在封禁归档区将其恢复为正常账号。"
                    .into(),
            );
        }
        #[cfg(not(test))]
        let _ = crate::cleaner::park_if_only_background_in(store.vault.parent());
        #[cfg(test)]
        if identity::root().ok().as_ref() == Some(&store.home) {
            let _ = crate::cleaner::park_if_only_background_in(store.vault.parent());
        }
        if target != "empty" {
            let target_rec = store.record(target)?;
            if let Some(app_dir) = store.vault.parent() {
                let slot_dir = app_dir.join("cli-slots").join(target);
                if slot_dir.exists() {
                    if !store.slot_live_pids(&slot_dir).is_empty()
                        || super::orchestrator::slot_lease_fresh_by_mtime(&slot_dir)
                    {
                        return Err("relay.error.targetSlotBusy".into());
                    }
                    if !slot_dir.join(".slot-drifted").exists() {
                        match store.sync_slot_credentials(target, &slot_dir) {
                            Ok(_) => {
                                super::orchestrator::scrub_idle_slot_artifacts(&slot_dir);
                                if let Some(acct_key) = target_rec.account_key.as_deref() {
                                    let _ = super::usage::collect_slot_usage(
                                        &store.vault,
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
        let live_key = super::catalog::live_key(&store.home, &store.key)?;
        reporter.log("validate", "ok", "当前本地身份已核对。", 1, Some(1));
        if target != "empty" && live_key.is_some() && store.record(target)?.account_key == live_key {
            // 当前账号仍是最新状态；避免用自己的旧快照覆盖当前刷新过的登录。
            store.stamp_isolated_device_identity(target)?;
            let _ = identity::sanitize_desktop_residue_for_switch(&store.home);
            reporter.log("commit", "running", "正在保存当前身份选择。", 0, Some(1));
            store.db.complete(target)?;
            store.sync_active_settings_proxy(Some(target))?;
            store.db.compact()?;
            super::usage::commit_switch_boundary(&store.vault, &store.home, live_key.as_deref());
            let _ = store.collect_generations();
            reporter.log("commit", "ok", "当前身份选择已保存。", 1, Some(1));
            reporter.log("verify", "ok", "当前身份已经是所选身份。", 1, Some(1));
            return Ok(PreflightOutcome::AlreadyActive);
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
            let stage = store.load(&store.record(target)?)?;
            reporter.log(
                "verify_archive",
                "ok",
                "目标身份归档已完整验收。",
                1,
                Some(1),
            );
            Some(stage)
        };

        let settings_path = store.home.join(".claude/settings.json");
        let settings_local_path = store.home.join(".claude/settings.local.json");
        let outgoing_ledger = super::profile::read_ledger_root(&store.vault);
        let outgoing_live = super::profile::read_live_with_ledger(
            &store.home,
            &store.vault,
            outgoing_ledger.as_ref(),
        );
        let outgoing_summary = super::profile::Summary::from_current(&outgoing_live);
        let active_proxy_baseline = store.read_proxy_baseline();
        let promotion_id = if target == "empty" {
            store
                .db
                .get("browser.promotion")
                .ok()
                .flatten()
                .filter(|id| super::valid_id(id))
        } else {
            None
        };
        let pre_switch_live_settings_env = Store::read_live_settings_proxy_env(&settings_path);
        let pre_switch_live_settings_local_env =
            Store::read_live_settings_proxy_env(&settings_local_path);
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
            store.vault.parent().and_then(|app_dir| {
                let relay_cfg = super::orchestrator::config::load_config(app_dir);
                relay_cfg
                    .slot_proxies
                    .get(target)
                    .and_then(|raw| super::orchestrator::config::normalize_proxy_to_http(raw))
            })
        } else if let Some(ref promo_id) = promotion_id {
            store
                .read_bound_browser_http_proxy(promo_id)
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
        // Never gate `pre_switch_proxy` on `policy.settings`: machine-level global baseline
        // must survive `policy.settings == false` switches as well.
        let pre_switch_proxy = if target != "empty" {
            baseline_global_proxy
        } else {
            None
        };
        let next_proxy_baseline = incoming_slot_proxy
            .as_ref()
            .map(|proxy| ProxyBaselineSnapshot {
                settings_env: baseline_settings_env,
                settings_local_env: baseline_settings_local_env,
                applied_slot_id: promotion_id.unwrap_or_else(|| target.to_string()),
                applied_proxy: proxy.clone(),
            });

        Ok(PreflightOutcome::Proceed(Box::new(SwitchTx {
            store,
            target,
            name,
            policy,
            reporter,
            scope,
            state: PreflightChecked {
                live_key,
                incoming,
                settings_path,
                settings_local_path,
                outgoing_live,
                outgoing_summary,
                active_proxy_baseline,
                pre_switch_live_settings_env,
                pre_switch_live_settings_local_env,
                incoming_slot_proxy,
                pre_switch_proxy,
                next_proxy_baseline,
            },
        })))
    }
}

impl<'a> SwitchTx<'a, PreflightChecked> {
    /// Stage 1 -> Stage 2: Persist `proxy_baseline` into SQLite BEFORE any outgoing
    /// pending record or workspace mutation can run.
    pub(super) fn persist_baseline(self) -> Result<SwitchTx<'a, BaselinePersisted>, String> {
        let next_proxy_baseline_encoded = match self.state.next_proxy_baseline.as_ref() {
            Some(snap) => Some(serde_json::to_string(snap).map_err(problem)?),
            None => None,
        };
        let mut baseline_written = false;
        if let Some(ref encoded) = next_proxy_baseline_encoded {
            self.store.db.set_state(PROXY_BASELINE_STATE_KEY, encoded)?;
            baseline_written = true;
        }
        Ok(SwitchTx {
            store: self.store,
            target: self.target,
            name: self.name,
            policy: self.policy,
            reporter: self.reporter,
            scope: self.scope,
            state: BaselinePersisted {
                preflight: self.state,
                next_proxy_baseline_encoded,
                baseline_written,
            },
        })
    }
}

impl<'a> SwitchTx<'a, BaselinePersisted> {
    fn restore_prior_baseline_if_written(&self) {
        if self.state.baseline_written {
            let _ = self
                .store
                .save_proxy_baseline(self.state.preflight.active_proxy_baseline.as_ref());
        }
    }

    /// Stage 2 -> Stage 3: Pack & verify outgoing archive, install `db.pending`,
    /// capture usage/handoff boundaries, and run pre-clear process & fingerprint checks.
    pub(super) fn archive_outgoing(self) -> Result<SwitchTx<'a, OutgoingArchived>, String> {
        // The outgoing account may be an unsaved Pro account while promotion has
        // reserved a warming ID. Never assign that reservation to the outgoing archive.
        let suppress = match (self.store.db.get("browser.promotion"), self.store.db.get("active")) {
            (Ok(promo), Ok(active)) => promo.is_some() && active.as_deref() != Some("empty"),
            (Err(e), _) | (_, Err(e)) => {
                self.restore_prior_baseline_if_written();
                return Err(e);
            }
        };
        self.store.suppress_browser_draft = self.store.suppress_browser_draft || suppress;
        let outgoing_result = self
            .store
            .save_verified(self.name, self.policy, self.reporter);
        self.store.suppress_browser_draft = false;
        let outgoing = match outgoing_result {
            Ok(v) => v,
            Err(err) => {
                self.restore_prior_baseline_if_written();
                return Err(err);
            }
        };
        let record = outgoing.record;
        let outgoing_manifest = outgoing.manifest;
        let pre_snap = match self.store.db.snapshot_before_switch(&record.id, self.target) {
            Ok(snap) => snap,
            Err(err) => {
                self.store.remove_unreferenced_archive_now(&record.archive);
                let _ = self.store.collect_generations();
                self.restore_prior_baseline_if_written();
                return Err(err);
            }
        };
        if let Err(error) = self.store.db.pending(&record, self.target) {
            self.store.remove_unreferenced_archive_now(&record.archive);
            let _ = self.store.collect_generations();
            self.restore_prior_baseline_if_written();
            return Err(error);
        }
        let current = Store::selected_manifest(&outgoing_manifest, self.policy);
        let next = self
            .state
            .preflight
            .incoming
            .as_ref()
            .map(|s| Store::selected(s, self.policy))
            .unwrap_or_default();

        let pre_clear: Result<Option<super::handoff::HandoffDraft>, String> = (|| {
            self.store.stopped()?;
            // Capture outgoing requests against the verified live HMAC identity before
            // cleanup can rewrite shared project-session attribution markers.
            super::usage::collect_before_switch(
                &self.store.vault,
                &self.store.home,
                self.state.preflight.live_key.as_deref(),
            );
            let mut extra_exact: Vec<String> = Vec::new();
            if let Some(ref email) = self.state.preflight.outgoing_live.email {
                extra_exact.push(email.clone());
            }
            if let Some(ref org) = self.state.preflight.outgoing_live.organization {
                extra_exact.push(org.clone());
            }
            if let Some(ref qid) = self.state.preflight.outgoing_live.quota_identity {
                extra_exact.push(qid.clone());
            }
            if let Some(ref lk) = self.state.preflight.live_key {
                extra_exact.push(lk.clone());
            }
            let mut extra_aliases: Vec<String> = vec![self.name.to_string()];
            if let Some(ref n) = self.state.preflight.outgoing_live.display_name {
                extra_aliases.push(n.clone());
            }
            if let Some(ref org) = self.state.preflight.outgoing_live.organization {
                extra_aliases.push(org.clone());
            }
            if let Ok(recs) = self.store.db.records() {
                for r in recs {
                    extra_aliases.push(r.name);
                }
            }
            let draft = super::handoff::capture_handoff_draft(
                &self.store.home,
                &extra_exact,
                &extra_aliases,
                self.scope,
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
            if self.store.fail_before_clear {
                return Err("fixture pre-clear abort".into());
            }
            Ok(draft)
        })();

        let handoff_draft = match pre_clear {
            Ok(draft) => draft,
            Err(error) => {
                self.reporter.log(
                    "rollback",
                    "running",
                    "身份未修改，正在撤销切换记录。",
                    0,
                    Some(1),
                );
                self.store
                    .db
                    .abort_pending(&pre_snap, &record.id, self.target)?;
                self.restore_prior_baseline_if_written();
                self.store.remove_unreferenced_archive_now(&record.archive);
                let _ = self.store.collect_generations();
                self.reporter
                    .log("rollback", "ok", "原身份选择已保留。", 1, Some(1));
                return Err(error);
            }
        };

        Ok(SwitchTx {
            store: self.store,
            target: self.target,
            name: self.name,
            policy: self.policy,
            reporter: self.reporter,
            scope: self.scope,
            state: OutgoingArchived {
                baseline: self.state,
                record,
                outgoing_manifest,
                pre_snap,
                current,
                next,
                handoff_draft,
            },
        })
    }
}

fn rollback_mutated(
    store: &mut Store,
    target: &str,
    reporter: &Reporter,
    archived: &OutgoingArchived,
    proxy_env_mutated: bool,
    error: String,
) -> String {
    reporter.log("rollback", "running", "切换失败，正在恢复原身份。", 0, None);
    #[cfg(windows)]
    if identity::root().ok().as_ref() == Some(&store.home) {
        crate::cleaner::wait_claude_workspace_handles_released(&store.home, 400);
    }
    let preflight = &archived.baseline.preflight;
    if store.stopped_for_rollback().is_ok() {
        let rollback = (|| -> Result<(), String> {
            let outgoing = store.load(&archived.record)?;
            store.clear_for_rollback(&archived.next, reporter)?;
            store.clear_for_rollback(&archived.current, reporter)?;
            identity::clear_stale_locks(&store.home);
            let live = store.snapshot_keys()?;
            store.keys(&live, false, &outgoing.manifest.policy)?;
            store.restore(
                &outgoing,
                &archived.current,
                &outgoing.manifest.policy,
                reporter,
                "rollback",
                true,
            )?;
            let _ = identity::maintain_account_caches(&store.home);
            let _ = identity::sanitize_desktop_residue_for_switch(&store.home);
            if proxy_env_mutated {
                let _ = store.restore_settings_proxy_env_baseline(
                    &preflight.settings_path,
                    preflight.pre_switch_live_settings_env.as_ref(),
                );
                if Store::settings_has_proxy_env_keys(&preflight.settings_local_path)
                    || preflight.pre_switch_live_settings_local_env.is_some()
                {
                    let _ = store.restore_settings_proxy_env_baseline(
                        &preflight.settings_local_path,
                        preflight.pre_switch_live_settings_local_env.as_ref(),
                    );
                }
            }
            let _ = store.save_proxy_baseline(preflight.active_proxy_baseline.as_ref());
            if !archived.record.empty {
                store.stamp_isolated_device_identity(&archived.record.id)?;
            }
            if super::catalog::live_key(&store.home, &store.key)? != preflight.live_key {
                return Err("身份归档读写或验证失败；请保留暂存文件并重试。".into());
            }
            if archived.pre_snap.prior_record.is_none() {
                store
                    .db
                    .abort_pending(&archived.pre_snap, &archived.record.id, target)?;
                store.remove_unreferenced_archive_now(&archived.record.archive);
            } else {
                store.db.complete(&archived.record.id)?;
                let _ = store.db.compact();
                if let Some(ref prior) = archived.pre_snap.prior_record {
                    if prior.archive != archived.record.archive {
                        store.remove_unreferenced_archive_now(&prior.archive);
                    }
                }
                if archived.record.empty {
                    store.remove_unreferenced_archive_now(&archived.record.archive);
                }
            }
            let _ = store.collect_generations();
            Ok(())
        })();
        if rollback.is_ok() {
            reporter.log("rollback", "ok", "已恢复切换前的身份。", 1, Some(1));
            return format!("{error} 已恢复切换前的身份。");
        }
    }
    reporter.log(
        "rollback",
        "error",
        "自动恢复未完成，原身份已暂存。",
        0,
        None,
    );
    format!("{error} 原身份已暂存，请使用恢复操作。")
}

impl<'a> SwitchTx<'a, OutgoingArchived> {
    /// Stage 3 -> Stage 4: Clear outgoing workspace, scrub credentials, restore incoming
    /// archive, align/restore proxy env (baseline ALREADY guaranteed persisted by Stage 2),
    /// sanitize cleanroom caches/desktop residue, stamp isolated device ID, and run
    /// pre-commit isolation verification.
    pub(super) fn mutate_workspace(self) -> Result<SwitchTx<'a, WorkspaceMutated>, String> {
        debug_assert!(
            self.state.baseline.preflight.next_proxy_baseline.is_none()
                || self.state.baseline.baseline_written
        );
        let mut proxy_env_mutated = false;
        let result: Result<Option<String>, String> = (|| {
            let preflight = &self.state.baseline.preflight;
            let mut clear_list = self.state.current.clone();
            for item in &self.state.next {
                if item.1.keys.is_empty() && !clear_list.iter().any(|(_, c)| c.path == item.1.path)
                {
                    clear_list.push(item.clone());
                }
            }
            self.store.clear(&clear_list, self.reporter, "clear")?;
            identity::clear_stale_locks(&self.store.home);
            #[cfg(test)]
            if self.store.fail_after_clear {
                return Err("fixture rollback".into());
            }
            if cfg!(target_os = "macos") || !self.state.outgoing_manifest.credentials.is_empty() {
                self.reporter.log(
                    "credentials",
                    "running",
                    "正在清除当前本地登录凭据。",
                    0,
                    None,
                );
                self.store
                    .keys(&self.state.outgoing_manifest.credentials, false, self.policy)?;
                self.reporter
                    .log("credentials", "ok", "当前本地登录凭据已清除。", 1, Some(1));
            } else {
                self.store
                    .keys(&self.state.outgoing_manifest.credentials, false, self.policy)?;
            }
            if let Some(stage) = preflight.incoming.as_ref() {
                self.store.restore(
                    stage,
                    &self.state.next,
                    self.policy,
                    self.reporter,
                    "restore",
                    false,
                )?;
            }
            self.reporter.log(
                "cleanroom",
                "running",
                "正在执行净室隔离与出口对齐。",
                0,
                None,
            );
            let mut cleanroom_warning = false;
            // `proxy_baseline` was already persisted in `SwitchTx<BaselinePersisted>`
            // strictly before any workspace/settings mutation could reach this stage.
            if let Some(ref preserved) = preflight.pre_switch_proxy {
                if self
                    .store
                    .restore_missing_settings_proxy_env(&preflight.settings_path, preserved)
                    .is_err()
                {
                    cleanroom_warning = true;
                }
            }
            if let Some(ref norm_proxy) = preflight.incoming_slot_proxy {
                proxy_env_mutated = true;
                if self
                    .store
                    .align_settings_proxy_env(&preflight.settings_path, norm_proxy)
                    .is_err()
                {
                    cleanroom_warning = true;
                }
                if Store::settings_has_proxy_env_keys(&preflight.settings_local_path)
                    && self
                        .store
                        .align_settings_proxy_env(&preflight.settings_local_path, norm_proxy)
                        .is_err()
                {
                    cleanroom_warning = true;
                }
            } else if let Some(ref prev_base) = preflight.active_proxy_baseline {
                if Store::settings_proxy_aligned(
                    &preflight.settings_local_path,
                    &prev_base.applied_proxy,
                ) {
                    proxy_env_mutated = true;
                    if self
                        .store
                        .restore_settings_proxy_env_baseline(
                            &preflight.settings_local_path,
                            prev_base.settings_local_env.as_ref(),
                        )
                        .is_err()
                    {
                        cleanroom_warning = true;
                    }
                }
                if Store::settings_proxy_aligned(&preflight.settings_path, &prev_base.applied_proxy)
                {
                    proxy_env_mutated = true;
                    if self
                        .store
                        .restore_settings_proxy_env_baseline(
                            &preflight.settings_path,
                            prev_base.settings_env.as_ref(),
                        )
                        .is_err()
                    {
                        cleanroom_warning = true;
                    }
                }
            }
            if identity::maintain_account_caches_report(&self.store.home).is_err() {
                cleanroom_warning = true;
            }
            if identity::sanitize_desktop_residue_for_switch(&self.store.home).is_err() {
                cleanroom_warning = true;
            }
            let pending_empty_device_id = if self.target != "empty" {
                self.store.stamp_isolated_device_identity(self.target)?;
                None
            } else {
                let (next_id, pending_id) = self.store.prospective_empty_device_id()?;
                self.store.stamp_isolated_device_identity(&next_id)?;
                pending_id
            };
            let pre_commit_warning = self.store.verify_switch_isolation(
                self.target,
                self.policy,
                &preflight.settings_path,
                preflight.incoming_slot_proxy.as_deref(),
            )?;
            let strict_isolation = self
                .store
                .vault
                .parent()
                .is_none_or(Store::read_strict_slot_isolation);
            if let Some(err_msg) = pre_commit_warning {
                if strict_isolation {
                    return Err(err_msg.into());
                }
                cleanroom_warning = true;
            }
            if cleanroom_warning {
                self.reporter.log(
                    "cleanroom",
                    "warning",
                    "代理出口对齐未完全成功，请检查设置。",
                    1,
                    Some(1),
                );
            } else {
                self.reporter.log(
                    "cleanroom",
                    "ok",
                    "已完成净室隔离与出口对齐。",
                    1,
                    Some(1),
                );
            }
            Ok(pending_empty_device_id)
        })();

        match result {
            Ok(pending_empty_device_id) => Ok(SwitchTx {
                store: self.store,
                target: self.target,
                name: self.name,
                policy: self.policy,
                reporter: self.reporter,
                scope: self.scope,
                state: WorkspaceMutated {
                    archived: self.state,
                    proxy_env_mutated,
                    pending_empty_device_id,
                },
            }),
            Err(error) => Err(rollback_mutated(
                self.store,
                self.target,
                self.reporter,
                &self.state,
                proxy_env_mutated,
                error,
            )),
        }
    }
}

impl<'a> SwitchTx<'a, WorkspaceMutated> {
    /// Stage 4 -> Stage 5: Commit `complete_with_pending_and_state` in a single
    /// `ImmediateWriteTx`, finalize handoff/usage/summaries, compact DB, reclaim
    /// superseded archives, finish warming promotion, and run post-commit verify.
    pub(super) fn commit(self) -> Result<SwitchTx<'a, Committed>, String> {
        let WorkspaceMutated {
            archived,
            proxy_env_mutated,
            pending_empty_device_id,
        } = self.state;

        let commit_res: Result<Option<(PathBuf, PathBuf)>, String> = (|| {
            self.reporter.log(
                "commit",
                "running",
                "正在提交身份与浏览器选择。",
                0,
                Some(1),
            );
            let next_account = if self.target == "empty" {
                None
            } else {
                self.store.record(self.target)?.account_key
            };
            let baseline_state_val = archived
                .baseline
                .next_proxy_baseline_encoded
                .as_deref()
                .unwrap_or("");
            self.store.db.complete_with_pending_and_state(
                self.target,
                pending_empty_device_id.as_deref(),
                &[(PROXY_BASELINE_STATE_KEY, Some(baseline_state_val))],
            )?;
            let mut committed_handoff = None;
            if let (Some(app_dir), Some(draft)) =
                (self.store.vault.parent(), archived.handoff_draft.as_ref())
            {
                if let Ok(paths) = super::handoff::commit_handoff_draft(app_dir, draft) {
                    committed_handoff = Some(paths);
                }
            }
            if self.target == "empty" {
                super::usage::commit_empty_login_boundary(&self.store.vault, &self.store.home);
            } else {
                super::usage::commit_switch_boundary(
                    &self.store.vault,
                    &self.store.home,
                    next_account.as_deref(),
                );
            }
            let preflight = &archived.baseline.preflight;
            if !archived.record.empty {
                self.store.persist_live_summary(
                    &archived.record.id,
                    preflight.outgoing_summary.clone(),
                    preflight.outgoing_live.proxy.clone(),
                );
            }
            if let Some(stage) = preflight.incoming.as_ref() {
                self.store.persist_stage_summary(
                    self.target,
                    stage,
                    super::profile::read(&self.store.home).proxy,
                );
            }
            self.reporter
                .log("commit", "ok", "身份与浏览器选择已提交。", 1, Some(1));
            Ok(committed_handoff)
        })();

        let committed_handoff = match commit_res {
            Ok(handoff) => handoff,
            Err(error) => {
                return Err(rollback_mutated(
                    self.store,
                    self.target,
                    self.reporter,
                    &archived,
                    proxy_env_mutated,
                    error,
                ));
            }
        };

        self.store.last_handoff = committed_handoff;
        self.store.db.compact()?;
        if let Some(ref prior) = archived.pre_snap.prior_record {
            if prior.archive != archived.record.archive {
                self.store.remove_unreferenced_archive_now(&prior.archive);
            }
        }
        if archived.record.empty {
            self.store
                .remove_unreferenced_archive_now(&archived.record.archive);
        }
        if !archived.record.empty {
            self.store.finish_warming_promotion(&archived.record.id)?;
        }
        // 目录已提交后才回收旧代次；回收失败保留加密文件，不把成功切换报为失败。
        let _ = self.store.collect_generations();
        self.reporter.log(
            "verify",
            "running",
            "正在核验切换后的身份与隔离配置。",
            0,
            None,
        );
        let preflight = &archived.baseline.preflight;
        let verify_warning = self.store.verify_switch_isolation(
            self.target,
            self.policy,
            &preflight.settings_path,
            preflight.incoming_slot_proxy.as_deref(),
        )?;
        if let Some(warn_msg) = verify_warning {
            self.reporter.log("verify", "warning", warn_msg, 1, Some(1));
        } else {
            self.reporter.log(
                "verify",
                "ok",
                "切换后身份、凭据与隔离设备标识核验通过。",
                1,
                Some(1),
            );
        }

        Ok(SwitchTx {
            store: self.store,
            target: self.target,
            name: self.name,
            policy: self.policy,
            reporter: self.reporter,
            scope: self.scope,
            state: Committed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identities::orchestrator::config::{save_config, SmartRelayConfig};
    use std::fs;

    struct TempEnv {
        root: PathBuf,
        app_dir: PathBuf,
        vault: PathBuf,
        home: PathBuf,
    }

    impl TempEnv {
        fn new() -> Self {
            static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let root = std::env::temp_dir().join(format!(
                "claude-local-switch-tx-test-{}-{}-{}",
                std::process::id(),
                ts,
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let app_dir = root.join("app");
            let vault = app_dir.join("identity-vault");
            let home = root.join("home");
            fs::create_dir_all(&vault).unwrap();
            fs::create_dir_all(home.join(".claude")).unwrap();
            Self {
                root,
                app_dir,
                vault,
                home,
            }
        }

        fn write_account(&self, uuid: &str, email: &str, proxy: &str) {
            let claude_json = serde_json::json!({
                "oauthAccount": {
                    "accountUuid": uuid,
                    "emailAddress": email,
                    "organizationUuid": format!("org-{uuid}"),
                }
            });
            fs::write(
                self.home.join(".claude.json"),
                serde_json::to_vec_pretty(&claude_json).unwrap(),
            )
            .unwrap();
            let creds = serde_json::json!({
                "claudeAiOauth": {
                    "accessToken": format!("tok-{uuid}"),
                    "refreshToken": format!("ref-{uuid}"),
                    "expiresAt": 4_102_444_800_000i64
                }
            });
            fs::write(
                self.home.join(".claude/.credentials.json"),
                serde_json::to_vec_pretty(&creds).unwrap(),
            )
            .unwrap();
            let settings = serde_json::json!({
                "env": {
                    "HTTP_PROXY": proxy,
                    "HTTPS_PROXY": proxy
                }
            });
            fs::write(
                self.home.join(".claude/settings.json"),
                serde_json::to_vec_pretty(&settings).unwrap(),
            )
            .unwrap();
        }
    }

    impl Drop for TempEnv {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn typestate_persists_proxy_baseline_before_workspace_mutation_and_restores_on_pre_clear_abort()
    {
        let fx = TempEnv::new();
        let reporter = Reporter::channel(None);
        let policy = Policy::default();

        // Save Account B first (global proxy :7899), then switch live workspace to Account A.
        fx.write_account("acct-b", "b@example.test", "http://127.0.0.1:7899");
        let mut store = Store::open(&fx.vault, &fx.home).unwrap();
        store.save_current("Account B", &policy, &reporter).unwrap();
        let rec_b = store.db.records().unwrap()[0].id.clone();

        // Configure dedicated slot proxy :7901 for Account B.
        let mut relay = SmartRelayConfig::default();
        relay
            .slot_proxies
            .insert(rec_b.clone(), "http://127.0.0.1:7901".into());
        save_config(&fx.app_dir, &relay).unwrap();

        // Load Account A live on global proxy :7899.
        fx.write_account("acct-a", "a@example.test", "http://127.0.0.1:7899");

        // 1. Pre-clear abort: Stage 2 persists baseline, Stage 3 aborts before clear ->
        //    proxy_baseline MUST roll back cleanly to None/empty and settings.json stays :7899.
        store.fail_before_clear = true;
        let preflight = match SwitchTx::preflight(
            &mut store,
            &rec_b,
            "Account A",
            &policy,
            &reporter,
            Default::default(),
        )
        .unwrap()
        {
            PreflightOutcome::Proceed(tx) => tx,
            PreflightOutcome::AlreadyActive => panic!("expected full switch"),
        };
        let baseline_tx = preflight.persist_baseline().unwrap();
        // Prove Stage 2 persisted proxy_baseline BEFORE Stage 3/4 even execute!
        let persisted_mid_flight = baseline_tx
            .store
            .read_proxy_baseline()
            .expect("Stage 2 must persist proxy_baseline before Stage 3/4");
        assert_eq!(persisted_mid_flight.applied_proxy, "http://127.0.0.1:7901");
        assert_eq!(
            persisted_mid_flight.effective_global_http_proxy().as_deref(),
            Some("http://127.0.0.1:7899")
        );
        // Live settings.json has NOT been touched yet.
        assert_eq!(
            crate::identities::orchestrator::config::read_claude_dir_http_proxy(
                &fx.home.join(".claude")
            )
            .as_deref(),
            Some("http://127.0.0.1:7899")
        );
        assert!(baseline_tx.archive_outgoing().is_err());
        assert!(
            store.read_proxy_baseline().is_none(),
            "pre-clear abort must restore prior proxy_baseline"
        );
        assert!(store.db.get("recovery").unwrap().is_none());

        // 2. Full 5-stage happy path -> settings aligned to :7901 while baseline preserves :7899.
        store.fail_before_clear = false;
        SwitchTx::execute(
            &mut store,
            &rec_b,
            "Account A",
            &policy,
            &reporter,
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            crate::identities::orchestrator::config::read_claude_dir_http_proxy(
                &fx.home.join(".claude")
            )
            .as_deref(),
            Some("http://127.0.0.1:7901")
        );
        assert_eq!(
            store
                .read_proxy_baseline()
                .and_then(|b| b.effective_global_http_proxy())
                .as_deref(),
            Some("http://127.0.0.1:7899")
        );
    }
}
