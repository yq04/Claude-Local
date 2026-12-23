// [INPUT]: 虚构 UUID/组织/凭据、隔离文件系统和归档格式。
// [OUTPUT]: A/B 往返去重、原始会话保留、窄缓存维护、旧68键归档只读兼容与设备/客户端写回保护、显式MCP/项目映射策略、刷新凭据覆盖、Windows 共享锁退避/句柄释放等待及瞬态锁文件跳过回归。
// [POS]: 账号匹配、读/保存工作区无副作用与不可变归档代次的离线证明，不读取真实用户数据。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::*;
#[cfg(windows)]
use dunce::canonicalize;
#[cfg(not(windows))]
use std::fs::canonicalize;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    time::Instant,
};
struct Fixture {
    root: PathBuf,
    home: PathBuf,
    vault: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("baga-opt-{}", new_id().unwrap()));
        let home = root.join("home");
        private::directory(&home.join(".claude")).unwrap();
        Self {
            vault: root.join("vault"),
            root,
            home,
        }
    }
    fn write(&self, path: &str, text: &[u8]) {
        let path = self.home.join(path);
        private::directory(path.parent().unwrap()).unwrap();
        private::write(&path, text).unwrap();
    }
    fn login(&self, id: &str, org: &str, token: &str) {
        self.write(".claude.json", serde_json::to_string(&serde_json::json!({"oauthAccount":{"accountUuid":id,"organizationUuid":org,"emailAddress":format!("{id}@example.invalid"),"displayName":id}})).unwrap().as_bytes());
        self.write(
            ".claude/.credentials.json",
            serde_json::to_string(&serde_json::json!({"claudeAiOauth":{"accessToken":token}}))
                .unwrap()
                .as_bytes(),
        );
    }
    fn token(&self) -> String {
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(self.home.join(".claude/.credentials.json")).unwrap())
                .unwrap();
        value["claudeAiOauth"]["accessToken"]
            .as_str()
            .unwrap()
            .into()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
#[test]
fn s13_legacy_68_key_archive_reads_without_restoring_device_or_ui_state() {
    let legacy_keys = "userID machineID anonymousId oauthAccount primaryApiKey additionalModelCostsCache additionalModelOptionsAnsweredAt additionalModelOptionsCache agentLastUsed announcementImpressions autoCompactWindowsCache cachedArtifactRoster cachedChromeExtensionInstalled cachedDynamicConfigs cachedExperimentData cachedExperimentFeatures cachedExtraUsageDisabledReason cachedGrowthBookFeatures cachedGrowthBookFeaturesAt cachedStatsigGates cachedUsageUtilization changelogLastFetched claudeAiMcpEverConnected claudeCodeFirstTokenDate clientDataCache clientDataCacheSlots closedIssuesLastChecked customApiKeyResponses feedbackSurveyState firstStartTime firstStartVersion githubWebConnectionStatusCache groveConfigCache hasAvailableSubscription hasCompletedOnboarding hasOpenedAgentsView hasResetAutoModeOptInForDefaultOffer hasSeenAutoDefaultNotice hasSeenAutoModeOutsideReadPrompt lastClawdEntranceVersion lastOnboardingVersion lastPlanModeUse lastReleaseNotesSeen metricsStatusCache metricsStatusCacheByPrincipal migrationVersion modelAccessCache numStartups officialMarketplaceAutoInstallAttempted officialMarketplaceAutoInstalled opusProMigrationComplete orgModelDefaultCache passesEligibilityCache pluginUsage pluginUsageLspGraceAppliedIds promptQueueUseCount remoteControlMachineId remoteControlUpsellSeenCount s1mAccessCache seenNotifications skillUsage sonnet1m45MigrationComplete subscriptionNoticeCount summonSidKey tipLifetimeShownCounts tipsHistory tipsHistoryByCommand transcriptShareDismissed";
    let keys: Vec<String> = legacy_keys.split_whitespace().map(str::to_string).collect();
    assert_eq!(keys.len(), 68);
    for keep_settings in [true, false] {
        let f = Fixture::new();
        let r = Reporter::channel(None);
        let p = Policy {
            settings: keep_settings,
            ..Policy::default()
        };
        let mut s = store::Store::open(&f.vault, &f.home).unwrap();
        f.login("A", "org-a", "fictional-a-login");
        let (mut record, mut stage) = s.save_checkpoint("legacy-a", &p, &r).unwrap();
        let slot = stage
            .manifest
            .sources
            .iter()
            .position(|source| source.path == f.home.join(".claude.json"))
            .unwrap();
        stage.manifest.sources[slot].keys = keys.clone();
        let mut old = serde_json::Map::new();
        for key in &keys {
            old.insert(key.clone(), serde_json::json!("old-device-or-client-state"));
        }
        old.insert("oauthAccount".into(), serde_json::json!({"accountUuid":"A", "organizationUuid":"org-a", "emailAddress":"A@example.invalid"}));
        fs::write(
            stage.path.join(format!("data/{slot}")),
            serde_json::to_vec(&old).unwrap(),
        )
        .unwrap();
        let device_slot = stage.manifest.sources.len();
        stage
            .manifest
            .sources
            .push(crate::cleaner::identity::Source {
                path: f.home.join(".claude/.machine-id"),
                category: "account".into(),
                keys: Vec::new(),
            });
        stage.manifest.fingerprints.push(Vec::new());
        fs::write(
            stage.path.join(format!("data/{device_slot}")),
            b"old-device-file",
        )
        .unwrap();
        record.archive = format!("{}.baga", new_id().unwrap());
        let seal = codec::Seal::new(
            private::create(&f.vault.join(&record.archive)).unwrap(),
            &s.key,
        )
        .unwrap();
        let mut tar = tar::Builder::new(compression::encode(seal).unwrap());
        let bytes = serde_json::to_vec(&stage.manifest).unwrap();
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        tar.append_data(&mut header, "manifest.json", &bytes[..])
            .unwrap();
        for item in fs::read_dir(stage.path.join("data")).unwrap() {
            let item = item.unwrap();
            let name = std::path::Path::new("data").join(item.file_name());
            if item.path().is_dir() {
                tar.append_dir_all(name, item.path()).unwrap();
            } else {
                tar.append_path_with_name(item.path(), name).unwrap();
            }
        }
        tar.into_inner()
            .unwrap()
            .finish()
            .unwrap()
            .finish()
            .unwrap()
            .sync_all()
            .unwrap();
        s.db.remember(&record).unwrap();
        drop(stage);
        let verified = s
            .load(&record)
            .expect("legacy 68-key manifest must remain readable");
        assert_eq!(verified.manifest.sources[slot].keys.len(), 68);
        drop(verified);
        f.login("B", "org-b", "fictional-b-login");
        let stable = serde_json::json!({"userID":"current-user", "machineID":"current-machine", "anonymousId":"current-anonymous", "remoteControlMachineId":"current-remote", "tipsHistory":{"current":1}, "cachedExperimentData":{"current":true}, "numStartups":72});
        let mut current: serde_json::Value =
            serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
        current
            .as_object_mut()
            .unwrap()
            .extend(stable.as_object().unwrap().clone());
        f.write(".claude.json", &serde_json::to_vec(&current).unwrap());
        f.write(".claude/.machine-id", b"current-device-file");
        s.switch(&record.id, "B", &p, &r).unwrap();
        let restored: serde_json::Value =
            serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
        for key in [
            "remoteControlMachineId",
            "tipsHistory",
            "cachedExperimentData",
            "numStartups",
        ] {
            assert_eq!(
                restored.get(key),
                stable.get(key),
                "preserve {key}, settings={keep_settings}"
            );
        }
        assert_eq!(
            restored["userID"].as_str(),
            Some(orchestrator::derive_slot_user_id(&s.key, &record.id).as_str())
        );
        assert_eq!(
            restored["machineID"].as_str(),
            Some(orchestrator::derive_slot_machine_id(&s.key, &record.id).as_str())
        );
        assert_eq!(
            restored["anonymousId"].as_str(),
            Some(orchestrator::derive_slot_anonymous_id(&s.key, &record.id).as_str())
        );
        assert_eq!(restored["oauthAccount"]["accountUuid"], "A");
        assert_eq!(f.token(), "fictional-a-login");
        assert_eq!(
            fs::read(f.home.join(".claude/.machine-id")).unwrap(),
            b"current-device-file"
        );
    }
}

#[test]
fn s13_device_projection_preserves_explicit_mcp_and_project_mapping_policy() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy {
        settings: false,
        mcp: false,
        projects: false,
        ..Policy::default()
    };
    let s = store::Store::open(&f.vault, &f.home).unwrap();
    f.login("A", "org-a", "fictional-login");
    let mut config: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    config["userID"] = "keep-device".into();
    config["tipsHistory"] = serde_json::json!({"keep":1});
    config["mcpServers"] = serde_json::json!({"move":{}});
    config["projects"] = serde_json::json!({"move":{}});
    config["githubRepoPaths"] = serde_json::json!({"move":["repo"]});
    f.write(".claude.json", &serde_json::to_vec(&config).unwrap());
    f.write(
        ".claude/settings.json",
        br#"{"model":"move-with-settings"}"#,
    );
    let (_, stage) = s.save_checkpoint("A", &p, &r).unwrap();
    let selected = store::Store::selected(&stage, &p);
    let source = selected
        .iter()
        .find(|(_, source)| source.path == f.home.join(".claude.json"))
        .unwrap();
    for key in ["oauthAccount", "mcpServers", "projects", "githubRepoPaths"] {
        assert!(source.1.keys.iter().any(|k| k == key));
    }
    for key in ["userID", "tipsHistory"] {
        assert!(!source.1.keys.iter().any(|k| k == key));
    }
    assert!(selected.iter().any(
        |(_, source)| source.path == f.home.join(".claude/settings.json") && source.keys.is_empty()
    ));
}

#[test]
fn repeated_accounts_update_one_slot_and_keep_latest_tokens_and_history() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    s.db.configure_browser(true, false, None).unwrap();
    let initial_browser = s.db.browser_slot().unwrap();
    f.login("A", "one", "a-first");
    f.write(".claude/history.jsonl", b"a-history");
    s.switch("empty", "A custom", &p, &r).unwrap();
    let a = s.records()[0].id.clone();
    assert_eq!(a, initial_browser);
    assert_eq!(
        s.db.browser_for(&a).unwrap().as_deref(),
        Some(initial_browser.as_str())
    );
    let browser_b = s.db.browser_slot().unwrap();
    assert_ne!(browser_b, initial_browser);
    f.login("B", "one", "b-first");
    f.write(".claude/history.jsonl", b"b-history");
    s.switch(&a, "B custom", &p, &r).unwrap();
    let b = s.records().into_iter().find(|row| row.id != a).unwrap().id;
    assert_eq!(f.token(), "a-first");
    for n in 0..4 {
        f.login("A", "one", &format!("a-refresh-{n}"));
        f.write(".claude/history.jsonl", format!("a-new-{n}").as_bytes());
        assert_eq!(
            catalog::current_id(&f.vault, &f.home, &s.db)
                .unwrap()
                .as_deref(),
            Some(a.as_str())
        );
        s.switch(&b, "name changed", &p, &r).unwrap();
        assert_eq!(
            f.token(),
            if n == 0 {
                "b-first".into()
            } else {
                format!("b-refresh-{}", n - 1)
            }
        );
        f.login("B", "one", &format!("b-refresh-{n}"));
        s.switch(&a, "another name", &p, &r).unwrap();
        assert_eq!(f.token(), format!("a-refresh-{n}"));
        assert_eq!(
            fs::read(f.home.join(".claude/history.jsonl")).unwrap(),
            format!("a-new-{n}").as_bytes()
        );
        assert_eq!(s.records().len(), 2);
        assert_eq!(s.db.browser_slot().unwrap(), initial_browser);
        assert_eq!(
            s.db.browser_for(&b).unwrap().as_deref(),
            Some(browser_b.as_str())
        );
    }
    assert_eq!(
        s.records().iter().find(|row| row.id == a).unwrap().name,
        "A custom"
    );
    // 已经是 A 时不允许用旧 A 快照覆盖当前新令牌。
    f.login("A", "one", "a-live");
    s.switch(&a, "same", &p, &r).unwrap();
    assert_eq!(f.token(), "a-live");
    s.fail_after_clear = true;
    assert!(s.switch(&b, "failure", &p, &r).is_err());
    assert_eq!(f.token(), "a-live");
    assert_eq!(s.records().len(), 2);
    assert!(s.db.get("recovery").unwrap().is_none());
    drop(s);
    let s = store::Store::open(&f.vault, &f.home).unwrap();
    let generations = fs::read_dir(&f.vault)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|e| e == "baga"))
        .count();
    assert_eq!(generations, s.records().len());
}
#[test]
fn matching_is_private_stable_and_never_collapses_unknown_or_other_organizations() {
    let key = [8; 32];
    let a = serde_json::json!({"oauthAccount":{"accountUuid":"A","organizationUuid":"one","emailAddress":"old@example.invalid"}});
    let renamed = serde_json::json!({"oauthAccount":{"accountUuid":"A","organizationUuid":"one","emailAddress":"new@example.invalid","displayName":"changed"}});
    assert_eq!(
        catalog::account_key(&a, &key),
        catalog::account_key(&renamed, &key)
    );
    let mut other = a.clone();
    other["oauthAccount"]["organizationUuid"] = "two".into();
    assert_ne!(
        catalog::account_key(&a, &key),
        catalog::account_key(&other, &key)
    );
    assert_ne!(
        catalog::account_key(&a, &key),
        catalog::account_key(&a, &[9; 32])
    );
    assert!(catalog::account_key(
        &serde_json::json!({"oauthAccount":{"displayName":"unknown"}}),
        &key
    )
    .is_none());
    let f = Fixture::new();
    f.login("A", "one", "token");
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    s.switch("empty", "one", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let a = s.records()[0].id.clone();
    f.login("B", "one", "manual-login");
    assert!(catalog::current_id(&f.vault, &f.home, &s.db)
        .unwrap()
        .is_none());
    f.login("A", "two", "different-org");
    s.switch(&a, "two", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    assert_eq!(s.records().len(), 2);
    assert!(!serde_json::to_string(&s.records())
        .unwrap()
        .contains("account_key"));
}
#[test]
fn gzip_compatibility_and_zstd_authentication_are_preserved() {
    let data = vec![55; 2 * 1024 * 1024];
    let key = [7; 32];
    for legacy in [true, false] {
        let seal = codec::Seal::new(Vec::new(), &key).unwrap();
        let encrypted = if legacy {
            let mut gzip = flate2::write::GzEncoder::new(seal, flate2::Compression::default());
            gzip.write_all(&data).unwrap();
            gzip.finish().unwrap().finish().unwrap()
        } else {
            let mut encoder = compression::encode(seal).unwrap();
            encoder.write_all(&data).unwrap();
            encoder.finish().unwrap().finish().unwrap()
        };
        let decode = |bytes: Vec<u8>| {
            let open = codec::Open::new(std::io::Cursor::new(bytes), &key)?;
            let mut decoded = compression::decode(open)?;
            let mut result = Vec::new();
            decoded.read_to_end(&mut result)?;
            Ok::<_, std::io::Error>(result)
        };
        assert_eq!(decode(encrypted.clone()).unwrap(), data);
        for cut in [1, 16, 20] {
            assert!(decode(encrypted[..encrypted.len() - cut].to_vec()).is_err());
        }
        let mut extra = encrypted.clone();
        extra.push(0);
        assert!(decode(extra).is_err());
        let mut damaged = encrypted;
        damaged[80] ^= 1;
        assert!(decode(damaged).is_err());
    }
}
#[test]
fn updating_an_archive_commits_the_new_generation_with_its_recovery_marker() {
    let f = Fixture::new();
    f.login("A", "one", "old");
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    let p = Policy::default();
    let r = Reporter::channel(None);
    s.switch("empty", "A", &p, &r).unwrap();
    let old = s.records()[0].clone();
    s.switch(&old.id, "empty", &p, &r).unwrap();
    f.login("A", "one", "latest");
    let (new, stage) = s.save("update", &p, &r).unwrap();
    assert_eq!(old.id, new.id);
    assert_ne!(old.archive, new.archive);
    assert_eq!(
        s.db.by_account(new.account_key.as_deref().unwrap())
            .unwrap()
            .unwrap()
            .archive,
        old.archive
    );
    s.db.pending(&new, "empty").unwrap();
    s.clear(&store::Store::selected(&stage, &p), &r, "clear")
        .unwrap();
    drop(stage);
    drop(s);
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    assert_eq!(
        s.db.get("recovery").unwrap().as_deref(),
        Some(old.id.as_str())
    );
    s.recover("checkpoint", &r).unwrap();
    assert_eq!(f.token(), "latest");
}
#[test]
#[ignore = "manual synthetic performance measurement"]
fn synthetic_switch_and_compression_benchmark() {
    let f = Fixture::new();
    f.login("A", "one", "fixture");
    // 代表性 JSONL：重复结构、变化文本、500 个会话；仅人工合成数据。
    let mut data = Vec::new();
    for n in 0..150_000u64 {
        writeln!(data,"{{\"role\":\"assistant\",\"id\":{n},\"content\":\"synthetic session tool output {}\"}}", n.wrapping_mul(2654435761u64)).unwrap();
    }
    let start = Instant::now();
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(&data).unwrap();
    let gzip = gzip.finish().unwrap();
    let gz_time = start.elapsed();
    let start = Instant::now();
    let mut zstd = compression::encode(Vec::new()).unwrap();
    zstd.write_all(&data).unwrap();
    let zstd = zstd.finish().unwrap();
    let zs_time = start.elapsed();
    for n in 0..500 {
        f.write(
            &format!(".claude/projects/fixture/{n}.jsonl"),
            &data[n * 100..n * 100 + 256 * 1024],
        );
    }
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    let mut bench_policy = Policy::default();
    bench_policy.history = false;
    let start = Instant::now();
    s.switch("empty", "A", &bench_policy, &Reporter::channel(None))
        .unwrap();
    let stash = start.elapsed();
    let id = s.records().into_iter().find(|r| !r.empty).unwrap().id;
    let start = Instant::now();
    s.switch(&id, "empty", &bench_policy, &Reporter::channel(None))
        .unwrap();
    let restore = start.elapsed();
    eprintln!("synthetic {} bytes: gzip={} bytes {:?}; zstd={} bytes {:?}; 500-file stash {:?}; restore {:?}",data.len(),gzip.len(),gz_time,zstd.len(),zs_time,stash,restore);
    assert!(zstd.len() < data.len());
    assert_eq!(f.token(), "fixture");
}

#[test]
fn rejected_catalog_update_never_replaces_the_committed_archive_or_live_account() {
    let f = Fixture::new();
    let p = Policy::default();
    let r = Reporter::channel(None);
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    f.login("A", "one", "a-old");
    s.switch("empty", "A", &p, &r).unwrap();
    let a = s.records()[0].clone();
    f.login("B", "one", "b-old");
    s.switch(&a.id, "B", &p, &r).unwrap();
    let b = s.records().into_iter().find(|row| row.id != a.id).unwrap();
    let committed = fs::read(f.vault.join(&a.archive)).unwrap();
    f.login("A", "one", "a-live");
    let connection = rusqlite::Connection::open(f.vault.join("identities.sqlite")).unwrap();
    connection.execute_batch("CREATE TRIGGER reject_update BEFORE UPDATE ON identities BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    assert!(s.switch(&b.id, "update", &p, &r).is_err());
    assert_eq!(f.token(), "a-live");
    assert_eq!(fs::read(f.vault.join(&a.archive)).unwrap(), committed);
    assert_eq!(
        s.db.by_account(a.account_key.as_deref().unwrap())
            .unwrap()
            .unwrap()
            .archive,
        a.archive
    );
    assert!(s.db.get("recovery").unwrap().is_none());
}

#[test]
fn version_one_gzip_catalog_migrates_and_old_duplicate_targets_remain_usable() {
    let f = Fixture::new();
    let p = Policy::default();
    let r = Reporter::channel(None);
    let s = store::Store::open(&f.vault, &f.home).unwrap();
    let mut ids = Vec::new();
    for n in 0..2 {
        f.login("A", "one", &format!("legacy-{n}"));
        let (mut record, stage) = s.save_checkpoint("legacy", &p, &r).unwrap();
        let original = record.archive.clone();
        record.archive = format!("{}.baga", record.id);
        record.account_key = None;
        record.saved_at = n + 1;
        let open =
            codec::Open::new(fs::File::open(f.vault.join(&original)).unwrap(), &s.key).unwrap();
        let decoded = compression::decode(open).unwrap();
        let mut old_tar = tar::Archive::new(decoded);
        let seal = codec::Seal::new(
            private::create(&f.vault.join(&record.archive)).unwrap(),
            &s.key,
        )
        .unwrap();
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            seal,
            flate2::Compression::default(),
        ));
        for entry in old_tar.entries().unwrap() {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if path == std::path::Path::new("manifest.json") {
                let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                value.as_object_mut().unwrap().remove("account_key");
                bytes = serde_json::to_vec(&value).unwrap();
            }
            let mut header = entry.header().clone();
            header.set_size(bytes.len() as u64);
            header.set_cksum();
            tar.append_data(&mut header, &path, &bytes[..]).unwrap();
        }
        let file = tar
            .into_inner()
            .unwrap()
            .finish()
            .unwrap()
            .finish()
            .unwrap();
        file.sync_all().unwrap();
        s.db.remember(&record).unwrap();
        ids.push(record.id);
        fs::remove_file(f.vault.join(original)).unwrap();
        drop(stage);
    }
    drop(s);
    let connection = rusqlite::Connection::open(f.vault.join("identities.sqlite")).unwrap();
    connection
        .execute_batch("ALTER TABLE identities DROP COLUMN account_key; PRAGMA user_version=1;")
        .unwrap();
    drop(connection);
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    assert_eq!(s.records().len(), 2);
    assert!(s
        .records()
        .iter()
        .all(|row| row.account_key.as_ref().is_some_and(|key| !key.is_empty())));
    // 旧 UI 仍可传入迁移前的卡片编号；同账号切换不回灌过期凭据。
    s.switch(&ids[0], "current", &p, &r).unwrap();
    assert_eq!(f.token(), "legacy-1");
    assert_eq!(s.records().len(), 1);
    assert_eq!(s.records()[0].id, ids[1]);
}
#[test]
fn switching_from_empty_identity_does_not_leak_empty_sqlite_rows_or_archives() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    f.login("A", "one", "a-token");
    s.switch("empty", "A slot", &p, &r).unwrap();
    let a = s.records()[0].id.clone();
    // 处于空身份时再次切回已暂存身份，不应残留 empty=1 记录或空归档。
    s.switch(&a, "ignored", &p, &r).unwrap();
    s.switch("empty", "A slot", &p, &r).unwrap();
    s.switch(&a, "ignored", &p, &r).unwrap();
    let connection = rusqlite::Connection::open(f.vault.join("identities.sqlite")).unwrap();
    let empty_rows: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM identities WHERE empty != 0",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(empty_rows, 0);
    let bagas = fs::read_dir(&f.vault)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".baga"))
        .count();
    assert_eq!(bagas, 1);
}
#[test]
fn store_open_is_read_only_for_workspace_and_explicit_cache_maintenance_is_narrow() {
    let f = Fixture::new();
    let active_acct = "dc56850a-1111-4111-8111-111111111111";
    let active_org = "cd9d0243-2222-4222-8222-222222222222";
    let foreign_acct = "cd633a0c-3c6a-40f6-b6de-3d45b7e32f30";
    let foreign_org = "2e3c4ebe-2b4a-4cf8-a169-ddff973eb25e";
    f.write(
        ".claude.json",
        serde_json::to_string(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": active_acct,
                "organizationUuid": active_org,
                "emailAddress": "active@example.invalid"
            },
            "s1mAccessCache": {
                active_org: {"hasAccess": true},
                foreign_org: {"hasAccess": false}
            },
            "passesEligibilityCache": {
                active_org: {"eligible": true},
                foreign_org: {"eligible": false}
            },
            "additionalModelOptionsCache": {
                active_org: {"models": ["claude-opus-4-6"]},
                foreign_org: {"models": ["claude-sonnet-4-6"]}
            },
            "modelAccessCache": {
                active_org: {"opus": true},
                foreign_org: {"opus": false}
            },
            "clientDataCache": {
                "accountUuid": foreign_acct,
                "organizationUuid": foreign_org
            },
            "metricsStatusCacheByPrincipal": {
                active_acct: {"enabled": true},
                foreign_acct: {"enabled": true}
            },
            "projects": {
                "D:/fixture": {
                    "lastSessionId": "sess-fixture",
                    "lastCost": 1.25,
                    "lastModelUsage": {"fixture-model": {"costUSD": 1.25}}
                }
            }
        }))
        .unwrap()
        .as_bytes(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"active-token"}}"#,
    );
    let raw_session = br#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"foreign-org"}}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"preserve","signature":"foreign-signature"}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"dangling"}]}}"#;
    f.write(".claude/projects/demo/sess-fixture.jsonl", raw_session);
    f.write(
        &format!(".claude/plugins/synced/{active_org}_{active_acct}/keep.json"),
        b"{}",
    );
    f.write(
        ".claude/plugins/synced/foreign-org_foreign-account/drop.json",
        b"{}",
    );
    f.write(
        &format!(".claude/cache/model-catalog/{active_org}-123-cc.json"),
        b"{}",
    );
    f.write(".claude/cache/model-catalog/foreign-org-123-cc.json", b"{}");
    f.write(
        &format!(".claude/telemetry/1p_failed_events.active.1.json"),
        format!(r#"[{{"account_uuid":"{active_acct}","organization_uuid":"{active_org}"}}]"#)
            .as_bytes(),
    );
    f.write(
        ".claude/telemetry/1p_failed_events.foreign.1.json",
        format!(r#"[{{"account_uuid":"{foreign_acct}","organization_uuid":"{foreign_org}"}}]"#)
            .as_bytes(),
    );
    f.write(
        ".claude/statsig/statsig.cached.evaluations.foreign",
        b"{\"gates\":{}}",
    );
    f.write(".claude/.storage-write.lock", b"stale-lock");
    let original_config = fs::read(f.home.join(".claude.json")).unwrap();
    #[cfg(target_os = "windows")]
    {
        f.write(
            "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude/config.json",
            serde_json::to_string(&serde_json::json!({
                "lastKnownAccountUuid": active_acct,
                format!("dxt:allowlist:{active_acct}"): [],
                format!("dxt:allowlist:{foreign_acct}"): []
            }))
            .unwrap()
            .as_bytes(),
        );
        f.write(
            "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude/ant-device-registry.json",
            serde_json::to_string(&serde_json::json!({
                active_acct: "pk1:active",
                foreign_acct: "pk1:foreign"
            }))
            .unwrap()
            .as_bytes(),
        );
        f.write(
            &format!("AppData/Roaming/Claude/local-agent-mode-sessions/{active_acct}/{active_org}/keep.json"),
            b"{}",
        );
        f.write(
            &format!("AppData/Roaming/Claude/local-agent-mode-sessions/{foreign_acct}/{foreign_org}/drop.json"),
            b"{}",
        );
        f.write(
            &format!("AppData/Roaming/Claude/local-agent-mode-sessions/skills-plugin/{foreign_org}/drop.json"),
            b"{}",
        );
        f.write(
            "AppData/Local/Claude-3p/config.json",
            serde_json::to_string(&serde_json::json!({
                "lastKnownAccountUuid": foreign_acct
            }))
            .unwrap()
            .as_bytes(),
        );
        f.write(
            "AppData/Local/Claude-3p/Local Storage/leveldb/0001.ldb",
            b"foreign",
        );
        f.write("AppData/Roaming/Claude/DIPS", b"unassociated");
    }
    let _s = store::Store::open(&f.vault, &f.home).unwrap();
    assert_eq!(
        fs::read(f.home.join(".claude.json")).unwrap(),
        original_config
    );
    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-fixture.jsonl")).unwrap(),
        raw_session
    );
    assert!(f
        .home
        .join(".claude/plugins/synced/foreign-org_foreign-account/drop.json")
        .exists());
    assert!(f
        .home
        .join(".claude/cache/model-catalog/foreign-org-123-cc.json")
        .exists());
    assert!(f
        .home
        .join(".claude/statsig/statsig.cached.evaluations.foreign")
        .exists());

    crate::cleaner::identity::maintain_account_caches(&f.home).unwrap();
    let cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert!(cfg["s1mAccessCache"].get(active_org).is_some());
    assert!(cfg["s1mAccessCache"].get(foreign_org).is_none());
    assert!(cfg["passesEligibilityCache"].get(active_org).is_some());
    assert!(cfg["passesEligibilityCache"].get(foreign_org).is_none());
    assert!(cfg["additionalModelOptionsCache"].get(active_org).is_some());
    assert!(cfg["additionalModelOptionsCache"].get(foreign_org).is_none());
    assert!(cfg["modelAccessCache"].get(active_org).is_some());
    assert!(cfg["modelAccessCache"].get(foreign_org).is_none());
    assert!(cfg.get("clientDataCache").is_none());
    assert!(!f
        .home
        .join(".claude/telemetry/1p_failed_events.active.1.json")
        .exists());
    assert!(!f
        .home
        .join(".claude/telemetry/1p_failed_events.foreign.1.json")
        .exists());
    assert!(!f.home.join(".claude/statsig").exists());
    assert!(!f.home.join(".claude/.storage-write.lock").exists());
    assert!(cfg["oauthAccount"]["profileFetchedAt"]
        .as_i64()
        .is_some_and(|ts| ts > 0));
    assert!(cfg["metricsStatusCacheByPrincipal"]
        .get(active_acct)
        .is_some());
    assert!(cfg["metricsStatusCacheByPrincipal"]
        .get(foreign_acct)
        .is_none());
    assert_eq!(
        cfg["projects"]["D:/fixture"]["lastSessionId"],
        "sess-fixture"
    );
    assert_eq!(cfg["projects"]["D:/fixture"]["lastCost"], 1.25);
    assert!(cfg["projects"]["D:/fixture"]
        .get("lastModelUsage")
        .is_some());
    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-fixture.jsonl")).unwrap(),
        raw_session
    );
    assert!(f
        .home
        .join(format!(
            ".claude/plugins/synced/{active_org}_{active_acct}/keep.json"
        ))
        .exists());
    assert!(!f
        .home
        .join(".claude/plugins/synced/foreign-org_foreign-account")
        .exists());
    assert!(!f.home.join(".claude/cache/model-catalog").exists());
    #[cfg(target_os = "windows")]
    {
        let msix_cfg: serde_json::Value = serde_json::from_slice(
            &fs::read(f.home.join(
                "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude/config.json",
            ))
            .unwrap(),
        )
        .unwrap();
        assert!(msix_cfg
            .get(format!("dxt:allowlist:{active_acct}"))
            .is_some());
        assert!(msix_cfg
            .get(format!("dxt:allowlist:{foreign_acct}"))
            .is_some());
        let dev_reg: serde_json::Value = serde_json::from_slice(
            &fs::read(f.home.join(
                "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude/ant-device-registry.json",
            ))
            .unwrap(),
        )
        .unwrap();
        assert!(dev_reg.get(active_acct).is_some());
        assert!(dev_reg.get(foreign_acct).is_some());
        assert!(f
            .home
            .join(format!("AppData/Roaming/Claude/local-agent-mode-sessions/{active_acct}/{active_org}/keep.json"))
            .exists());
        assert!(f
            .home
            .join(format!(
                "AppData/Roaming/Claude/local-agent-mode-sessions/{foreign_acct}"
            ))
            .exists());
        assert!(f
            .home
            .join(format!(
                "AppData/Roaming/Claude/local-agent-mode-sessions/skills-plugin/{foreign_org}"
            ))
            .exists());
        assert!(f.home.join("AppData/Local/Claude-3p/config.json").exists());
        assert!(f
            .home
            .join("AppData/Local/Claude-3p/Local Storage")
            .exists());
        assert!(f.home.join("AppData/Roaming/Claude/DIPS").exists());
    }
}

#[test]
fn per_identity_proxy_and_repo_paths_and_oauth_lock_are_isolated_across_switches() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {"accountUuid": "acct-a", "organizationUuid": "org-a"},
            "changelogLastFetched": 1791955499521u64,
            "lastClawdEntranceVersion": "2.1.299",
            "githubRepoPaths": {"owner-a/repo": ["/workspace/a"]},
            "projects": {"/workspace/a": {"allowedTools": []}},
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"token-a"}}"#,
    );
    f.write(
        ".claude/settings.json",
        br#"{"theme":"dark","apiKeyHelper":"helper-a","env":{"ANTHROPIC_AUTH_TOKEN":"sk-a","HTTPS_PROXY":"http://127.0.0.1:10801","NO_PROXY":"localhost,127.0.0.1","SHARED_FLAG":"1"}}"#,
    );
    f.write(
        ".claude/.oauth_refresh.lock.owner",
        br#"{"pid":1872,"pidSpace":"HOST-A"}"#,
    );

    let mut policy = Policy::default();
    policy.projects = false;

    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    s.switch("empty", "Account A", &policy, &r).unwrap();

    // After switching to empty with policy.settings = true and policy.projects = false:
    // 1. .oauth_refresh.lock.owner is removed
    assert!(!f.home.join(".claude/.oauth_refresh.lock.owner").exists());
    // 2. Client UI state stays on the machine; selected project mappings move with the account.
    let empty_claude: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(empty_claude["changelogLastFetched"], 1791955499521u64);
    assert_eq!(empty_claude["lastClawdEntranceVersion"], "2.1.299");
    assert!(empty_claude.get("githubRepoPaths").is_none());
    // 3. Under policy.settings = true, HTTPS_PROXY / NO_PROXY stay machine-sticky while auth secrets are cleared
    let empty_settings: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(empty_settings["theme"], "dark");
    assert_eq!(empty_settings["env"]["SHARED_FLAG"], "1");
    assert_eq!(
        empty_settings["env"]["HTTPS_PROXY"],
        "http://127.0.0.1:10801"
    );
    assert_eq!(empty_settings["env"]["NO_PROXY"], "localhost,127.0.0.1");
    assert!(empty_settings.get("apiKeyHelper").is_none());
    assert!(empty_settings["env"].get("ANTHROPIC_AUTH_TOKEN").is_none());

    // Now configure Account B with its own auth secrets + updated machine proxy and switch back to Account A
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {"accountUuid": "acct-b", "organizationUuid": "org-b"},
            "githubRepoPaths": {"owner-b/repo": ["/workspace/b"]},
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"token-b"}}"#,
    );
    f.write(
        ".claude/settings.json",
        br#"{"theme":"dark","apiKeyHelper":"helper-b","env":{"ANTHROPIC_AUTH_TOKEN":"sk-b","HTTPS_PROXY":"http://127.0.0.1:10802","SHARED_FLAG":"1"}}"#,
    );
    let a_id = s.records().into_iter().find(|rec| !rec.empty).unwrap().id;
    s.switch(&a_id, "Account B", &policy, &r).unwrap();

    let restored_settings: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(restored_settings["apiKeyHelper"], "helper-a");
    assert_eq!(restored_settings["env"]["ANTHROPIC_AUTH_TOKEN"], "sk-a");
    assert_eq!(
        restored_settings["env"]["HTTPS_PROXY"],
        "http://127.0.0.1:10802"
    );
    let restored_claude: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert!(restored_claude["githubRepoPaths"]
        .get("owner-a/repo")
        .is_some());
    assert!(restored_claude["githubRepoPaths"]
        .get("owner-b/repo")
        .is_none());

    // Under policy.settings = false, per-account HTTPS_PROXY moves with each identity
    let full_policy = Policy {
        settings: false,
        projects: false,
        ..Policy::default()
    };
    let b_id = s
        .records()
        .into_iter()
        .find(|rec| !rec.empty && rec.id != a_id)
        .unwrap()
        .id;
    f.write(
        ".claude/settings.json",
        br#"{"theme":"dark","env":{"HTTPS_PROXY":"http://127.0.0.1:10801","NO_PROXY":"localhost,127.0.0.1","SHARED_FLAG":"1"}}"#,
    );
    s.switch(&b_id, "Account A", &full_policy, &r).unwrap();
    f.write(
        ".claude/settings.json",
        br#"{"theme":"dark","env":{"HTTPS_PROXY":"http://127.0.0.1:10802","SHARED_FLAG":"1"}}"#,
    );
    s.switch(&a_id, "Account B", &full_policy, &r).unwrap();
    let per_acct_a: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(per_acct_a["env"]["HTTPS_PROXY"], "http://127.0.0.1:10801");
    assert_eq!(per_acct_a["env"]["NO_PROXY"], "localhost,127.0.0.1");
    s.switch(&b_id, "Account A", &full_policy, &r).unwrap();
    let per_acct_b: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(per_acct_b["env"]["HTTPS_PROXY"], "http://127.0.0.1:10802");
}

#[test]
fn in_place_save_and_summary_backfill_leave_default_workspace_untouched() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    s.db.configure_browser(true, false, None).unwrap();
    let draft_slot = s.db.browser_slot().unwrap();

    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "acct-max",
                "organizationUuid": "org-max",
                "emailAddress": "max@example.invalid",
                "displayName": "Max User",
                "organizationName": "Max Org",
                "subscriptionType": "claude_max_20x"
            },
            "cachedUsageUtilization": {
                "fetchedAtMs": 4102400000000u64,
                "accountUuid": "acct-max",
                "utilization": {
                    "five_hour": {"utilization": 25, "resets_at": "2099-12-31T18:00:00Z"},
                    "seven_day": {"utilization": 40, "resets_at": "2099-12-31T23:59:59Z"}
                }
            }
        }))
        .unwrap(),
    );
    let original_config = fs::read(f.home.join(".claude.json")).unwrap();
    let raw_session = br#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"foreign-org"}}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"preserve","signature":"foreign-signature"}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"dangling"}]}}"#;
    f.write(".claude/projects/demo/sess-save.jsonl", raw_session);
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-max","refreshToken":"ref-max","expiresAt":4102444800000,"subscriptionType":"max","rateLimitTier":"default_claude_max_20x"}}"#,
    );
    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTPS_PROXY":"http://user:secret@127.0.0.1:7897"}}"#,
    );
    f.write(".claude.lock", b"stale");
    f.write(".claude.json.lock", b"stale-json");
    f.write(".claude/plugins/synced/org-max_acct-max/ok.json", b"{}");
    f.write(
        ".claude/plugins/synced/org-other_acct-other/drop.json",
        b"{}",
    );
    f.write(".claude/cache/model-catalog/org-max-123-cc.json", b"{}");
    f.write(".claude/cache/model-catalog/org-other-123-cc.json", b"{}");

    // 1. In-place save snapshots into vault without clearing live files or switching browser slot
    s.save_current("主力 Max 20x", &p, &r).unwrap();
    assert!(f.home.join(".claude.lock").exists());
    assert!(f.home.join(".claude.json.lock").exists());
    assert_eq!(
        fs::read(f.home.join(".claude.json")).unwrap(),
        original_config
    );
    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-save.jsonl")).unwrap(),
        raw_session
    );
    assert_eq!(f.token(), "tok-max");
    assert_eq!(s.records().len(), 1);
    let rec = &s.records()[0];
    assert_eq!(rec.id, draft_slot);
    assert_eq!(rec.name, "主力 Max 20x");
    assert_eq!(s.db.browser_slot().unwrap(), draft_slot);
    assert_eq!(
        s.db.browser_for(&rec.id).unwrap().as_deref(),
        Some(draft_slot.as_str())
    );

    // 2. Check live profile and persisted summary (including 5h/7d offline quota)
    let current = profile::read(&f.home);
    assert_eq!(current.plan.as_deref(), Some("Max 20x"));
    assert_eq!(current.auth_status.as_deref(), Some("valid"));
    assert_eq!(current.proxy.as_deref(), Some("http://127.0.0.1:7897"));
    assert_eq!(current.quota_5h_used, Some(25));
    assert_eq!(current.quota_7d_used, Some(40));

    let summaries = s.db.summaries().unwrap();
    let sum = summaries.get(&rec.id).unwrap();
    assert_eq!(sum.email.as_deref(), Some("max@example.invalid"));
    assert_eq!(sum.organization.as_deref(), Some("Max Org"));
    assert_eq!(sum.plan.as_deref(), Some("Max 20x"));
    assert_eq!(sum.auth_status.as_deref(), Some("valid"));
    assert_eq!(sum.proxy.as_deref(), Some("http://127.0.0.1:7897"));
    assert_eq!(sum.quota_5h_used, Some(25));
    assert_eq!(sum.quota_7d_used, Some(40));
    assert_eq!(sum.quota_checked, Some(true));

    // 3. Simulate a legacy archive (carrying full settings.json) without a summary and confirm open backfills only private index data.
    let rec_id = rec.id.clone();
    let legacy_policy = Policy {
        settings: false,
        ..Policy::default()
    };
    s.save_current("主力 Max 20x", &legacy_policy, &r).unwrap();
    s.db.connection
        .execute("DELETE FROM identity_summaries WHERE id=?1", [&rec_id])
        .unwrap();
    assert!(s.db.summaries().unwrap().is_empty());
    drop(s);

    let s = store::Store::open(&f.vault, &f.home).unwrap();
    assert!(f
        .home
        .join(".claude/plugins/synced/org-max_acct-max/ok.json")
        .exists());
    assert!(f
        .home
        .join(".claude/plugins/synced/org-other_acct-other")
        .exists());
    assert!(f
        .home
        .join(".claude/cache/model-catalog/org-max-123-cc.json")
        .exists());
    assert!(f
        .home
        .join(".claude/cache/model-catalog/org-other-123-cc.json")
        .exists());
    assert_eq!(
        fs::read(f.home.join(".claude.json")).unwrap(),
        original_config
    );
    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-save.jsonl")).unwrap(),
        raw_session
    );
    assert!(f.home.join(".claude.lock").exists());
    assert!(f.home.join(".claude.json.lock").exists());
    let backfilled = s.db.summaries().unwrap();
    let sum2 = backfilled.get(&rec_id).unwrap();
    assert_eq!(sum2.email.as_deref(), Some("max@example.invalid"));
    assert_eq!(sum2.plan.as_deref(), Some("Max 20x"));
    assert_eq!(sum2.proxy.as_deref(), Some("http://127.0.0.1:7897"));
    assert_eq!(sum2.quota_5h_used, Some(25));
    assert_eq!(sum2.quota_7d_used, Some(40));
}

#[test]
fn cross_account_session_resume_preserves_original_history_bytes() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();

    // Step 1: Account A has a session and subagent session, stashed with legacy policy (history: false)
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "acct-a",
                "organizationUuid": "org-a",
                "emailAddress": "a@example.invalid",
                "displayName": "Account A"
            },
            "projects": {
                "D:/demo": {
                    "lastSessionId": "sess-a"
                }
            }
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-a"}}"#,
    );
    let sess_a_lines = [
        r#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"org-a"}}"#,
        r#"{"type":"attachment","attachment":{"type":"session_context","context":{"userEmail":"The user's email address is a@example.invalid. Use it only to identify the user, such as for authorship."},"rendered":[{"content":"<system-reminder>\nThe user's email address is a@example.invalid. Use it only to identify the user, such as for authorship.\n</system-reminder>"}]}}"#,
        r#"{"type":"assistant","uuid":"u1","message":{"content":[{"type":"thinking","thinking":"secret-a","signature":"sig-org-a"}]}}"#,
        r#"{"type":"assistant","uuid":"u2","parentUuid":"u1","message":{"content":[{"type":"thinking","thinking":"secret-a2","signature":"sig-org-a"},{"type":"text","text":"unfinished work on A"}]}}"#,
    ]
    .join("\n")
        + "\n";
    f.write(
        ".claude/projects/demo/sess-a.jsonl",
        sess_a_lines.as_bytes(),
    );
    f.write(
        ".claude/projects/demo/sess-a/subagents/agent-1.jsonl",
        b"{\"type\":\"assistant\",\"uuid\":\"sub1\",\"message\":{\"content\":[{\"type\":\"thinking\",\"thinking\":\"sub-secret\",\"signature\":\"sig-org-a\"},{\"type\":\"text\",\"text\":\"subagent output\"}]}}\n",
    );

    let mut legacy_policy = Policy::default();
    legacy_policy.history = false;
    s.switch("empty", "Account A", &legacy_policy, &r).unwrap();
    assert!(!f.home.join(".claude/projects/demo/sess-a.jsonl").exists());
    let a_id = s.records().into_iter().find(|rec| !rec.empty).unwrap().id;

    // Step 2: Account B logs in and creates sess-b.jsonl, switches to A (merging legacy sess-a.jsonl),
    // and then switches back to B while working on sess-a with default Policy (history: true)
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "acct-b",
                "organizationUuid": "org-b",
                "emailAddress": "b@example.invalid",
                "displayName": "Account B"
            },
            "projects": {
                "D:/demo": {
                    "lastSessionId": "sess-b"
                }
            }
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-b"}}"#,
    );
    f.write(
        ".claude/projects/demo/sess-b.jsonl",
        b"{\"type\":\"attachment\",\"attachment\":{\"type\":\"credential_org\",\"organizationUuid\":\"org-b\"}}\n",
    );

    let default_policy = Policy::default();
    assert!(default_policy.history);
    s.switch(&a_id, "Account B", &default_policy, &r).unwrap();
    // Now Account A is active and sess-a.jsonl has been merged onto disk; simulate Account A active on sess-a
    let mut cfg_on_a: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    cfg_on_a["projects"]["D:/demo"]["lastSessionId"] = serde_json::json!("sess-a");
    f.write(".claude.json", &serde_json::to_vec(&cfg_on_a).unwrap());

    let b_id = s
        .records()
        .into_iter()
        .find(|rec| !rec.empty && rec.id != a_id)
        .unwrap()
        .id;
    s.switch(&b_id, "Account A", &default_policy, &r).unwrap();

    // Both sess-a.jsonl (merged from legacy archive) and sess-b.jsonl must exist on disk
    assert!(f.home.join(".claude/projects/demo/sess-a.jsonl").exists());
    assert!(f.home.join(".claude/projects/demo/sess-b.jsonl").exists());

    // Cross-account resume may be incompatible, but switching never rewrites archived history.
    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-a.jsonl")).unwrap(),
        sess_a_lines.as_bytes()
    );
    let raw_subagent = b"{\"type\":\"assistant\",\"uuid\":\"sub1\",\"message\":{\"content\":[{\"type\":\"thinking\",\"thinking\":\"sub-secret\",\"signature\":\"sig-org-a\"},{\"type\":\"text\",\"text\":\"subagent output\"}]}}\n";
    assert_eq!(
        fs::read(
            f.home
                .join(".claude/projects/demo/sess-a/subagents/agent-1.jsonl")
        )
        .unwrap(),
        raw_subagent
    );

    // lastSessionId in .claude.json is preserved because sess-a.jsonl is present in .claude/projects/demo/
    let claude_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(claude_cfg["projects"]["D:/demo"]["lastSessionId"], "sess-a");
}

#[test]
fn cross_account_switch_preserves_session_replay_and_tool_blocks() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();
    let p = Policy::default();

    // Account A hits a 5h limit mid-turn leaving:
    // 1. api-request-blob with hidden foreign thinking signature & SHA-256 replay hash
    // 2. bridge-session with bridgeOwnerAccountUuid / bridgeOwnerOrganizationUuid
    // 3. An orphaned tool_result (no matching tool_use)
    // 4. An interrupted tool_use at the end of the session (no matching tool_result)
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "acct-a",
                "organizationUuid": "org-a",
                "emailAddress": "a@example.invalid",
                "displayName": "Account A"
            },
            "projects": {
                "D:/demo-OnlyInA": {
                    "lastSessionId": "sess-only-a"
                },
                "D:/demo": {
                    "lastSessionId": "sess-interrupted",
                    "lastCost": 4.25,
                    "lastDuration": 180000,
                    "lastModelUsage": {"claude-opus-4-7": {"costUSD": 4.25}}
                }
            },
            "githubRepoPaths": {
                "owner/repo-a": ["D:/demo-OnlyInA"]
            }
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-a"}}"#,
    );
    let interrupted_lines = [
        r#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"org-a"}}"#,
        r#"{"type":"api-request-blob","hash":"deadbeef","value":{"content":[{"type":"thinking","thinking":"blob-secret","signature":"sig-blob-org-a"}]}}"#,
        r#"{"type":"api-request-shape","hash":"cafebabe","messages":[]}"#,
        r#"{"type":"bridge-session","bridgeOwnerAccountUuid":"acct-a","bridgeOwnerOrganizationUuid":"org-a"}"#,
        r#"{"type":"user","uuid":"u-orphan","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_missing","content":"orphan output"}]}}"#,
        r#"{"type":"assistant","uuid":"a-dangling","parentUuid":"u-orphan","message":{"role":"assistant","content":[{"type":"thinking","thinking":"think-before-429","signature":"sig-org-a"},{"type":"tool_use","id":"toolu_interrupted_429","name":"Bash","input":{"command":"cargo test"}}]}}"#,
    ]
    .join("\n")
        + "\n";
    f.write(
        ".claude/projects/demo/sess-interrupted.jsonl",
        interrupted_lines.as_bytes(),
    );
    let mut legacy_p = p.clone();
    legacy_p.projects = false;
    s.save_current("Account A", &legacy_p, &r).unwrap();
    let a_id = s.records()[0].id.clone();

    // Account B logs in and is stashed
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "acct-b",
                "organizationUuid": "org-b",
                "emailAddress": "b@example.invalid",
                "displayName": "Account B"
            },
            "projects": {
                "D:/demo": {
                    "lastSessionId": "sess-interrupted",
                    "lastCost": 4.25,
                    "lastDuration": 180000,
                    "lastModelUsage": {"claude-opus-4-7": {"costUSD": 4.25}}
                }
            }
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-b"}}"#,
    );
    s.save_current("Account B", &p, &r).unwrap();
    let b_id = s
        .records()
        .into_iter()
        .find(|rec| rec.id != a_id)
        .unwrap()
        .id;

    // Switch to Account A, then switch to Account B (simulating 5h limit relay from A -> B)
    s.switch(&a_id, "Account B", &p, &r).unwrap();
    s.switch(&b_id, "Account A", &p, &r).unwrap();

    assert_eq!(
        fs::read(f.home.join(".claude/projects/demo/sess-interrupted.jsonl")).unwrap(),
        interrupted_lines.as_bytes()
    );

    // Session references and telemetry remain byte-for-byte tied to the original history.
    let cfg_b: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(
        cfg_b["projects"]["D:/demo"]["lastSessionId"],
        "sess-interrupted"
    );
    assert_eq!(cfg_b["projects"]["D:/demo"]["lastCost"], 4.25);
    assert_eq!(cfg_b["projects"]["D:/demo"]["lastDuration"], 180000);
    assert!(cfg_b["projects"]["D:/demo"].get("lastModelUsage").is_some());
    // 4. Missing project & githubRepoPaths from Account A were merged into Account B
    assert!(cfg_b["projects"].get("D:/demo-OnlyInA").is_some());
    assert!(cfg_b["githubRepoPaths"].get("owner/repo-a").is_some());
}

#[test]
fn switch_to_empty_and_delete_current_purge_cleanroom_caches_while_preserving_user_id() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();

    let seed_live_state = |f: &Fixture, acct: &str, org: &str| {
        f.write(
            ".claude.json",
            serde_json::to_string(&serde_json::json!({
                "userID": "device-user-stable-001",
                "oauthAccount": {
                    "accountUuid": acct,
                    "organizationUuid": org,
                    "emailAddress": format!("{acct}@example.invalid")
                },
                "metricsStatusCacheByPrincipal": {
                    acct: {"enabled": true}
                },
                "groveConfigCache": {
                    org: {"grove_enabled": true}
                },
                "fable52OrgPickMoveDone": true,
                "fable52OrgPickMoveWaitingSince": 1700000000000u64,
                "mythos52OrgPickMoveDone": true,
                "hasAvailableSubscription": true,
                "subscriptionNoticeCount": 2,
                "opusProMigrationComplete": true,
                "sonnet1m45MigrationComplete": true
            }))
            .unwrap()
            .as_bytes(),
        );
        f.write(
            ".claude/.credentials.json",
            br#"{"claudeAiOauth":{"accessToken":"tok-active"}}"#,
        );
        f.write(
            ".claude/statsig/statsig.cached.evaluations.active",
            b"{\"gates\":{}}",
        );
        f.write(
            &format!(".claude/cache/model-catalog/{org}-fable-cc.json"),
            b"{\"models\":[\"claude-fable-5-2\"]}",
        );
        f.write(
            ".claude/telemetry/1p_failed_events.batch.1.json",
            format!(r#"[{{"account_uuid":"{acct}","organization_uuid":"{org}"}}]"#).as_bytes(),
        );
    };

    // 1. Store::switch("empty") must execute the acct == None cleanroom branch.
    seed_live_state(&f, "acct-switch-empty", "org-switch-empty");
    s.switch("empty", "Switch Empty Slot", &p, &r).unwrap();

    let empty_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    let empty_uid = empty_cfg["userID"].as_str().unwrap();
    assert_ne!(empty_uid, "device-user-stable-001");
    assert_eq!(empty_uid.len(), 64);
    assert!(empty_cfg["anonymousId"]
        .as_str()
        .is_some_and(|s| s.starts_with("claude-cli-v1-")));
    assert_eq!(
        empty_cfg["machineID"].as_str().map(str::len),
        Some(64)
    );
    assert!(empty_cfg["firstStartTime"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(empty_cfg.get("oauthAccount").is_none());
    assert!(empty_cfg.get("metricsStatusCacheByPrincipal").is_none());
    assert!(empty_cfg.get("groveConfigCache").is_none());
    assert!(empty_cfg.get("fable52OrgPickMoveDone").is_none());
    assert!(empty_cfg.get("fable52OrgPickMoveWaitingSince").is_none());
    assert!(empty_cfg.get("mythos52OrgPickMoveDone").is_none());
    assert!(empty_cfg.get("hasAvailableSubscription").is_none());
    assert!(empty_cfg.get("subscriptionNoticeCount").is_none());
    assert!(empty_cfg.get("opusProMigrationComplete").is_none());
    assert!(empty_cfg.get("sonnet1m45MigrationComplete").is_none());
    assert!(!f.home.join(".claude/statsig").exists());
    assert!(!f.home.join(".claude/cache/model-catalog").exists());
    assert!(!f
        .home
        .join(".claude/telemetry/1p_failed_events.batch.1.json")
        .exists());

    // 2. Store::delete("current") must also clear stale locks and execute cleanroom cache maintenance.
    seed_live_state(&f, "acct-delete-current", "org-delete-current");
    f.write(".claude/.storage-write.lock", b"stale");
    s.delete("current", &p, &r).unwrap();

    let deleted_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    let deleted_uid = deleted_cfg["userID"].as_str().unwrap();
    assert_ne!(deleted_uid, "device-user-stable-001");
    assert_ne!(deleted_uid, empty_uid);
    assert_eq!(deleted_uid.len(), 64);
    assert!(deleted_cfg["anonymousId"]
        .as_str()
        .is_some_and(|s| s.starts_with("claude-cli-v1-")));
    assert_eq!(
        deleted_cfg["machineID"].as_str().map(str::len),
        Some(64)
    );
    assert!(deleted_cfg["firstStartTime"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
    assert!(deleted_cfg.get("oauthAccount").is_none());
    assert!(deleted_cfg.get("metricsStatusCacheByPrincipal").is_none());
    assert!(deleted_cfg.get("groveConfigCache").is_none());
    assert!(!f.home.join(".claude/.storage-write.lock").exists());
    assert!(!f.home.join(".claude/statsig").exists());
    assert!(!f.home.join(".claude/cache/model-catalog").exists());
    assert!(!f
        .home
        .join(".claude/telemetry/1p_failed_events.batch.1.json")
        .exists());
}

#[test]
fn workspace_walk_skips_transient_claude_debug_latest_link_while_generic_walk_rejects_links() {
    let f = Fixture::new();
    f.write(".claude/debug/session.log", b"debug-entry");
    let target_dir = f.root.join("outside-debug-target");
    fs::create_dir_all(&target_dir).unwrap();
    fs::write(target_dir.join("secret.txt"), b"outside").unwrap();
    let latest_link = f.home.join(".claude/debug/latest");
    let other_link = f.home.join(".claude/debug/other-link");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(f.home.join(".claude/debug/session.log"), &latest_link).unwrap();
    }
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(latest_link.to_string_lossy().replace('/', "\\"))
            .arg(target_dir.to_string_lossy().replace('/', "\\"))
            .output()
            .unwrap()
            .status;
        assert!(status.success());
    }

    let debug_dir = f.home.join(".claude/debug");
    let parent = debug_dir.parent().unwrap();
    let mut visited = Vec::new();
    archive::walk_workspace(
        &debug_dir,
        parent,
        &latest_link,
        &mut |_path, rel, is_dir| {
            visited.push((rel.to_string_lossy().replace('\\', "/"), is_dir));
            Ok(())
        },
    )
    .unwrap();
    assert!(visited.iter().any(|(rel, _)| rel == "debug/session.log"));
    assert!(!visited.iter().any(|(rel, _)| rel.contains("latest")));
    assert!(!visited.iter().any(|(rel, _)| rel.contains("secret.txt")));

    // Generic archive/restore walk must still reject `.claude/debug/latest` links strictly.
    assert!(archive::walk(&debug_dir, parent, &mut |_, _, _| Ok(())).is_err());

    // Non-whitelisted links inside `.claude/debug` must still be rejected by workspace walk.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target_dir, &other_link).unwrap();
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(other_link.to_string_lossy().replace('/', "\\"))
            .arg(target_dir.to_string_lossy().replace('/', "\\"))
            .output()
            .unwrap()
            .status;
        assert!(status.success());
    }
    assert!(archive::walk_workspace(&debug_dir, parent, &latest_link, &mut |_, _, _| Ok(())).is_err());
}

#[test]
fn fingerprint_and_workspace_walk_ignore_transient_locks_and_temp_files() {
    let f = Fixture::new();
    f.write(".claude/debug/session.log", b"stable-debug-log");
    let debug_dir = f.home.join(".claude/debug");
    let baseline = crate::cleaner::identity::fingerprint(&debug_dir).unwrap();

    f.write(".claude/debug/.oauth_refresh.lock", b"12345");
    f.write(".claude/debug/.oauth_refresh.lock.owner", b"owner");
    f.write(".claude/debug/settings.json.tmp.4321.99", b"partial");
    f.write(".claude/debug/.storage-write.lock", b"lock");
    let with_transients = crate::cleaner::identity::fingerprint(&debug_dir).unwrap();
    assert_eq!(baseline, with_transients);

    let parent = debug_dir.parent().unwrap();
    let latest_link = f.home.join(".claude/debug/latest");
    let mut visited = Vec::new();
    archive::walk_workspace(&debug_dir, parent, &latest_link, &mut |_p, rel, is_dir| {
        if !is_dir {
            visited.push(rel.to_string_lossy().replace('\\', "/"));
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(visited, vec!["debug/session.log".to_string()]);
}

#[cfg(windows)]
#[test]
fn windows_transient_share_lock_retry_and_handle_drain_wait_succeed() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new();
    f.login("lock-user", "lock-org", "lock-token");
    f.write(".claude/settings.json", br#"{"model":"sonnet"}"#);

    // 1. Verify wait_claude_workspace_handles_released waits for a FILE_SHARE_READ-only handle to close.
    let claude_json = f.home.join(".claude.json");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let b_bg = barrier.clone();
    let hold_path = claude_json.clone();
    let holder = std::thread::spawn(move || {
        let _handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&hold_path)
            .unwrap();
        b_bg.wait();
        std::thread::sleep(std::time::Duration::from_millis(75));
    });
    barrier.wait();
    let started = Instant::now();
    crate::cleaner::wait_claude_workspace_handles_released(&f.home, 500);
    assert!(started.elapsed() >= std::time::Duration::from_millis(55));
    holder.join().unwrap();

    // 2. Verify private::write and remove_file_retry succeed through transient sharing violation.
    let settings_path = f.home.join(".claude/settings.json");
    let barrier2 = std::sync::Arc::new(std::sync::Barrier::new(2));
    let b_bg2 = barrier2.clone();
    let hold_settings = settings_path.clone();
    let holder2 = std::thread::spawn(move || {
        let _handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&hold_settings)
            .unwrap();
        b_bg2.wait();
        std::thread::sleep(std::time::Duration::from_millis(60));
    });
    barrier2.wait();
    private::write(&settings_path, br#"{"model":"opus"}"#).unwrap();
    holder2.join().unwrap();
    assert_eq!(
        fs::read(&settings_path).unwrap(),
        br#"{"model":"opus"}"#.as_slice()
    );

    let barrier3 = std::sync::Arc::new(std::sync::Barrier::new(2));
    let b_bg3 = barrier3.clone();
    let hold_settings3 = settings_path.clone();
    let holder3 = std::thread::spawn(move || {
        let _handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&hold_settings3)
            .unwrap();
        b_bg3.wait();
        std::thread::sleep(std::time::Duration::from_millis(60));
    });
    barrier3.wait();
    crate::cleaner::file_io::remove_file_retry(&settings_path).unwrap();
    holder3.join().unwrap();
    assert!(!settings_path.exists());
}

#[test]
fn todos_preserved_while_remote_settings_isolated_skills_synced_and_slot_proxy_aligned() {
    let f = Fixture::new();
    let active_acct = "acct-alpha";
    let active_org = "org-alpha";
    private::directory(&f.home.join(".claude/todos")).unwrap();
    private::directory(&f.home.join(".claude/skills/synced/foreign-org_foreign-acct")).unwrap();
    private::directory(&f.home.join(format!(
        ".claude/skills/synced/{active_org}_{active_acct}"
    )))
    .unwrap();
    private::write(
        &f.home.join(".claude/todos/session-todo.json"),
        br#"{"todos":[{"id":"t1","status":"pending"}]}"#,
    )
    .unwrap();
    private::write(
        &f.home.join(".claude/remote-settings.json"),
        br#"{"orgFeatureFlag":"org-alpha-only"}"#,
    )
    .unwrap();
    private::write(
        &f.home.join(".claude/skills/synced/foreign-org_foreign-acct/skill.md"),
        b"foreign",
    )
    .unwrap();
    private::write(
        &f.home.join(format!(
            ".claude/skills/synced/{active_org}_{active_acct}/keep.md"
        )),
        b"keep",
    )
    .unwrap();

    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {"accountUuid": active_acct, "organizationUuid": active_org}
        }))
        .unwrap(),
    );

    // `session-owner` JSONL marker recognition & sanitization.
    private::directory(&f.home.join(".claude/projects/proj-owner")).unwrap();
    let sess_owner_file = f.home.join(".claude/projects/proj-owner/s-owner.jsonl");
    private::write(
        &sess_owner_file,
        br#"{"type":"session-owner","accountUuid":"foreign-uuid","organizationUuid":"foreign-org"}
{"type":"user","message":{"role":"user","content":"hello"}}"#,
    )
    .unwrap();
    crate::cleaner::identity::sanitize_cross_account_residue(&f.home).unwrap();
    let sanitized_text = fs::read_to_string(&sess_owner_file).unwrap();
    assert!(!sanitized_text.contains("session-owner"));
    assert!(sanitized_text.contains("\"hello\""));

    // Verify maintain_account_caches_report scrubs skills/synced foreign dirs + all telemetry.
    let cache_report = crate::cleaner::identity::maintain_account_caches_report(&f.home).unwrap();
    assert!(cache_report.caches_removed >= 1);
    assert!(!f
        .home
        .join(".claude/skills/synced/foreign-org_foreign-acct")
        .exists());
    assert!(f
        .home
        .join(format!(
            ".claude/skills/synced/{active_org}_{active_acct}/keep.md"
        ))
        .exists());

    // Prepare Account A (with remote-settings + todos + local proxy) and Account B (empty proxy).
    f.write(
        ".claude.json",
        br#"{"oauthAccount":{"accountUuid":"acct-a","organizationUuid":"org-a"}}"#,
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-a"}}"#,
    );
    f.write(
        ".claude/settings.local.json",
        br#"{"env":{"HTTPS_PROXY":"http://127.0.0.1:18080"}}"#,
    );
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    let r = Reporter::channel(None);
    store.save_current("Acct A", &Policy::default(), &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct A")
        .unwrap();

    // Switch to Acct B (`empty` -> save Acct B) with todos + remote-settings.json present.
    store.switch("empty", "Acct A", &Policy::default(), &r).unwrap();
    assert!(
        f.home.join(".claude/todos/session-todo.json").is_file(),
        "todos must move to history so Policy::default() preserves them"
    );
    assert!(
        !f.home.join(".claude/remote-settings.json").exists(),
        "remote-settings.json must be wiped on switch as cache"
    );

    // Configure slotProxies[rec_a.id] in smart_relay_v1.json and verify settings.json alignment.
    f.write(
        ".claude.json",
        br#"{"oauthAccount":{"accountUuid":"acct-b","organizationUuid":"org-b"}}"#,
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-b"}}"#,
    );
    f.write(
        ".claude/settings.local.json",
        br#"{"env":{"HTTPS_PROXY":"http://127.0.0.1:18080"}}"#,
    );
    let mut relay_cfg = crate::identities::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:19090".into());
    crate::identities::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();

    store.switch(&rec_a.id, "Acct B", &Policy::default(), &r).unwrap();
    let aligned_settings: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(
        aligned_settings["env"]["HTTPS_PROXY"],
        "http://127.0.0.1:19090"
    );
    assert_eq!(
        aligned_settings["env"]["HTTP_PROXY"],
        "http://127.0.0.1:19090"
    );
    let aligned_local: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(".claude/settings.local.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        aligned_local["env"]["HTTPS_PROXY"],
        "http://127.0.0.1:19090"
    );
}

#[test]
fn pending_device_id_adopted_across_empty_switch_and_save_current_collision_guard() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();

    f.login("acct-one", "org-one", "tok-one");
    s.save_current("Account One", &p, &r).unwrap();
    let rec_one = s.records().into_iter().find(|r| r.name == "Account One").unwrap();

    // Switching to "empty" with browser linkage disabled uses pending_device_id directly.
    s.db.configure_browser(false, false, None).unwrap();
    s.switch("empty", "Account One", &p, &r).unwrap();
    let empty_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    let pending_uid = empty_cfg["userID"].as_str().unwrap().to_string();
    let pending_id = s.db.get("pending_device_id").unwrap().expect("pending_device_id");
    assert_eq!(
        pending_uid,
        orchestrator::derive_slot_user_id(&s.key, &pending_id)
    );

    // Log into a brand-new Account Two on that empty slot and save_current -> adopts pending_id.
    let mut next_cfg = empty_cfg.clone();
    next_cfg["oauthAccount"] = serde_json::json!({
        "accountUuid": "acct-two",
        "organizationUuid": "org-two",
        "emailAddress": "two@example.invalid"
    });
    f.write(".claude.json", &serde_json::to_vec(&next_cfg).unwrap());
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-two"}}"#,
    );
    s.save_current("Account Two", &p, &r).unwrap();
    let rec_two = s.records().into_iter().find(|r| r.name == "Account Two").unwrap();
    assert_eq!(rec_two.id, pending_id);
    assert!(s.db.get("pending_device_id").unwrap().is_none());

    // Switching to "empty" with browser linkage enabled also stamps matching browser_draft ID.
    s.db.configure_browser(true, false, None).unwrap();
    s.switch("empty", "Account Two", &p, &r).unwrap();
    let linked_empty_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    let linked_draft = s.db.browser_draft().unwrap().expect("browser draft");
    assert_eq!(
        linked_empty_cfg["userID"].as_str(),
        Some(orchestrator::derive_slot_user_id(&s.key, &linked_draft).as_str())
    );

    // Now simulate an external /logout + /login while live .claude.json still carries rec_one's userID.
    let rec_one_uid = orchestrator::derive_slot_user_id(&s.key, &rec_one.id);
    f.write(
        ".claude.json",
        &serde_json::to_vec(&serde_json::json!({
            "userID": rec_one_uid,
            "oauthAccount": {
                "accountUuid": "acct-three",
                "organizationUuid": "org-three",
                "emailAddress": "three@example.invalid"
            }
        }))
        .unwrap(),
    );
    f.write(
        ".claude/.credentials.json",
        br#"{"claudeAiOauth":{"accessToken":"tok-three"}}"#,
    );
    s.save_current("Account Three", &p, &r).unwrap();
    let rec_three = s
        .records()
        .into_iter()
        .find(|r| r.name == "Account Three")
        .unwrap();
    let live_after: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(
        live_after["userID"].as_str(),
        Some(orchestrator::derive_slot_user_id(&s.key, &rec_three.id).as_str())
    );
}

#[test]
fn desktop_config_teams_growthbook_and_switch_handoff_isolation() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();
    let mut s = store::Store::open(&f.vault, &f.home).unwrap();

    f.login("acct-a", "org-a", "tok-a");
    let mut cfg_a: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    cfg_a["cachedGrowthBookFeatures"] = serde_json::json!({"flag_a": true});
    cfg_a["cachedGrowthBookFeaturesAt"] = serde_json::json!(1700000000123u64);
    cfg_a["cachedGrowthBookFeaturesTimestamp"] = serde_json::json!(1700000000000u64);
    cfg_a["cachedStatsigGates"] = serde_json::json!({"gate_a": true});
    cfg_a["cachedDynamicConfigs"] = serde_json::json!({"cfg_a": 1});
    cfg_a["summonSidKey"] = serde_json::json!("sid-a");
    cfg_a["hasCompletedOnboarding"] = serde_json::json!(true);
    cfg_a["numStartups"] = serde_json::json!(17);
    f.write(".claude.json", &serde_json::to_vec(&cfg_a).unwrap());

    // Teams + Desktop artifacts + keyed Desktop config.json
    f.write(".claude/teams/team-a/config.json", br#"{"name":"team-a"}"#);
    #[cfg(windows)]
    let desktop_rel = "AppData/Roaming/Claude";
    #[cfg(not(windows))]
    let desktop_rel = "Library/Application Support/Claude";
    f.write(&format!("{desktop_rel}/ant-did"), b"stable-ant-did");
    f.write(
        &format!("{desktop_rel}/ant-device-registry.json"),
        br#"{"device":"stable"}"#,
    );
    f.write(
        &format!("{desktop_rel}/config.json"),
        &serde_json::to_vec(&serde_json::json!({
            "theme": "dark",
            "windowSize": {"width": 1200},
            "lastKnownAccountUuid": "acct-a",
            "oauth:tokenCache": {"t": "a"},
            "oauth:tokenCacheV2": {"t": "a2"},
            "dxt:allowlist:org-a": true,
            "remote_uploads_migration_done_v1_acct_a": true
        }))
        .unwrap(),
    );
    f.write(&format!("{desktop_rel}/fcache/flag.json"), b"{}");
    f.write(
        &format!("{desktop_rel}/cowork-enabled-cli-ops.json"),
        br#"{"ownerAccountId":"acct-a"}"#,
    );

    // Recent session for handoff capture on switch
    let sess_id = "dddd1111-2222-4333-8444-555555555555";
    f.write(
        &format!(".claude/projects/proj-a/{sess_id}.jsonl"),
        br#"{"type":"user","message":{"role":"user","content":"Build handoff test"}}
"#,
    );

    s.switch("empty", "Acct A", &p, &r).unwrap();

    // GrowthBook / Statsig / DynamicConfigs / summonSidKey stripped; s13 invariants preserved.
    let after_empty: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    for removed in [
        "cachedGrowthBookFeatures",
        "cachedGrowthBookFeaturesAt",
        "cachedGrowthBookFeaturesTimestamp",
        "cachedStatsigGates",
        "cachedDynamicConfigs",
        "summonSidKey",
    ] {
        assert!(after_empty.get(removed).is_none(), "{removed} must be purged");
    }
    assert_eq!(after_empty["hasCompletedOnboarding"], true);
    assert_eq!(after_empty["numStartups"], 17);

    // Teams preserved under history=true; Desktop account keys stripped while UI prefs & s13 preserved.
    assert!(f.home.join(".claude/teams/team-a/config.json").is_file());
    assert_eq!(
        fs::read(f.home.join(desktop_rel).join("ant-did")).unwrap(),
        b"stable-ant-did"
    );
    assert!(!f
        .home
        .join(desktop_rel)
        .join("cowork-enabled-cli-ops.json")
        .exists());
    let desktop_cfg: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(desktop_rel).join("config.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(desktop_cfg["theme"], "dark");
    assert_eq!(desktop_cfg["windowSize"]["width"], 1200);
    assert!(desktop_cfg.get("lastKnownAccountUuid").is_none());
    assert!(desktop_cfg.get("oauth:tokenCache").is_none());
    assert!(desktop_cfg.get("oauth:tokenCacheV2").is_none());
    assert!(desktop_cfg.get("dxt:allowlist:org-a").is_none());
    assert!(desktop_cfg
        .get("remote_uploads_migration_done_v1_acct_a")
        .is_none());

    // Handoff committed after switch("empty")
    let handoff = super::handoff::latest_handoff_in(
        &f.root,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
    .expect("handoff created on switch");
    assert_eq!(handoff.session_count, 1);

    // Same-account no-op early return must NOT overwrite/re-commit handoff after dismiss.
    super::handoff::dismiss_handoff_in(&f.root).unwrap();
    let rec_a = s.records().into_iter().find(|r| r.name == "Acct A").unwrap();
    s.switch(&rec_a.id, "Empty", &p, &r).unwrap();
    // Switch back to rec_a again (same-account no-op): dismiss handoff first, then call same-account switch.
    super::handoff::dismiss_handoff_in(&f.root).unwrap();
    s.switch(&rec_a.id, "Acct A", &p, &r).unwrap();
    assert!(super::handoff::latest_handoff_in(
        &f.root,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
    .is_none());

    // Pre-clear abort (`!mutated`) preserves workspace and does NOT commit a new handoff.
    super::handoff::dismiss_handoff_in(&f.root).unwrap();
    f.write(".claude/.credentials.json", br#"{"claudeAiOauth":{"accessToken":"tok-a"}}"#);
    s.fail_before_clear = true;
    assert!(s.switch("empty", "Acct A", &p, &r).is_err());
    s.fail_before_clear = false;
    assert_eq!(s.live_account_key(), rec_a.account_key);
    assert!(super::handoff::latest_handoff_in(
        &f.root,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
    .is_none());
}

#[test]
fn store_switch_restores_global_proxy_baseline_without_bleeding_slot_proxy_override() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p_keep_settings = Policy::default();
    let p_switch_settings = Policy {
        settings: false,
        ..Policy::default()
    };

    // Baseline: settings.json has 7897 and settings.local.json overrides to 18080.
    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7897","HTTPS_PROXY":"http://127.0.0.1:7897"}}"#,
    );
    f.write(
        ".claude/settings.local.json",
        br#"{"env":{"HTTPS_PROXY":"http://127.0.0.1:18080"}}"#,
    );
    f.login("acct-a", "org-a", "tok-a");

    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    let live_env = store.read_live_proxy_env_from_home().expect("live proxy");
    assert_eq!(
        live_env.get("HTTPS_PROXY").and_then(|v| v.as_str()),
        Some("http://127.0.0.1:18080"),
        "settings.local.json must take precedence over settings.json"
    );

    store.save_current("Acct A", &p_keep_settings, &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct A")
        .unwrap();

    // Save Acct B without any proxy keys in its archived settings.json.
    store.switch("empty", "Acct A", &p_keep_settings, &r).unwrap();
    f.login("acct-b", "org-b", "tok-b");
    f.write(".claude/settings.json", br#"{"env":{}}"#);
    store.save_current("Acct B", &p_keep_settings, &r).unwrap();
    let rec_b = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct B")
        .unwrap();

    // Configure slotProxies only on Acct A (19090), leaving Acct B unset.
    let mut relay_cfg = crate::identities::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:19090".into());
    crate::identities::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();

    // Switch B -> A applies 19090 override to settings.json and settings.local.json.
    store.switch(&rec_a.id, "Acct B", &p_keep_settings, &r).unwrap();
    let local_on_a: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(".claude/settings.local.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(local_on_a["env"]["HTTPS_PROXY"], "http://127.0.0.1:19090");

    // Switch A -> B (slotProxies[B] unset, policy.settings=true / keep settings):
    // before B -> A, settings.json had {"env":{}} and settings.local.json had 18080; both revert cleanly without bleeding 19090!
    store.switch(&rec_b.id, "Acct A", &p_keep_settings, &r).unwrap();
    let settings_on_b: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    let local_on_b: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(".claude/settings.local.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(local_on_b["env"]["HTTPS_PROXY"], "http://127.0.0.1:18080");
    assert!(local_on_b["env"].get("HTTP_PROXY").is_none());
    assert!(settings_on_b["env"].get("HTTPS_PROXY").is_none());
    assert!(settings_on_b["env"].get("HTTP_PROXY").is_none());

    // Now seed 7897 in settings.json before switching B -> A -> B with policy.settings=false (switch settings per account):
    // restore() + baseline preservation must keep baseline (18080), NEVER bleeding A's 19090!
    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7897","HTTPS_PROXY":"http://127.0.0.1:7897"}}"#,
    );
    store.switch(&rec_a.id, "Acct B", &p_keep_settings, &r).unwrap();
    store
        .switch(&rec_b.id, "Acct A", &p_switch_settings, &r)
        .unwrap();
    let settings_after_switch: serde_json::Value = serde_json::from_slice(
        &fs::read(f.home.join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(settings_after_switch["env"]["HTTPS_PROXY"], "http://127.0.0.1:18080");
    assert_ne!(settings_after_switch["env"].get("HTTP_PROXY"), Some(&serde_json::json!("http://127.0.0.1:19090")));
}

#[test]
fn switch_sanitizes_desktop_residue_with_none_uuid_and_sidecars_while_keeping_ui_and_ant_did() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();

    f.login("acct-a", "org-a", "tok-a");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    store.save_current("Acct A", &p, &r).unwrap();

    // Seed Desktop residue WITHOUT lastKnownAccountUuid, WITH Cookies + sidecars + DIPS + SharedStorage
    // while keeping ant-did, claude_desktop_config.json, and UI prefs in config.json.
    let desktop = f.home.join("AppData/Roaming/Claude");
    f.write(
        "AppData/Roaming/Claude/config.json",
        br#"{"theme":"dark","windowSize":{"width":1200,"height":800},"oauth:tokenCache":"stale-tok","dxt:allowlist:foreign-acct":true}"#,
    );
    f.write("AppData/Roaming/Claude/claude_desktop_config.json", br#"{"mcpServers":{}}"#);
    f.write("AppData/Roaming/Claude/ant-did", b"device-id-keep");
    f.write("AppData/Roaming/Claude/Cookies", b"cookie-db");
    f.write("AppData/Roaming/Claude/Cookies-wal", b"cookie-wal");
    f.write("AppData/Roaming/Claude/Cookies-shm", b"cookie-shm");
    f.write("AppData/Roaming/Claude/DIPS", b"dips-db");
    f.write("AppData/Roaming/Claude/SharedStorage", b"ss-db");
    f.write("AppData/Roaming/Claude/SharedStorage-shm", b"ss-shm");
    f.write("AppData/Roaming/Claude/SharedStorage-journal", b"ss-journal");

    store.switch("empty", "Acct A", &p, &r).unwrap();

    // Cookies + sidecars + DIPS + SharedStorage* must ALL be purged even though lastKnownAccountUuid was None & Cookies existed.
    for gone in [
        "Cookies",
        "Cookies-wal",
        "Cookies-shm",
        "DIPS",
        "SharedStorage",
        "SharedStorage-shm",
        "SharedStorage-journal",
    ] {
        assert!(!desktop.join(gone).exists(), "{gone} should have been purged on switch");
    }
    // ant-did, claude_desktop_config.json, and UI preferences in config.json survive.
    assert_eq!(fs::read(desktop.join("ant-did")).unwrap(), b"device-id-keep");
    assert!(desktop.join("claude_desktop_config.json").is_file());
    let cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(desktop.join("config.json")).unwrap()).unwrap();
    assert_eq!(cfg["theme"], "dark");
    assert_eq!(cfg["windowSize"]["width"], 1200);
    assert!(cfg.get("oauth:tokenCache").is_none());
    assert!(cfg.get("dxt:allowlist:foreign-acct").is_none());
}

#[test]
fn effective_global_proxy_reads_baseline_including_direct_and_falls_back_to_live_home() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();

    // 1. Without proxy_baseline, effective_global_proxy reads live ~/.claude settings.
    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    f.login("acct-a", "org-a", "tok-a");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );
    store.save_current("Acct A", &p, &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct A")
        .unwrap();
    store.switch("empty", "Acct A", &p, &r).unwrap();
    f.login("acct-b", "org-b", "tok-b");
    store.save_current("Acct B", &p, &r).unwrap();
    let rec_b = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct B")
        .unwrap();

    // 2. Pin Acct A to :7901 and switch B -> A: live settings.json is :7901, but effective_global_proxy stays :7899!
    let mut relay_cfg = super::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:7901".into());
    super::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();
    store.switch(&rec_a.id, "Acct B", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7901")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 3. Direct baseline (no proxy before switching to :7901): effective_global_proxy returns None, NEVER :7901!
    store.switch(&rec_b.id, "Acct A", &p, &r).unwrap();
    f.write(".claude/settings.json", br#"{"env":{}}"#);
    store.switch(&rec_a.id, "Acct B", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7901")
    );
    assert_eq!(super::effective_global_proxy(&f.vault, &f.home), None);
}

#[test]
fn warming_promotion_aligns_browser_proxy_preserves_baseline_and_writes_slot_proxies_on_save() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();

    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    f.login("acct-old", "org-old", "tok-old");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    store.save_current("Old Acct", &p, &r).unwrap();
    let rec_old = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Old Acct")
        .unwrap();

    // Create a ProReady warming card bound to an isolated browser slot with socks5://127.0.0.1:7902.
    let card_id = super::new_id().unwrap();
    let card = super::warming::WarmingCardRecord {
        id: card_id.clone(),
        name: "Warming Pro".into(),
        email: Some("warming-pro@example.invalid".into()),
        note: None,
        stage: super::warming::WarmingStage::ProReady,
        created_ymd: "2026-10-29".into(),
        last_warmed_ymd: None,
        created_at: 1,
        updated_at: 1,
        registered_country: None,
        registered_timezone: None,
        last_probe_country: None,
        last_probe_timezone: None,
        last_probe_at: None,
        exit_baseline: None,
    };
    super::warming::write_cards(&f.vault, &[card]).unwrap();
    let (slot_w, _) = store.db.bind_warming(&card_id).unwrap();
    let slot_w_scope = f.root.join("browser/contexts").join(&slot_w);
    super::private::directory(&slot_w_scope).unwrap();
    let mut w_browser_cfg = crate::browser::config::Config::default();
    w_browser_cfg.proxy = "socks5://127.0.0.1:7902".into();
    crate::browser::config::save(&slot_w_scope, &w_browser_cfg).unwrap();

    // 1. Enter promotion ("empty"): settings.json aligns to :7902 while baseline stays :7899.
    store.db.prepare_warming_promotion(&card_id, &slot_w).unwrap();
    store.suppress_browser_draft = true;
    store.switch("empty", "Old Acct", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7902")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 2. Cancel promotion by switching back to Old Acct: settings.json restores global baseline :7899!
    store.suppress_browser_draft = false;
    store.switch(&rec_old.id, "Unused", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );
    assert!(super::warming::contains(&f.vault, &card_id).unwrap());

    // 3. Re-enter promotion, sign in, and save_current: slot_proxies[card_id] auto-populated with :7902!
    store.db.prepare_warming_promotion(&card_id, &slot_w).unwrap();
    store.suppress_browser_draft = true;
    store.switch("empty", "Old Acct", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7902")
    );
    f.login("acct-promoted", "org-promoted", "tok-promoted");
    store.save_current("Promoted Pro", &p, &r).unwrap();
    let relay_cfg = super::orchestrator::config::load_config(&f.root);
    assert_eq!(
        relay_cfg.slot_proxies.get(&card_id).map(String::as_str),
        Some("http://127.0.0.1:7902")
    );
    assert!(!super::warming::contains(&f.vault, &card_id).unwrap());

    // 4. Switching Promoted -> Old -> Promoted cleanly reverts to :7899 then reapplies :7902!
    store.suppress_browser_draft = false;
    store.switch(&rec_old.id, "Promoted Pro", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );
    store.switch(&card_id, "Old Acct", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7902")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );
}

#[test]
fn delete_cleans_smart_relay_entries_and_apply_active_slot_proxy_enforces_stop_and_baseline() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();

    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    f.login("acct-a", "org-a", "tok-a");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    store.save_current("Acct A", &p, &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct A")
        .unwrap();

    store.switch("empty", "Acct A", &p, &r).unwrap();
    f.login("acct-b", "org-b", "tok-b");
    store.save_current("Acct B", &p, &r).unwrap();
    let rec_b = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct B")
        .unwrap();

    store.switch(&rec_a.id, "Acct B", &p, &r).unwrap();

    // Seed smart_relay_v1.json with references to both rec_a and rec_b.
    let mut relay_cfg = super::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:7905".into());
    relay_cfg
        .slot_proxies
        .insert(rec_b.id.clone(), "http://127.0.0.1:7906".into());
    relay_cfg.excluded_account_ids = vec![rec_b.id.clone()];
    relay_cfg.cooldown_until_sec.insert(rec_b.id.clone(), 9_999_999_999);
    relay_cfg.sunk_order.insert(rec_b.id.clone(), 12);
    relay_cfg.rotation_tick.insert(rec_b.id.clone(), 4);
    relay_cfg.preferred_account_id = Some(rec_b.id.clone());
    relay_cfg.no_return_account_id = Some(rec_b.id.clone());
    relay_cfg.no_return_until_sec = 9_999_999_999;
    super::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();

    // 1. Delete rec_b -> removes all rec_b entries from smart_relay_v1.json while keeping rec_a intact.
    store.delete(&rec_b.id, &p, &r).unwrap();
    let after_del = super::orchestrator::config::load_config(&f.root);
    assert!(!after_del.slot_proxies.contains_key(&rec_b.id));
    assert_eq!(
        after_del.slot_proxies.get(&rec_a.id).map(String::as_str),
        Some("http://127.0.0.1:7905")
    );
    assert!(after_del.excluded_account_ids.is_empty());
    assert!(!after_del.cooldown_until_sec.contains_key(&rec_b.id));
    assert!(!after_del.sunk_order.contains_key(&rec_b.id));
    assert!(!after_del.rotation_tick.contains_key(&rec_b.id));
    assert_eq!(after_del.preferred_account_id, None);
    assert_eq!(after_del.no_return_account_id, None);
    assert_eq!(after_del.no_return_until_sec, 0);

    // 2. apply_active_slot_proxy refuses when running CLI check fails, without mutating settings.json.
    let err = store
        .apply_active_slot_proxy_with_stop_check(|_| Err("请先退出运行中的 Claude 进程。".into()))
        .unwrap_err();
    assert!(err.contains("退出"));
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 3. apply_active_slot_proxy applies :7905 and preserves :7899 baseline.
    assert!(store.apply_active_slot_proxy().unwrap());
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7905")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 4. Updating slot_proxies[rec_a] to :7907 and applying keeps original :7899 baseline!
    let mut cfg2 = super::orchestrator::config::load_config(&f.root);
    cfg2.slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:7907".into());
    super::orchestrator::config::save_config(&f.root, &cfg2).unwrap();
    assert!(store.apply_active_slot_proxy().unwrap());
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7907")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 5. Clearing slot_proxies[rec_a] and applying cleanly reverts to :7899 baseline.
    cfg2.slot_proxies.remove(&rec_a.id);
    super::orchestrator::config::save_config(&f.root, &cfg2).unwrap();
    assert!(store.apply_active_slot_proxy().unwrap());
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );
}

#[test]
fn warming_promotion_direct_switch_without_save_current_and_policy_settings_false_preserve_slot_proxy() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p_keep = Policy::default();
    let mut p_clear_settings = Policy::default();
    p_clear_settings.settings = false;

    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    f.login("acct-old2", "org-old2", "tok-old2");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    store.save_current("Old Acct 2", &p_keep, &r).unwrap();
    let rec_old = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Old Acct 2")
        .unwrap();

    // Create ProReady warming card bound to browser proxy :7904.
    let card_id = super::new_id().unwrap();
    let card = super::warming::WarmingCardRecord {
        id: card_id.clone(),
        name: "Warming Direct Switch".into(),
        email: Some("warming-direct@example.invalid".into()),
        note: None,
        stage: super::warming::WarmingStage::ProReady,
        created_ymd: "2026-10-29".into(),
        last_warmed_ymd: None,
        created_at: 1,
        updated_at: 1,
        registered_country: None,
        registered_timezone: None,
        last_probe_country: None,
        last_probe_timezone: None,
        last_probe_at: None,
        exit_baseline: None,
    };
    super::warming::write_cards(&f.vault, &[card]).unwrap();
    let (slot_w, _) = store.db.bind_warming(&card_id).unwrap();
    let slot_w_scope = f.root.join("browser/contexts").join(&slot_w);
    super::private::directory(&slot_w_scope).unwrap();
    let mut w_browser_cfg = crate::browser::config::Config::default();
    w_browser_cfg.proxy = "socks5://127.0.0.1:7904".into();
    crate::browser::config::save(&slot_w_scope, &w_browser_cfg).unwrap();

    // 1. Promote with policy.settings == false: still aligns settings.json to :7904 & preserves :7899 baseline.
    store.db.prepare_warming_promotion(&card_id, &slot_w).unwrap();
    store.suppress_browser_draft = true;
    store.switch("empty", "Old Acct 2", &p_clear_settings, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7904")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 2. Sign in and directly switch back to Old Acct 2 WITHOUT calling save_current first:
    //    finish_warming_promotion must auto-write slot_proxies[card_id] = :7904 AND restore :7899!
    f.login("acct-w-direct", "org-w-direct", "tok-w-direct");
    store.suppress_browser_draft = false;
    store.switch(&rec_old.id, "Promoted Direct", &p_keep, &r).unwrap();
    let relay_cfg = super::orchestrator::config::load_config(&f.root);
    assert_eq!(
        relay_cfg.slot_proxies.get(&card_id).map(String::as_str),
        Some("http://127.0.0.1:7904")
    );
    assert!(!super::warming::contains(&f.vault, &card_id).unwrap());
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );
}

#[test]
fn delete_current_restores_proxy_baseline_and_apply_active_rolls_back_baseline_on_error() {
    let f = Fixture::new();
    let r = Reporter::channel(None);
    let p = Policy::default();

    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    f.login("acct-del", "org-del", "tok-del");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    store.save_current("Acct Del", &p, &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct Del")
        .unwrap();

    let mut relay_cfg = super::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:7908".into());
    super::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();

    // 1. If settings.json fails alignment (corrupt JSON), apply_active_slot_proxy rolls back
    //    proxy_baseline so no orphaned baseline is left in SQLite.
    f.write(".claude/settings.json", b"{not-valid-json");
    assert!(store.apply_active_slot_proxy().is_err());
    assert!(
        store
            .db
            .get("proxy_baseline")
            .unwrap()
            .unwrap_or_default()
            .is_empty(),
        "failed apply_active_slot_proxy must roll back proxy_baseline"
    );

    // 2. Restore valid settings.json (:7899) -> apply_active_slot_proxy aligns to :7908 and saves :7899 baseline.
    f.write(
        ".claude/settings.json",
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    assert!(store.apply_active_slot_proxy().unwrap());
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7908")
    );
    assert_eq!(
        super::effective_global_proxy(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7899")
    );

    // 3. delete("current") must restore settings.json to :7899 AND clear proxy_baseline!
    store.delete("current", &p, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7899")
    );
    assert!(
        store
            .db
            .get("proxy_baseline")
            .unwrap()
            .unwrap_or_default()
            .is_empty(),
        "delete(\"current\") must clear stale proxy_baseline after restoring global settings"
    );
}

#[test]
fn p0_2_sync_active_settings_proxy_enforces_fast_path_no_settings_policy_and_strips_dotted_keys() {
    let f = Fixture::new();
    let r = Reporter::channel(None);

    // Seed settings.json with legacy top-level dotted proxy key & minimal NO_PROXY.
    f.write(
        ".claude/settings.json",
        br#"{"env.HTTP_PROXY":"http://127.0.0.1:7777","env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899","NO_PROXY":"localhost"}}"#,
    );
    f.login("acct-p02-a", "org-p02", "tok-a");
    let mut store = store::Store::open(&f.vault, &f.home).unwrap();
    let p_no_settings = Policy {
        settings: false,
        ..Policy::default()
    };
    store.save_current("Acct P02 A", &p_no_settings, &r).unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct P02 A")
        .unwrap();

    // Save second account B so we can switch A <-> B with policy.settings == false.
    store.switch("empty", "Acct P02 A", &p_no_settings, &r).unwrap();
    f.login("acct-p02-b", "org-p02", "tok-b");
    store.save_current("Acct P02 B", &p_no_settings, &r).unwrap();
    let rec_b = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Acct P02 B")
        .unwrap();

    // Assign distinct slot proxies: A -> :7901, B -> :7902.
    let mut relay_cfg = super::orchestrator::config::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(rec_a.id.clone(), "http://127.0.0.1:7901".into());
    relay_cfg
        .slot_proxies
        .insert(rec_b.id.clone(), "http://127.0.0.1:7902".into());
    super::orchestrator::config::save_config(&f.root, &relay_cfg).unwrap();

    // 1. Switch to A with policy.settings == false MUST STILL pin :7901, strip dotted env.HTTP_PROXY, and write full NO_PROXY!
    store.switch(&rec_a.id, "Acct P02 B", &p_no_settings, &r).unwrap();
    let doc_a: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert!(doc_a.get("env.HTTP_PROXY").is_none(), "dotted top-level proxy key must be stripped");
    let env_a = doc_a["env"].as_object().unwrap();
    for k in [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "GRPC_PROXY",
        "grpc_proxy",
    ] {
        assert_eq!(env_a[k].as_str(), Some("http://127.0.0.1:7901"), "key {k}");
    }
    assert!(env_a["NO_PROXY"].as_str().unwrap().contains("192.168.0.0/16"));
    assert!(env_a["no_proxy"].as_str().unwrap().contains("*.local"));

    // 2. Tamper settings.json back to stale :7899 and re-switch same-identity A -> fast path MUST re-sync to :7901!
    f.write(
        ".claude/settings.json",
        br#"{"env.HTTPS_PROXY":"http://127.0.0.1:7899","env":{"HTTPS_PROXY":"http://127.0.0.1:7899"}}"#,
    );
    store.switch(&rec_a.id, "Acct P02 A", &p_no_settings, &r).unwrap();
    let doc_fast: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude/settings.json")).unwrap()).unwrap();
    assert!(doc_fast.get("env.HTTPS_PROXY").is_none());
    assert_eq!(doc_fast["env"]["HTTPS_PROXY"].as_str(), Some("http://127.0.0.1:7901"));

    // 3. Switch A -> B with policy.settings == false MUST switch live proxy to :7902 (never reverting to :7899)!
    store.switch(&rec_b.id, "Acct P02 A", &p_no_settings, &r).unwrap();
    assert_eq!(
        super::orchestrator::config::read_claude_dir_http_proxy(&f.home.join(".claude")).as_deref(),
        Some("http://127.0.0.1:7902")
    );
    assert_eq!(
        super::resolve_active_cli_http_proxy_in(&f.vault, &f.home).as_deref(),
        Some("http://127.0.0.1:7902")
    );
}

#[test]
fn maintain_account_caches_scrubs_v2_1_354_foreign_uuids_and_client_data_slots() {
    let f = Fixture::new();
    let active_acct = "acct-active-354";
    let active_org = "org-active-354";
    let foreign_acct = "acct-foreign-354";
    let foreign_org = "org-foreign-354";

    f.write(
        ".claude.json",
        serde_json::to_string_pretty(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": active_acct,
                "organizationUuid": active_org,
                "emailAddress": "active@example.invalid"
            },
            "cachedGrowthBookFeatures": {"flag": true},
            "cachedGrowthBookFeaturesAt": 1797824525660u64,
            "cachedFeatureFlags": {"bot_protected_tengu_ethereal_honey": "all_shell"},
            "cachedFeatureFlagsAt": 1797910486294u64,
            "cachedExperimentData": {"tengu_demo": {"value": true}},
            "passesLastSeenRemaining": 3,
            "passesLastSeenByOrg": {
                active_org: {"limit": 3, "remaining": 2},
                foreign_org: {"limit": 3, "remaining": 0}
            },
            "privacyCheckupCache": {
                active_acct: {"orgUuid": active_org, "savedAt": 100},
                foreign_acct: {"orgUuid": foreign_org, "savedAt": 99}
            },
            "privacyCheckupShown": {
                active_acct: {"eventId": "evt-active"},
                foreign_acct: {"eventId": "evt-foreign"}
            },
            "autoCompactOffer": {
                active_acct: true,
                foreign_acct: true
            },
            "lowerAutoWindowAskedOf": [
                foreign_acct,
                active_acct,
                foreign_org,
                active_org,
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            ],
            "lowerAutoWindowAnsweredBy": [
                "7f3f15cd96d75ccec4814152d8c6666a38c75a13aeb5f32b91fcc561d3f94a6c",
                foreign_acct,
                active_acct
            ],
            "lowerAutoWindowTriedOn": [
                foreign_org,
                active_org
            ],
            "stopHoldSecondsByAccount": {
                active_acct: 5,
                foreign_acct: 12
            },
            "groveChoiceSeenAt": {
                active_acct: 1797824525660u64,
                foreign_acct: 1797824500000u64
            },
            "clientDataCacheSlots": {
                "bi1-active01": {"at": 1, "data": {}, "entrypoint": "cli", "model": "claude-opus-5-6", "org": active_org},
                "bi1-foreign1": {"at": 2, "data": {}, "entrypoint": "cli", "model": "claude-opus-5-5", "org": foreign_org}
            },
            "apiCreditLinkStatusCache": {
                active_org: {"linked": true},
                foreign_org: {"linked": false}
            },
            "modelAccessCache": [
                {"model": "claude-opus-5-6", "org": active_org},
                {"model": "claude-opus-5-5", "org": foreign_org}
            ]
        }))
        .unwrap()
        .as_bytes(),
    );

    crate::cleaner::identity::maintain_account_caches_report(&f.home).unwrap();
    let cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();

    assert!(cfg.get("cachedGrowthBookFeatures").is_none());
    assert!(cfg.get("cachedGrowthBookFeaturesAt").is_none());
    assert!(cfg.get("cachedFeatureFlags").is_none());
    assert!(cfg.get("cachedFeatureFlagsAt").is_none());
    // s13 invariant: client-level cachedExperimentData stays preserved
    assert_eq!(cfg["cachedExperimentData"]["tengu_demo"]["value"], true);

    assert!(cfg["passesLastSeenByOrg"].get(active_org).is_some());
    assert!(cfg["passesLastSeenByOrg"].get(foreign_org).is_none());
    assert!(cfg["privacyCheckupCache"].get(active_acct).is_some());
    assert!(cfg["privacyCheckupCache"].get(foreign_acct).is_none());
    assert!(cfg["privacyCheckupShown"].get(active_acct).is_some());
    assert!(cfg["privacyCheckupShown"].get(foreign_acct).is_none());
    assert!(cfg["autoCompactOffer"].get(active_acct).is_some());
    assert!(cfg["autoCompactOffer"].get(foreign_acct).is_none());
    assert!(cfg["groveChoiceSeenAt"].get(active_acct).is_some());
    assert!(cfg["groveChoiceSeenAt"].get(foreign_acct).is_none());
    assert_eq!(
        cfg["lowerAutoWindowAskedOf"],
        serde_json::json!([active_acct, active_org])
    );
    assert_eq!(
        cfg["lowerAutoWindowAnsweredBy"],
        serde_json::json!([active_acct])
    );
    assert_eq!(
        cfg["lowerAutoWindowTriedOn"],
        serde_json::json!([active_org])
    );
    assert!(cfg["stopHoldSecondsByAccount"].get(active_acct).is_some());
    assert!(cfg["stopHoldSecondsByAccount"].get(foreign_acct).is_none());
    assert!(cfg["clientDataCacheSlots"].get("bi1-active01").is_some());
    assert!(cfg["clientDataCacheSlots"].get("bi1-foreign1").is_none());
    assert!(cfg["apiCreditLinkStatusCache"].get(active_org).is_some());
    assert!(cfg["apiCreditLinkStatusCache"].get(foreign_org).is_none());
    assert_eq!(cfg["modelAccessCache"].as_array().unwrap().len(), 1);
    assert_eq!(cfg["modelAccessCache"][0]["org"], active_org);

    // Signed-out / empty cleanup removes all 9 new keys completely
    let mut signed_out = cfg.as_object().unwrap().clone();
    signed_out.remove("oauthAccount");
    signed_out.insert("autoDefaultNoticeOnAccount".into(), serde_json::json!(true));
    signed_out.insert("savedModelSuccessorShown".into(), serde_json::json!(true));
    f.write(".claude.json", &serde_json::to_vec(&signed_out).unwrap());
    crate::cleaner::identity::maintain_account_caches_report(&f.home).unwrap();
    let empty_cfg: serde_json::Value =
        serde_json::from_slice(&fs::read(f.home.join(".claude.json")).unwrap()).unwrap();
    for key in [
        "passesLastSeenByOrg",
        "passesLastSeenRemaining",
        "privacyCheckupCache",
        "privacyCheckupShown",
        "autoCompactOffer",
        "lowerAutoWindowAskedOf",
        "lowerAutoWindowAnsweredBy",
        "lowerAutoWindowTriedOn",
        "stopHoldSecondsByAccount",
        "groveChoiceSeenAt",
        "autoDefaultNoticeOnAccount",
        "savedModelSuccessorShown",
        "apiCreditLinkStatusCache",
        "clientDataCacheSlots",
    ] {
        assert!(empty_cfg.get(key).is_none(), "signed-out cleanup must remove {key}");
    }
}

