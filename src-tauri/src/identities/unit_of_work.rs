// [INPUT]: SQLite 身份目录、app_data_dir 与 identity-vault 下全部侧车文件（smart_relay_v1.json / banned_identities.json / manual_subscriptions.json / wakeup_scheduler_v1.json / cli-slots/<id>）。
// [OUTPUT]: `VaultUnitOfWork` 第一期跨文件级联工作单元，统一收拢 `cascade_delete_record`（SQLite `ImmediateWriteTx` + 5 处侧车与孤儿 `by_identity` 零残留清理）与 `cascade_set_banned`（`banned_identities.json` + `smart_relay_v1.json` 失败回滚 + `wakeup_scheduler_v1.json` 同步）。
// [POS]: 身份保险库与侧车文件的单一跨文件写协调层，消除 `store.rs` / `identities/mod.rs` / `banned.rs` 的分散清理与脑裂孤儿。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::database::Database;
use std::{collections::BTreeSet, fs, path::Path};

pub(crate) struct DeleteCascadeOutcome {
    pub(crate) was_active_card: bool,
    pub(crate) orphaned_quota_identity: Option<String>,
}

/// Phase-1 cross-file unit of work coordinating `identities.sqlite` and all vault/app
/// sidecars (`smart_relay_v1.json`, `banned_identities.json`, `manual_subscriptions.json`,
/// `wakeup_scheduler_v1.json`, `cli-slots/<id>`).
///
/// Callers must already hold `CleanerWrite` and `.orchestrate.lock` (`L0 -> L1O`) in
/// production commands; SQLite mutations execute through `Database::write_tx()` (`L2O`).
pub(crate) struct VaultUnitOfWork<'a> {
    app_data_dir: Option<&'a Path>,
    vault: &'a Path,
}

impl<'a> VaultUnitOfWork<'a> {
    pub(crate) fn new(app_data_dir: Option<&'a Path>, vault: &'a Path) -> Self {
        Self {
            app_data_dir,
            vault,
        }
    }

    /// Atomically forgets `record_id` from `identities.sqlite` (`identities`,
    /// `identity_summaries`, `browser_bindings`, `state.active`) and cascades cleanup across:
    /// 1. `cli-slots/<record_id>` idle directory
    /// 2. `smart_relay_v1.json` (`slot_proxies`, `excluded_account_ids`, `cooldown_until_sec`, etc.)
    /// 3. `banned_identities.json` (`by_id[record_id]`)
    /// 4. `manual_subscriptions.json` (`*_by_record[record_id]` and orphaned `*_by_identity[qi]`
    ///    whenever no remaining saved record still references `qi`)
    /// 5. `wakeup_scheduler_v1.json` (`targets` entry for orphaned `qi`)
    pub(crate) fn cascade_delete_record(
        &self,
        db: &mut Database,
        record_id: &str,
    ) -> Result<DeleteCascadeOutcome, String> {
        // Snapshot active flag and quota_identity ownership BEFORE `db.forget` removes summary rows.
        let was_active_card = db.get("active")?.as_deref() == Some(record_id);
        let summaries = db.summaries().unwrap_or_default();
        let target_qi = summaries
            .get(record_id)
            .and_then(|s| s.quota_identity.clone())
            .filter(|qi| super::valid_fingerprint(qi));
        let qi_still_referenced = target_qi.as_deref().is_some_and(|qi| {
            summaries.iter().any(|(other_id, summary)| {
                other_id != record_id && summary.quota_identity.as_deref() == Some(qi)
            })
        });
        let orphaned_quota_identity = if qi_still_referenced { None } else { target_qi };

        // Authoritative SQLite commit first (via `ImmediateWriteTx`). On failure, zero sidecars
        // were touched so the caller can cleanly restore `.trash-<id>`.
        db.forget(record_id)?;

        // Cascade sidecar cleanup across all 5 stores.
        if let Some(app_dir) = self.app_data_dir {
            let slot_dir = app_dir.join("cli-slots").join(record_id);
            let _ = super::orchestrator::remove_idle_slot_dir(&slot_dir);
            super::orchestrator::config::remove_account_entries(app_dir, record_id);
        }
        super::banned::remove_record_entry(self.vault, record_id);
        super::subscription::remove_record_and_orphan_identity_entry(
            self.vault,
            record_id,
            orphaned_quota_identity.as_deref(),
        );
        if let (Some(app_dir), Some(qi)) = (self.app_data_dir, orphaned_quota_identity.as_deref()) {
            super::wakeup::remove_banned_target_on_disk(app_dir, Some(qi));
        }

        Ok(DeleteCascadeOutcome {
            was_active_card,
            orphaned_quota_identity,
        })
    }

    /// Atomically updates `banned_identities.json`, synchronizes `smart_relay_v1.json`
    /// (rolling back `banned_identities.json` if `smart_relay_v1.json` fails to persist),
    /// and prunes `wakeup_scheduler_v1.json` on disk when banning.
    ///
    /// Returns the target record's `quota_identity` (if known) so Tauri callers can also
    /// notify the live in-memory `WakeupOwner` after releasing `.orchestrate.lock`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cascade_set_banned(
        &self,
        home: Option<&Path>,
        id: &str,
        banned: bool,
        reason: Option<&str>,
        note: Option<&str>,
        now_sec: u64,
    ) -> Result<Option<String>, String> {
        let app_data_dir = self
            .app_data_dir
            .ok_or_else(|| "身份保险库无法定位。".to_string())?;
        if !super::valid_id(id) {
            return Err("身份编号无效。".into());
        }
        let db = Database::open(self.vault)?;
        if db.get("recovery")?.is_some() {
            return Err("请先恢复未完成的身份切换。".into());
        }
        let records: Vec<_> = db.records()?.into_iter().filter(|r| !r.empty).collect();
        if !records.iter().any(|r| r.id == id) {
            return Err("身份不存在。".into());
        }
        let valid_record_ids: BTreeSet<&str> = records.iter().map(|r| r.id.as_str()).collect();
        let summaries = db.summaries().unwrap_or_default();
        let mut quota_identity = summaries
            .get(id)
            .and_then(|s| s.quota_identity.clone())
            .filter(|qi| super::valid_fingerprint(qi));
        if quota_identity.is_none() {
            if let Some(root) = home {
                if super::catalog::current_id(self.vault, root, &db)
                    .ok()
                    .flatten()
                    .as_deref()
                    == Some(id)
                {
                    quota_identity = super::profile::read(root)
                        .quota_identity
                        .filter(|qi| super::valid_fingerprint(qi));
                }
            }
        }

        let banned_path = self.vault.join(super::banned::FILE_NAME);
        let existed_before = banned_path.exists();
        let prior_store = super::banned::read_store_checked(self.vault)?;
        let mut next_store = prior_store.clone();
        next_store
            .by_id
            .retain(|k, _| valid_record_ids.contains(k.as_str()));
        super::banned::apply_set_banned(&mut next_store, id, banned, reason, note, now_sec);
        super::banned::write_store(self.vault, &next_store)?;

        if let Err(err) = super::banned::sync_smart_relay_for_ban(app_data_dir, id, banned) {
            // Roll back `banned_identities.json` so it never diverges from `smart_relay_v1.json`.
            if existed_before {
                let _ = super::banned::write_store(self.vault, &prior_store);
            } else {
                let _ = fs::remove_file(&banned_path);
            }
            return Err(err);
        }

        if banned {
            super::wakeup::remove_banned_target_on_disk(app_data_dir, quota_identity.as_deref());
        }

        Ok(quota_identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identities::{
        banned,
        database::Record,
        orchestrator::config::{load_config, save_config, SmartRelayConfig},
        profile::Summary,
        subscription::{
            read_store as read_sub_store, write_store as write_sub_store, ManualPlanEntry,
            ManualResetCardsEntry, ManualSubscriptionEntry, ManualSubscriptionsFile,
        },
        Policy,
    };
    use std::path::PathBuf;

    struct TempApp {
        app_dir: PathBuf,
        vault: PathBuf,
    }

    impl TempApp {
        fn new() -> Self {
            static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let app_dir = std::env::temp_dir().join(format!(
                "claude-local-uow-test-{}-{}-{}",
                std::process::id(),
                ts,
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let vault = app_dir.join("identity-vault");
            super::super::private::directory(&app_dir).unwrap();
            super::super::private::directory(&vault).unwrap();
            Self { app_dir, vault }
        }
    }

    impl Drop for TempApp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.app_dir);
        }
    }

    fn make_record(id: &str) -> Record {
        Record {
            id: id.to_string(),
            name: format!("acct-{}", &id[..6]),
            archive: format!("{id}.baga"),
            saved_at: 1_700_000_000,
            bytes: 128,
            policy: Policy::default(),
            empty: false,
            account_key: Some(format!("acct-key-{id}")),
        }
    }

    #[test]
    fn cascade_delete_record_leaves_zero_sidecar_orphans() {
        let fx = TempApp::new();
        let id = "1".repeat(32);
        let qi = "a".repeat(64);
        let other_id = "2".repeat(32);
        let other_qi = "b".repeat(64);

        let mut db = Database::open(&fx.vault).unwrap();
        db.remember(&make_record(&id)).unwrap();
        db.remember(&make_record(&other_id)).unwrap();
        db.complete(&id).unwrap();
        db.set_summary(
            &id,
            &Summary {
                quota_identity: Some(qi.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        db.set_summary(
            &other_id,
            &Summary {
                quota_identity: Some(other_qi.clone()),
                ..Default::default()
            },
        )
        .unwrap();

        // 1. Seed idle cli-slots/<id>
        let slot_dir = fx.app_dir.join("cli-slots").join(&id);
        super::super::private::directory(&slot_dir).unwrap();
        fs::write(slot_dir.join(".claude.json"), b"{}").unwrap();

        // 2. Seed smart_relay_v1.json with target & sibling entries
        let mut relay = SmartRelayConfig {
            preferred_account_id: Some(id.clone()),
            ..Default::default()
        };
        relay.excluded_account_ids.push(id.clone());
        relay.slot_proxies.insert(id.clone(), "http://127.0.0.1:7901".into());
        relay.slot_proxies.insert(other_id.clone(), "http://127.0.0.1:7902".into());
        relay.cooldown_until_sec.insert(id.clone(), 9_999_999_999);
        save_config(&fx.app_dir, &relay).unwrap();

        // 3. Seed banned_identities.json
        let mut ban_store = banned::BannedIdentitiesFile {
            version: 1,
            ..Default::default()
        };
        banned::apply_set_banned(&mut ban_store, &id, true, Some("test"), None, 1_700_000_010);
        banned::apply_set_banned(&mut ban_store, &other_id, true, Some("keep"), None, 1_700_000_010);
        banned::write_store(&fx.vault, &ban_store).unwrap();

        // 4. Seed manual_subscriptions.json (both *_by_record AND *_by_identity)
        let mut subs = ManualSubscriptionsFile {
            version: 1,
            ..Default::default()
        };
        let sub_entry = ManualSubscriptionEntry {
            expiry_ymd: "2026-12-01".into(),
            recharge_ymd: None,
            expiry_epoch_sec: 1_796_126_400,
            updated_at_ms: 1_700_000_000_000,
        };
        let plan_entry = ManualPlanEntry {
            manual_plan: "Max".into(),
            updated_at_ms: 1_700_000_000_000,
        };
        let reset_entry = ManualResetCardsEntry {
            remaining: 3,
            expiry_ymd: None,
            expiry_epoch_sec: None,
            updated_at_ms: 1_700_000_000_000,
        };
        subs.by_record.insert(id.clone(), sub_entry.clone());
        subs.by_identity.insert(qi.clone(), sub_entry.clone());
        subs.plan_by_record.insert(id.clone(), plan_entry.clone());
        subs.plan_by_identity.insert(qi.clone(), plan_entry.clone());
        subs.resets_by_record.insert(id.clone(), reset_entry.clone());
        subs.resets_by_identity.insert(qi.clone(), reset_entry.clone());
        subs.by_identity.insert(other_qi.clone(), sub_entry);
        write_sub_store(&fx.vault, &subs).unwrap();

        // 5. Seed valid wakeup_scheduler_v1.json (real `wakeup::Snapshot` schema)
        let wakeup_path = fx.app_dir.join("wakeup_scheduler_v1.json");
        let wakeup_snap = crate::identities::wakeup::Snapshot {
            targets: vec![qi.clone(), other_qi.clone()],
            ..Default::default()
        };
        super::super::private::write(
            &wakeup_path,
            &serde_json::to_vec(&wakeup_snap).unwrap(),
        )
        .unwrap();

        // Execute unified cascade delete
        let uow = VaultUnitOfWork::new(Some(&fx.app_dir), &fx.vault);
        let outcome = uow.cascade_delete_record(&mut db, &id).unwrap();
        assert!(outcome.was_active_card);
        assert_eq!(outcome.orphaned_quota_identity.as_deref(), Some(qi.as_str()));

        // Verify zero orphans across SQLite + all 5 sidecars, while sibling stays intact
        assert!(!db.records().unwrap().iter().any(|r| r.id == id));
        assert!(!db.summaries().unwrap().contains_key(&id));
        assert!(db.browser_for(&id).unwrap().is_none());
        assert_eq!(db.get("active").unwrap().as_deref(), Some("current"));
        assert!(!slot_dir.exists(), "cli-slots/<id> must be removed");

        let relay_after = load_config(&fx.app_dir);
        assert_ne!(relay_after.preferred_account_id.as_deref(), Some(id.as_str()));
        assert!(!relay_after.excluded_account_ids.contains(&id));
        assert!(!relay_after.slot_proxies.contains_key(&id));
        assert!(!relay_after.cooldown_until_sec.contains_key(&id));
        assert_eq!(
            relay_after.slot_proxies.get(&other_id).map(String::as_str),
            Some("http://127.0.0.1:7902")
        );

        let ban_after = banned::load_map(&fx.vault);
        assert!(!ban_after.contains_key(&id));
        assert!(ban_after.contains_key(&other_id));

        let subs_after = read_sub_store(&fx.vault);
        assert!(!subs_after.by_record.contains_key(&id));
        assert!(!subs_after.by_identity.contains_key(&qi));
        assert!(!subs_after.plan_by_record.contains_key(&id));
        assert!(!subs_after.plan_by_identity.contains_key(&qi));
        assert!(!subs_after.resets_by_record.contains_key(&id));
        assert!(!subs_after.resets_by_identity.contains_key(&qi));
        assert!(subs_after.by_identity.contains_key(&other_qi));

        let wakeup_after: serde_json::Value =
            serde_json::from_slice(&fs::read(&wakeup_path).unwrap()).unwrap();
        let targets = wakeup_after["targets"].as_array().unwrap();
        assert_eq!(targets, &vec![serde_json::Value::String(other_qi)]);
    }

    #[test]
    fn cascade_delete_preserves_shared_quota_identity_sidecars_when_sibling_exists() {
        let fx = TempApp::new();
        let id1 = "3".repeat(32);
        let id2 = "4".repeat(32);
        let shared_qi = "c".repeat(64);

        let mut db = Database::open(&fx.vault).unwrap();
        db.remember(&make_record(&id1)).unwrap();
        db.remember(&make_record(&id2)).unwrap();
        for rid in [&id1, &id2] {
            db.set_summary(
                rid,
                &Summary {
                    quota_identity: Some(shared_qi.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
        }

        let mut subs = ManualSubscriptionsFile {
            version: 1,
            ..Default::default()
        };
        let sub_entry = ManualSubscriptionEntry {
            expiry_ymd: "2026-12-01".into(),
            recharge_ymd: None,
            expiry_epoch_sec: 1_796_126_400,
            updated_at_ms: 1_700_000_000_000,
        };
        subs.by_record.insert(id1.clone(), sub_entry.clone());
        subs.by_identity.insert(shared_qi.clone(), sub_entry);
        write_sub_store(&fx.vault, &subs).unwrap();

        let wakeup_path = fx.app_dir.join("wakeup_scheduler_v1.json");
        let wakeup_snap = crate::identities::wakeup::Snapshot {
            targets: vec![shared_qi.clone()],
            ..Default::default()
        };
        super::super::private::write(
            &wakeup_path,
            &serde_json::to_vec(&wakeup_snap).unwrap(),
        )
        .unwrap();

        let uow = VaultUnitOfWork::new(Some(&fx.app_dir), &fx.vault);
        let outcome = uow.cascade_delete_record(&mut db, &id1).unwrap();
        assert_eq!(outcome.orphaned_quota_identity, None);

        let subs_after = read_sub_store(&fx.vault);
        assert!(!subs_after.by_record.contains_key(&id1));
        assert!(
            subs_after.by_identity.contains_key(&shared_qi),
            "shared quota_identity entry must survive while sibling record still references it"
        );
        let wakeup_after: serde_json::Value =
            serde_json::from_slice(&fs::read(&wakeup_path).unwrap()).unwrap();
        assert_eq!(
            wakeup_after["targets"].as_array().unwrap(),
            &vec![serde_json::Value::String(shared_qi)]
        );
    }

    #[test]
    fn cascade_set_banned_syncs_all_sidecars_and_rolls_back_on_relay_failure() {
        let fx = TempApp::new();
        let id = "5".repeat(32);
        let qi = "d".repeat(64);

        let db = Database::open(&fx.vault).unwrap();
        db.remember(&make_record(&id)).unwrap();
        db.set_summary(
            &id,
            &Summary {
                quota_identity: Some(qi.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        drop(db);

        let wakeup_path = fx.app_dir.join("wakeup_scheduler_v1.json");
        let wakeup_snap = crate::identities::wakeup::Snapshot {
            targets: vec![qi.clone()],
            ..Default::default()
        };
        super::super::private::write(
            &wakeup_path,
            &serde_json::to_vec(&wakeup_snap).unwrap(),
        )
        .unwrap();

        // Happy path: ban updates banned_identities.json, smart_relay_v1.json, and wakeup_scheduler_v1.json.
        let uow = VaultUnitOfWork::new(Some(&fx.app_dir), &fx.vault);
        let returned_qi = uow
            .cascade_set_banned(None, &id, true, Some("tos"), Some("appealing"), 1_700_000_500)
            .unwrap();
        assert_eq!(returned_qi.as_deref(), Some(qi.as_str()));
        assert!(banned::load_ids(&fx.vault).contains(&id));
        assert!(load_config(&fx.app_dir).excluded_account_ids.contains(&id));
        let wakeup_after: serde_json::Value =
            serde_json::from_slice(&fs::read(&wakeup_path).unwrap()).unwrap();
        assert!(wakeup_after["targets"].as_array().unwrap().is_empty());

        // Failure path: obstruct `smart_relay_v1.json` with a directory so save_config fails,
        // then attempt to unban -> `banned_identities.json` MUST roll back to still banned!
        let relay_path = fx.app_dir.join(super::super::orchestrator::config::SMART_RELAY_FILE);
        fs::remove_file(&relay_path).unwrap();
        fs::create_dir(&relay_path).unwrap();
        let err = uow.cascade_set_banned(None, &id, false, None, None, 1_700_000_600);
        assert!(err.is_err(), "unban must fail when smart_relay_v1.json cannot be persisted");
        assert!(
            banned::load_ids(&fx.vault).contains(&id),
            "banned_identities.json must roll back when smart_relay sync fails"
        );
    }
}
