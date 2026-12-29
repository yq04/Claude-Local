// [INPUT]: 身份保险库与临时文件系统样本。
// [OUTPUT]: SQLite 策略持久化、完整认证归档、封禁归档侧车（CLI 切入硬阻断/备份往返/历史 Token 与请求日志 100% 保留及 `banned` 标记/删卡孤儿清理）、原始历史恢复、未保存身份切换失败无残留自动回滚、一键干净恢复（recover_clean）与显式命名恢复检查点（recover）及局部完成计数/回滚事件回归，不读取真实 Claude 凭据。
// [POS]: 身份管理的离线验证入口；平台真实登入需用户验收。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::*;
#[cfg(windows)]
use dunce::canonicalize;
#[cfg(not(windows))]
use std::fs::canonicalize;
fn fixture_write(path: impl AsRef<std::path::Path>, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    private::write(path.as_ref(), bytes.as_ref())?;
    assert_eq!(
        canonicalize(path.as_ref()).unwrap(),
        path.as_ref(),
        "fixture must use canonical paths"
    );
    Ok(())
}
#[test]
fn operation_progress_tracks_completed_sources_and_explicit_rollback() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-progress-{}", new_id().unwrap()));
    let home = folder.join("home");
    private::directory(&home.join(".claude/cache")).unwrap();
    fixture_write(home.join(".claude/cache/entry"), "fixture").unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"fixture-account"}}"#,
    )
    .unwrap();
    let raw_session = br#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"foreign-org"}}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"preserve","signature":"foreign-signature"}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"dangling"}]}}"#;
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    fixture_write(
        home.join(".claude/projects/demo/sess-rollback.jsonl"),
        raw_session,
    )
    .unwrap();
    let mut store = store::Store::open(&folder.join("vault"), &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "Fixture", &Policy::default(), &reporter)
        .unwrap();
    let events = reporter
        .events()
        .into_iter()
        .map(|event| serde_json::to_value(event).unwrap())
        .collect::<Vec<_>>();
    let position = |stage: &str, status: &str| {
        events
            .iter()
            .position(|event| event["stage"] == stage && event["status"] == status)
            .unwrap()
    };
    assert!(position("compress", "running") < position("compress", "ok"));
    assert!(position("compress", "ok") < position("verify_archive", "running"));
    assert!(position("verify_archive", "running") < position("verify_archive", "ok"));
    assert!(position("verify_archive", "ok") < position("clear", "running"));
    assert!(position("clear", "ok") < position("commit", "ok"));
    assert!(position("commit", "ok") < position("verify", "ok"));
    let completed = events
        .iter()
        .find(|event| event["stage"] == "archive" && event["status"] == "ok")
        .unwrap();
    let total = completed["total"].as_u64().unwrap();
    assert!(total >= 2);
    assert_eq!(completed["current"].as_u64(), Some(total));
    let archived = events
        .iter()
        .filter(|event| {
            event["stage"] == "archive"
                && event["status"] == "running"
                && event["current"].as_u64().unwrap_or(0) > 0
        })
        .map(|event| event["current"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(archived, (1..=total).collect::<Vec<_>>());
    let target = store
        .records()
        .into_iter()
        .find(|record| !record.empty)
        .unwrap()
        .id;
    store.fail_after_clear = true;
    let failed = Reporter::channel(None);
    assert!(store
        .switch(&target, "Empty", &Policy::default(), &failed)
        .is_err());
    let events = failed.events();
    assert!(events
        .iter()
        .any(|event| event.stage() == "rollback" && event.status() == "running"));
    assert!(events
        .iter()
        .any(|event| event.stage() == "rollback" && event.status() == "ok"));
    assert!(!events
        .iter()
        .any(|event| event.stage() == "verify" && event.status() == "ok"));
    assert_eq!(
        std::fs::read(home.join(".claude/projects/demo/sess-rollback.jsonl")).unwrap(),
        raw_session
    );
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn database_metadata_and_recovery_are_transactional() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let mut db = database::Database::open(&folder).unwrap();
    let record = database::Record {
        id: new_id().unwrap(),
        name: "工作".into(),
        archive: "fixture.baga".into(),
        saved_at: 1,
        bytes: 22,
        policy: Policy::default(),
        empty: false,
        account_key: None,
    };
    db.pending(&record, "empty").unwrap();
    assert_eq!(db.get("recovery").unwrap(), Some(record.id.clone()));
    let list = db.records().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].policy.skills);
    assert!(list[0].policy.history);
    db.complete("empty").unwrap();
    assert_eq!(db.get("active").unwrap().as_deref(), Some("empty"));
    assert!(db.get("active_since").unwrap().is_some());
    assert!(db.get("recovery").unwrap().is_none());
    drop(db);
    std::fs::remove_dir_all(folder).unwrap();
}
#[test]
fn empty_identity_and_saved_identity_preserve_user_choices() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home).unwrap();
    private::directory(&home.join(".claude/skills/personal")).unwrap();
    fixture_write(home.join(".claude/skills/personal/SKILL.md"), "keep").unwrap();
    fixture_write(home.join(".claude.json"),r#"{"oauthAccount":{"emailAddress":"fixture@example.invalid"},"mcpServers":{"private":"keep"},"projects":{"mine":true}}"#).unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"disposable fixture credential"}}"#,
    )
    .unwrap();
    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "个人", &Policy::default(), &reporter)
        .unwrap();
    assert!(serde_json::from_slice::<serde_json::Value>(
        &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
    )
    .unwrap()
    .get("claudeAiOauth")
    .is_none());
    assert!(home.join(".claude/skills/personal/SKILL.md").exists());
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude.json")).unwrap()).unwrap();
    assert!(value.get("oauthAccount").is_none());
    assert!(value.get("mcpServers").is_some());
    let records = store.records();
    let original = records.iter().find(|r| !r.empty).unwrap();
    let id = original.id.clone();
    let bytes = std::fs::read(vault.join(&original.archive)).unwrap();
    assert!(!bytes.windows(10).any(|s| s == b"disposable"));
    store
        .switch(&id, "空身份", &Policy::default(), &reporter)
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
        )
        .unwrap()["claudeAiOauth"]["accessToken"],
        "disposable fixture credential"
    );
    let mut choice = Policy::default();
    choice.skills = false;
    store
        .switch("empty", "包含技能", &choice, &reporter)
        .unwrap();
    assert!(!home.join(".claude/skills").exists());
    let with_skills = store.records().into_iter().find(|r| r.id == id).unwrap();
    store
        .switch(&with_skills.id, "空身份", &choice, &reporter)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(home.join(".claude/skills/personal/SKILL.md")).unwrap(),
        "keep"
    );
    store.fail_after_clear = true;
    assert!(store
        .switch("empty", "故障样本", &choice, &reporter)
        .is_err());
    assert!(home.join(".claude/.credentials.json").exists());
    assert!(home.join(".claude/skills/personal/SKILL.md").exists());
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn interrupted_switch_can_recover_and_preserves_pre_recovery_state() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"original fixture"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude.json"),
        serde_json::to_vec(&serde_json::json!({
            "oauthAccount": {
                "accountUuid": "fixture-account",
                "organizationUuid": "fixture-org"
            },
            "s1mAccessCache": {
                "fixture-org": {"eligible": true},
                "foreign-org": {"eligible": false}
            },
            "projects": {
                "D:/fixture": {
                    "lastSessionId": "sess-recovery",
                    "lastCost": 3.5,
                    "lastModelUsage": {"fixture-model": {"costUSD": 3.5}}
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let raw_session = br#"{"type":"attachment","attachment":{"type":"credential_org","organizationUuid":"foreign-org"}}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"preserve","signature":"foreign-signature"}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"dangling"}]}}"#;
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    fixture_write(
        home.join(".claude/projects/demo/sess-recovery.jsonl"),
        raw_session,
    )
    .unwrap();
    let mut store = store::Store::open(&folder.join("vault"), &home).unwrap();
    let reporter = Reporter::channel(None);
    let mut policy = Policy::default();
    policy.history = false;
    let (saved, stage) = store.save("原身份", &policy, &reporter).unwrap();
    store.db.pending(&saved, "empty").unwrap();
    store
        .clear(&store::Store::selected(&stage, &policy), &reporter, "clear")
        .unwrap();
    fixture_write(
        home.join(".claude/history.jsonl"),
        "new work after interruption",
    )
    .unwrap();
    store.recover("恢复前状态", &reporter).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
        )
        .unwrap()["claudeAiOauth"]["accessToken"],
        "original fixture"
    );
    assert!(store.records().iter().any(|r| r.name == "恢复前状态"));
    assert!(store.db.get("recovery").unwrap().is_none());
    assert_eq!(
        std::fs::read(home.join(".claude/projects/demo/sess-recovery.jsonl")).unwrap(),
        raw_session
    );
    let recovered_config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude.json")).unwrap()).unwrap();
    assert!(recovered_config["s1mAccessCache"]
        .get("fixture-org")
        .is_some());
    assert!(recovered_config["s1mAccessCache"]
        .get("foreign-org")
        .is_none());
    assert_eq!(
        recovered_config["projects"]["D:/fixture"]["lastSessionId"],
        "sess-recovery"
    );
    assert_eq!(recovered_config["projects"]["D:/fixture"]["lastCost"], 3.5);
    assert!(recovered_config["projects"]["D:/fixture"]
        .get("lastModelUsage")
        .is_some());
    drop(stage);
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn damaged_saved_archive_never_changes_live_identity() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"first"}}"#,
    )
    .unwrap();
    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "first", &Policy::default(), &reporter)
        .unwrap();
    let original = store.records().into_iter().find(|r| !r.empty).unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"second"}}"#,
    )
    .unwrap();
    let path = vault.join(&original.archive);
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fixture_write(path, bytes).unwrap();
    assert!(store
        .switch(&original.id, "second", &Policy::default(), &reporter)
        .is_err());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
        )
        .unwrap()["claudeAiOauth"]["accessToken"],
        "second"
    );
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(unix)]
#[test]
fn selected_symlink_is_refused_without_changing_source() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(folder.join("outside"), "keep").unwrap();
    std::os::unix::fs::symlink(
        folder.join("outside"),
        home.join(".claude/.credentials.json"),
    )
    .unwrap();
    let mut store = store::Store::open(&folder.join("vault"), &home).unwrap();
    assert!(store
        .switch(
            "empty",
            "fixture",
            &Policy::default(),
            &Reporter::channel(None)
        )
        .is_err());
    assert_eq!(
        std::fs::read_to_string(folder.join("outside")).unwrap(),
        "keep"
    );
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn direct_delete_respects_kept_data_and_removes_only_selected_archive() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude/skills/private")).unwrap();
    fixture_write(
        home.join(".claude/skills/private/SKILL.md"),
        "personal asset",
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"fixture"},"mcpOAuth":"shared"}"#,
    )
    .unwrap();
    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "saved", &Policy::default(), &reporter)
        .unwrap();
    let saved = store.records().into_iter().find(|r| !r.empty).unwrap();
    store
        .switch(&saved.id, "empty", &Policy::default(), &reporter)
        .unwrap();
    let count = store.records().len();
    store
        .delete("current", &Policy::default(), &reporter)
        .unwrap();
    assert_eq!(count, store.records().len());
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude/.credentials.json")).unwrap())
            .unwrap();
    assert!(value.get("claudeAiOauth").is_none());
    assert_eq!(value["mcpOAuth"], "shared");
    assert!(home.join(".claude/skills/private/SKILL.md").exists());
    store
        .delete(&saved.id, &Policy::default(), &reporter)
        .unwrap();
    assert!(!vault.join(&saved.archive).exists());
    assert!(!store.records().iter().any(|r| r.id == saved.id));
    assert_eq!(
        std::fs::read_to_string(home.join(".claude/skills/private/SKILL.md")).unwrap(),
        "personal asset"
    );
    assert!(store
        .delete(&saved.id, &Policy::default(), &reporter)
        .is_err());
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn restoring_full_settings_preserves_newer_shared_settings_when_requested() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"id":"first"},"theme":"old","mcpServers":{"private":"old"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/settings.json"),
        r#"{"theme":"old","env":{"ANTHROPIC_API_KEY":"first"}}"#,
    )
    .unwrap();
    let mut store = store::Store::open(&folder.join("vault"), &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "all", &Policy::all(), &reporter)
        .unwrap();
    let saved = store.records().into_iter().find(|r| !r.empty).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"theme":"latest","mcpServers":{"private":"latest"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/settings.json"),
        r#"{"theme":"latest","env":{"OTHER":"keep"}}"#,
    )
    .unwrap();
    store
        .switch(&saved.id, "shared", &Policy::default(), &reporter)
        .unwrap();
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(value["oauthAccount"]["id"], "first");
    assert_eq!(value["theme"], "latest");
    assert_eq!(value["mcpServers"]["private"], "latest");
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude/settings.json")).unwrap())
            .unwrap();
    assert_eq!(settings["theme"], "latest");
    assert_eq!(settings["env"]["OTHER"], "keep");
    assert_eq!(settings["env"]["ANTHROPIC_API_KEY"], "first");
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn missing_master_key_never_replaces_a_retired_registered_archive() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"fixture"}}"#,
    )
    .unwrap();
    let mut store = store::Store::open(&vault, &home).unwrap();
    store
        .switch(
            "empty",
            "saved",
            &Policy::default(),
            &Reporter::channel(None),
        )
        .unwrap();
    let saved = store.records().into_iter().find(|r| !r.empty).unwrap();
    drop(store);
    let retired = vault.join(format!(".trash-{}", saved.id));
    std::fs::rename(vault.join(saved.archive), &retired).unwrap();
    std::fs::remove_file(vault.join("key.bin")).unwrap();
    assert!(store::Store::open(&vault, &home).is_err());
    assert!(!vault.join("key.bin").exists());
    assert!(retired.exists());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn master_key_length_boundaries_preserve_existing_key_bytes() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-key-boundary-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home).unwrap();
    private::directory(&vault).unwrap();
    let key_path = vault.join("key.bin");
    for length in [31, 32, 33] {
        let synthetic_key = vec![0xa5; length];
        private::write(&key_path, &synthetic_key).unwrap();
        let opened = store::Store::open(&vault, &home);
        assert_eq!(opened.is_ok(), length == 32);
        drop(opened);
        assert_eq!(std::fs::read(&key_path).unwrap(), synthetic_key);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn standard_fs_written_files_are_accepted_by_profile_catalog_and_switch() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-identity-test-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    std::fs::create_dir_all(home.join(".claude/projects/demo")).unwrap();
    std::fs::write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"std-fs-user","organizationUuid":"std-org","emailAddress":"stdfs@example.invalid","displayName":"StdFsUser"},"mcpServers":{"keep":{}}}"#,
    )
    .unwrap();
    std::fs::write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"std-fs-token"}}"#,
    )
    .unwrap();
    std::fs::write(
        home.join(".claude/history.jsonl"),
        "{\"display\":\"hello\"}\n",
    )
    .unwrap();
    std::fs::write(
        home.join(".claude/projects/demo/session.jsonl"),
        "{\"session\":1}\n",
    )
    .unwrap();

    let current = profile::read(&home);
    assert!(current.present);
    assert!(!current.unavailable);
    assert_eq!(current.display_name.as_deref(), Some("StdFsUser"));
    assert_eq!(current.email.as_deref(), Some("stdfs@example.invalid"));

    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "默认写入身份", &Policy::default(), &reporter)
        .unwrap();
    let saved = store.records().into_iter().find(|r| !r.empty).unwrap();
    assert_eq!(saved.name, "默认写入身份");
    assert!(catalog::current_id(&vault, &home, &store.db)
        .unwrap()
        .is_none());

    store
        .switch(&saved.id, "空身份", &Policy::default(), &reporter)
        .unwrap();
    assert_eq!(
        catalog::current_id(&vault, &home, &store.db)
            .unwrap()
            .as_deref(),
        Some(saved.id.as_str())
    );
    let restored = profile::read(&home);
    assert!(restored.present);
    assert!(!restored.unavailable);
    assert_eq!(restored.display_name.as_deref(), Some("StdFsUser"));
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn switching_from_unauthenticated_workspace_with_cache_or_projects_never_creates_blank_identity_card() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-empty-switch-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    private::directory(&home.join(".claude/cache")).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"first-user","emailAddress":"first@example.invalid","displayName":"First"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"first-token"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/projects/demo/session.jsonl"),
        "{\"session\":1}\n",
    )
    .unwrap();
    fixture_write(home.join(".claude/cache/entry"), "cached").unwrap();

    let mut policy = Policy::default();
    policy.projects = false;
    policy.history = false;
    policy.cache = false;

    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    // 1. Switch to empty ("新身份"): saves "First"
    store.switch("empty", "First", &policy, &reporter).unwrap();
    assert_eq!(store.records().into_iter().filter(|r| !r.empty).count(), 1);
    assert!(!profile::read(&home).present);

    // 2. While workspace is already empty (unauthenticated), residual cache/projects appear
    //    and the user triggers warming promotion / switch("empty") again.
    private::directory(&home.join(".claude/projects/residual")).unwrap();
    private::directory(&home.join(".claude/cache")).unwrap();
    fixture_write(
        home.join(".claude/projects/residual/turn.jsonl"),
        "{\"turn\":1}\n",
    )
    .unwrap();
    fixture_write(home.join(".claude/cache/residual"), "residual-cache").unwrap();

    store
        .switch("empty", "当前身份", &policy, &reporter)
        .unwrap();
    let visible = store
        .records()
        .into_iter()
        .filter(|r| !r.empty)
        .collect::<Vec<_>>();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "First");
    assert!(!visible.iter().any(|r| r.name == "当前身份"));

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn unsaved_current_switch_failure_rolls_back_cleanly_without_spawning_transient_card() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-clean-rollback-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    private::directory(&home.join(".claude/cache")).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"saved-target-uuid","organizationUuid":"org-target","emailAddress":"target@example.invalid","displayName":"Saved Target"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"target-token"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    store
        .switch("empty", "Saved Target", &Policy::default(), &reporter)
        .unwrap();
    let target_id = store.records().into_iter().find(|r| !r.empty).unwrap().id;
    let count_bagas = || {
        std::fs::read_dir(&vault)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "baga"))
            .count()
    };
    assert_eq!(count_bagas(), 1);

    // Log into a brand-new unsaved "current" account in the live workspace.
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"unsaved-live-uuid","organizationUuid":"org-live","emailAddress":"unsaved@example.invalid","displayName":"Unsaved Live"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"unsaved-live-token"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/projects/demo/live.jsonl"),
        "{\"live\":1}\n",
    )
    .unwrap();
    private::directory(&home.join(".claude/cache")).unwrap();
    fixture_write(home.join(".claude/cache/live-cache"), "live-cache-entry").unwrap();

    // 1. Pre-clear abort (!mutated) must remove the pending transient card & archive completely.
    store.fail_before_clear = true;
    assert!(store
        .switch(&target_id, "当前身份", &Policy::default(), &reporter)
        .is_err());
    store.fail_before_clear = false;
    assert!(store.db.get("recovery").unwrap().is_none());
    assert!(store.db.get("recovery_transient").unwrap().is_none());
    assert_eq!(store.records().len(), 1);
    assert_eq!(store.records()[0].id, target_id);
    assert_eq!(count_bagas(), 1);
    assert_eq!(
        profile::read(&home).email.as_deref(),
        Some("unsaved@example.invalid")
    );

    // 2. Post-clear failure (mutated == true) must restore the unsaved live account AND purge the transient card & archive.
    store.fail_after_clear = true;
    let err = store
        .switch(&target_id, "当前身份", &Policy::default(), &reporter)
        .unwrap_err();
    store.fail_after_clear = false;
    assert!(err.contains("已恢复切换前的身份。"));
    assert!(store.db.get("recovery").unwrap().is_none());
    assert!(store.db.get("recovery_transient").unwrap().is_none());
    assert_eq!(store.records().len(), 1);
    assert_eq!(store.records()[0].id, target_id);
    assert!(!store.records().iter().any(|r| r.name == "当前身份"));
    assert_eq!(count_bagas(), 1);
    assert_eq!(
        profile::read(&home).email.as_deref(),
        Some("unsaved@example.invalid")
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
        )
        .unwrap()["claudeAiOauth"]["accessToken"],
        "unsaved-live-token"
    );
    assert_eq!(
        std::fs::read_to_string(home.join(".claude/projects/demo/live.jsonl")).unwrap(),
        "{\"live\":1}\n"
    );

    // 3. Subsequent normal switch succeeds cleanly on the first try without manual cleanup.
    store
        .switch(&target_id, "Unsaved Live", &Policy::default(), &reporter)
        .unwrap();
    assert_eq!(
        profile::read(&home).email.as_deref(),
        Some("target@example.invalid")
    );
    assert_eq!(store.records().len(), 2);

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn recover_clean_restores_interrupted_switch_without_spawning_checkpoint_card_and_rescues_distinct_login()
{
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-recover-clean-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"target-b-uuid","organizationUuid":"org-b","emailAddress":"b@example.invalid","displayName":"Target B"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"token-b"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    let reporter = Reporter::channel(None);
    let mut policy = Policy::default();
    policy.history = false;
    store.switch("empty", "Target B", &policy, &reporter).unwrap();
    let b_id = store.records()[0].id.clone();

    // Sub-case 1: Crash mid-switch from an unsaved "current" login, with residual kept settings/files.
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"unsaved-a-uuid","organizationUuid":"org-a","emailAddress":"a@example.invalid","displayName":"Unsaved A"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"token-a"}}"#,
    )
    .unwrap();
    fixture_write(home.join(".claude/settings.json"), r#"{"theme":"dark"}"#).unwrap();

    let (transient_record, stage) = store.save("当前身份", &policy, &reporter).unwrap();
    store.db.pending(&transient_record, &b_id).unwrap();
    assert_eq!(
        store.db.get("recovery_transient").unwrap().as_deref(),
        Some("1")
    );
    store
        .clear(&store::Store::selected(&stage, &policy), &reporter, "clear")
        .unwrap();
    drop(stage);
    drop(store);

    let mut store = store::Store::open(&vault, &home).unwrap();
    assert!(store.db.get("recovery").unwrap().is_some());
    store.recover_clean(&reporter).unwrap();
    assert!(store.db.get("recovery").unwrap().is_none());
    assert!(store.db.get("recovery_transient").unwrap().is_none());
    assert_eq!(store.db.get("active").unwrap().as_deref(), Some("current"));
    assert_eq!(store.records().len(), 1);
    assert_eq!(store.records()[0].id, b_id);
    assert!(!store
        .records()
        .iter()
        .any(|r| r.name == "当前身份" || r.name == "恢复前状态"));
    assert_eq!(
        profile::read(&home).email.as_deref(),
        Some("a@example.invalid")
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(home.join(".claude/.credentials.json")).unwrap()
        )
        .unwrap()["claudeAiOauth"]["accessToken"],
        "token-a"
    );

    // Sub-case 2: Crash mid-switch from a saved card, followed by a genuine 3rd account login before recovery.
    store.save_current("Saved A", &policy, &reporter).unwrap();
    let a_record = store
        .records()
        .into_iter()
        .find(|r| r.name == "Saved A")
        .unwrap();
    let (updated_a, stage_a) = store.save("Saved A", &policy, &reporter).unwrap();
    store.db.pending(&updated_a, &b_id).unwrap();
    assert!(store.db.get("recovery_transient").unwrap().is_none());
    store
        .clear(
            &store::Store::selected(&stage_a, &policy),
            &reporter,
            "clear",
        )
        .unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"third-c-uuid","organizationUuid":"org-c","emailAddress":"c@example.invalid","displayName":"Third C"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"token-c"}}"#,
    )
    .unwrap();
    drop(stage_a);
    store.recover_clean(&reporter).unwrap();
    assert!(store.db.get("recovery").unwrap().is_none());
    assert_eq!(
        store.db.get("active").unwrap().as_deref(),
        Some(a_record.id.as_str())
    );
    assert_eq!(
        profile::read(&home).email.as_deref(),
        Some("a@example.invalid")
    );
    assert_eq!(store.records().len(), 3);
    assert!(store.records().iter().any(|r| r.name == "恢复前状态"));

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn stream_verify_cleanroom_verify_stage_and_rollback_device_id() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-stream-cleanroom-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home.join(".claude")).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"acct-one","organizationUuid":"org-one","emailAddress":"one@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-one","refreshToken":"ref-one"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    let r_save = Reporter::channel(None);
    store
        .save_current("Account One", &Policy::default(), &r_save)
        .unwrap();
    let rec_one = store
        .records()
        .into_iter()
        .find(|r| r.name == "Account One")
        .unwrap();

    // Happy-path save_verified leaves ZERO `.stage-*` directories behind in vault.
    let leftover_stages: Vec<_> = std::fs::read_dir(&vault)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".stage-"))
        .collect();
    assert!(
        leftover_stages.is_empty(),
        "verify_archive_stream must not extract .stage-* directories on happy path"
    );

    // Direct verify_archive_stream rejects truncated archive without creating .stage-* dirs.
    let bad_name = format!("{}.baga", new_id().unwrap());
    let bad_path = vault.join(&bad_name);
    let mut bad_bytes = std::fs::read(vault.join(&rec_one.archive)).unwrap();
    bad_bytes.truncate(bad_bytes.len().saturating_sub(8));
    private::write(&bad_path, &bad_bytes).unwrap();
    let mut bad_rec = rec_one.clone();
    bad_rec.archive = bad_name;
    assert!(store
        .verify_archive_stream(&bad_rec, crate::identities::archive_limits::Limits::default())
        .is_err());
    let _ = std::fs::remove_file(&bad_path);
    assert!(std::fs::read_dir(&vault)
        .unwrap()
        .flatten()
        .all(|e| !e.file_name().to_string_lossy().starts_with(".stage-")));

    // Prepare Account Two and switch to Account One.
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"acct-two","organizationUuid":"org-two","emailAddress":"two@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-two","refreshToken":"ref-two"}}"#,
    )
    .unwrap();

    let r_switch = Reporter::channel(None);
    store
        .switch(&rec_one.id, "Account Two", &Policy::default(), &r_switch)
        .unwrap();
    let events: Vec<_> = r_switch
        .events()
        .into_iter()
        .map(|e| serde_json::to_value(e).unwrap())
        .collect();
    let validate_count = events.iter().filter(|e| e["stage"] == "validate").count();
    assert!(
        validate_count <= 4,
        "validate stage should not spam per-source lines, saw {validate_count}"
    );
    assert!(events
        .iter()
        .any(|e| e["stage"] == "archive" && e["message"] == "已暂存 .claude.json。"));
    assert!(events
        .iter()
        .any(|e| e["stage"] == "cleanroom" && e["status"] == "ok"));
    assert!(events
        .iter()
        .any(|e| e["stage"] == "verify" && e["status"] == "ok"));
    #[cfg(not(target_os = "macos"))]
    assert!(
        !events.iter().any(|e| e["stage"] == "credentials"),
        "Windows switch with empty keychain items must skip no-op credentials progress"
    );

    // Rollback after clear restores isolated device identity onto the outgoing account.
    let rec_two = store
        .records()
        .into_iter()
        .find(|r| r.name == "Account Two")
        .unwrap();
    store.fail_after_clear = true;
    assert!(store
        .switch(&rec_two.id, "Account One", &Policy::default(), &Reporter::channel(None))
        .is_err());
    store.fail_after_clear = false;
    let rolled_back_cj: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(
        rolled_back_cj["userID"].as_str(),
        Some(orchestrator::derive_slot_user_id(&store.key, &rec_one.id).as_str())
    );
    assert_eq!(
        rolled_back_cj["machineID"].as_str(),
        Some(orchestrator::derive_slot_machine_id(&store.key, &rec_one.id).as_str())
    );

    // Store::recover() also re-stamps isolated device identity on the recovered record.
    let (ckpt, stage_one) = store
        .save("Account One", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    store.db.pending(&ckpt, &rec_two.id).unwrap();
    drop(stage_one);
    store
        .recover("Account One", &Reporter::channel(None))
        .unwrap();
    let recovered_cj: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(
        recovered_cj["userID"].as_str(),
        Some(orchestrator::derive_slot_user_id(&store.key, &rec_one.id).as_str())
    );
    assert_eq!(
        recovered_cj["machineID"].as_str(),
        Some(orchestrator::derive_slot_machine_id(&store.key, &rec_one.id).as_str())
    );

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn database_acl_cache_and_archive_stream_ram_cap_enforced() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-acl-cap-{}", new_id().unwrap()));
    let home = folder.join("home");
    let vault = folder.join("vault");
    private::directory(&home).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"acct-cap"}}"#,
    )
    .unwrap();
    let store = store::Store::open(&vault, &home).unwrap();
    let (record, stage) = store
        .save("CapTest", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    drop(stage);

    // Re-opening existing protected DB succeeds cleanly via DB_PROTECTED cache.
    let db2 = database::Database::open(&vault).unwrap();
    assert_eq!(db2.records().unwrap().len(), 0);
    drop(db2);

    // verify_archive_stream enforces Limits::config_bytes / RAM cap without panicking.
    let mut tight_limits = archive_limits::Limits::default();
    tight_limits.config_bytes = 4;
    let err = store
        .verify_archive_stream(&record, tight_limits)
        .err()
        .unwrap();
    assert_eq!(err, archive_limits::ERROR);

    assert!(store
        .verify_archive_stream(&record, archive_limits::Limits::default())
        .is_ok());

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}


#[test]
fn store_switch_strict_isolation_blocks_commit_and_rolls_back_before_completion() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-strict-iso-{}", new_id().unwrap()));
    let app_dir = folder.join("app");
    let home = folder.join("home");
    let vault = app_dir.join("identity-vault");
    private::directory(&home.join(".claude")).unwrap();

    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"acct-1"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-1"}}"#,
    )
    .unwrap();
    fixture_write(home.join(".claude/settings.json"), r#"{"env":{}}"#).unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    let r = Reporter::channel(None);
    let p = Policy::default();
    store.save_current("One", &p, &r).unwrap();
    let rec_one = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "One")
        .unwrap();

    // Create Account Two cleanly, then force a slotProxies alignment failure during switch to Two.
    store.switch("empty", "One", &p, &r).unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"acct-2"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-2"}}"#,
    )
    .unwrap();
    store.save_current("Two", &p, &r).unwrap();
    let rec_two = store
        .records()
        .into_iter()
        .find(|rec| rec.name == "Two")
        .unwrap();

    // Switch back to One cleanly first.
    store.switch(&rec_one.id, "Two", &p, &r).unwrap();
    assert_eq!(store.db.get("active").unwrap().as_deref(), Some(rec_one.id.as_str()));

    // Induce an expected_key vs live_key mismatch on Two so pre-commit verify_switch_isolation fails cleanly.
    store
        .db
        .connection
        .execute(
            "UPDATE identities SET account_key='mismatched-hmac-key' WHERE id=?1",
            [&rec_two.id],
        )
        .unwrap();

    // Switching to Two under default strict isolation must fail BEFORE complete_with_pending and roll back to One.
    let err = store.switch(&rec_two.id, "One", &p, &r).unwrap_err();
    assert!(
        err.contains("身份键") || err.contains("已恢复"),
        "unexpected switch err: {err}"
    );
    assert_eq!(store.db.get("active").unwrap().as_deref(), Some(rec_one.id.as_str()));
    assert!(store.db.get("recovery").unwrap().is_none());

    // When strictSlotIsolation=false, switching falls back to warning and succeeds.
    fixture_write(
        app_dir.join("smart_relay_v1.json"),
        br#"{"strictSlotIsolation":false}"#,
    )
    .unwrap();
    store.switch(&rec_two.id, "One", &p, &r).unwrap();
    assert_eq!(store.db.get("active").unwrap().as_deref(), Some(rec_two.id.as_str()));

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn r1_compatibility_invariants_bagaid01_baga_sqlite_v3_hmac_ccbaga_roundtrip() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-r1-compat-{}", new_id().unwrap()));
    let app_dir = folder.join("app");
    let restore_root = folder.join("restore");
    let home = folder.join("home");
    let vault = app_dir.join("identity-vault");
    private::directory(&home.join(".claude")).unwrap();
    private::directory(&restore_root).unwrap();

    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"r1-acct-uuid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-r1"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    store
        .save_current("R1Card", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let record = store
        .records()
        .into_iter()
        .find(|r| r.name == "R1Card")
        .unwrap();

    // 1) BAGAID01 archive header invariant.
    let archive_bytes = std::fs::read(vault.join(&record.archive)).unwrap();
    assert_eq!(&archive_bytes[..8], b"BAGAID01");

    // 2) SQLite user_version == 3 invariant.
    let uv: i64 = store
        .db
        .connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(uv, 3);

    // 3) HMAC account key determinism.
    let live_k1 = catalog::live_key(&home, &store.key).unwrap();
    let live_k2 = catalog::live_key(&home, &store.key).unwrap();
    assert_eq!(live_k1, live_k2);
    assert_eq!(record.account_key, live_k1);

    // 4) CCBaga/browser/{id}/{attempt} seed domain invariant.
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        format!("CCBaga/browser/{}/0", record.id).as_bytes(),
    );
    let d = digest.as_ref();
    let expected_seed = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
    assert_eq!(browser_link::seed(&record.id, 0), expected_seed);

    // 5) .baga full export & restore round-trip.
    let baga_path = folder.join("roundtrip.baga");
    let receipt =
        backup::export_from_root(&app_dir, &baga_path, b"r1-passphrase-2026", false).unwrap();
    assert!(receipt.verified);
    assert_eq!(receipt.saved_identities, 1);

    let restored =
        backup::restore_from_archive(&baga_path, &restore_root, b"r1-passphrase-2026").unwrap();
    assert_eq!(restored.saved_identities, 1);
    let restored_db = database::Database::open(
        &std::path::PathBuf::from(&restored.path).join("identity-vault"),
    )
    .unwrap();
    let restored_uv: i64 = restored_db
        .connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(restored_uv, 3);
    assert_eq!(restored_db.records().unwrap()[0].id, record.id);

    drop(restored_db);
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn banned_account_blocks_cli_switch_roundtrips_backup_preserves_usage_and_cleans_on_delete() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("baga-banned-chain-{}", new_id().unwrap()));
    let app_dir = folder.join("app");
    let restore_root = folder.join("restore");
    let home = folder.join("home");
    let vault = app_dir.join("identity-vault");
    private::directory(&home.join(".claude/projects/demo")).unwrap();
    private::directory(&restore_root).unwrap();

    // 1. Seed Account A and record synthetic usage turns attributed to Account A.
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"synth-ban-uuid-a","organizationUuid":"synth-org-a","displayName":"AlphaSynth","emailAddress":"alpha@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-alpha","refreshToken":"ref-alpha"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    store
        .save_current("AlphaCard", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|r| r.name == "AlphaCard")
        .unwrap();

    let base_now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let acct_key_a = rec_a.account_key.clone().expect("AlphaCard account_key");
    {
        let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
        let mut events = std::collections::HashMap::new();
        events.insert(
            "synthetic-banned-event".to_string(),
            usage::Event {
                event_key: "synthetic-banned-event".into(),
                message_key: None,
                session_key: Some("synthetic-banned-session".into()),
                session_start: None,
                ts: base_now - 100,
                ts_ms: Some((base_now - 100) * 1000),
                duration_ms: Some(2500),
                request_start_ms: None,
                model: "claude-sonnet-5-6".into(),
                effort: String::new(),
                stop_reason: "end_turn".into(),
                tool_count: 0,
                speed: String::new(),
                source_kind: "main".into(),
                counts: usage::Counts {
                    input: 120,
                    output: 80,
                    creation: 40,
                    read: 200,
                    reasoning: None,
                },
                account: None,
                weak: false,
                sidechain: false,
            },
        );
        usage::persist_scan(&conn, events, &[(1, Some(acct_key_a.clone()))], &[]).unwrap();
    }

    // Switch to empty (captures usage for AlphaCard before clearing) and seed Account B.
    store
        .switch("empty", "AlphaCard", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"synth-ban-uuid-b","organizationUuid":"synth-org-b","displayName":"BetaSynth","emailAddress":"beta@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-beta","refreshToken":"ref-beta"}}"#,
    )
    .unwrap();
    store
        .save_current("BetaCard", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let rec_b = store
        .records()
        .into_iter()
        .find(|r| r.name == "BetaCard")
        .unwrap();

    // Seed wakeup scheduler targets with AlphaCard's quota_identity to verify target removal on ban.
    let qi_a = "1".repeat(64);
    let qi_b = "2".repeat(64);
    if let Ok(mut sums) = store.db.summaries() {
        if let Some(mut sum_a) = sums.remove(&rec_a.id) {
            sum_a.quota_identity = Some(qi_a.clone());
            store.db.set_summary(&rec_a.id, &sum_a).unwrap();
        }
    }
    let wakeup_path = app_dir.join("wakeup_scheduler_v1.json");
    let wakeup_seed = serde_json::json!({
        "schema": 1,
        "migrated": true,
        "config": {
            "enabled": true,
            "useTimeWindow": false,
            "startMinute": 480,
            "endMinute": 1380,
            "prewarmThresholdPct": 40,
            "excludedIdentities": []
        },
        "targets": [qi_a, qi_b],
        "lastGlobalWakeupAtMs": 0,
        "nextGlobalAtMs": 0,
        "accounts": {},
        "status": "waiting",
        "runtime": "available"
    });
    private::write(&wakeup_path, &serde_json::to_vec(&wakeup_seed).unwrap()).unwrap();

    // Prime usage snapshot cache BEFORE banning so we also verify cache invalidation on ban!
    let snap_now = base_now + 60;
    let pre_usage =
        usage::read_at_with_timezone_now(&vault, &home, "all", None, 0, None, None, snap_now)
            .unwrap();
    let pre_acc_a = pre_usage
        .accounts
        .iter()
        .find(|a| a.id == rec_a.id)
        .expect("AlphaCard in usage");
    assert!(!pre_acc_a.banned);
    assert_eq!(pre_acc_a.totals.total_tokens, 440);
    assert_eq!(pre_acc_a.totals.requests, 1);

    // 2. Mark AlphaCard banned via set_banned_in_for_test.
    banned::set_banned_in_for_test(
        &app_dir,
        &vault,
        Some(&home),
        &rec_a.id,
        true,
        Some("auth_failure"),
        Some("申诉中"),
        1_772_390_000,
    )
    .unwrap();
    assert!(banned::load_ids(&vault).contains(&rec_a.id));

    // Wakeup target list dropped AlphaCard's quota_identity while keeping BetaCard's.
    let updated_wakeup: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&wakeup_path).unwrap()).unwrap();
    assert_eq!(updated_wakeup["targets"], serde_json::json!([qi_b]));

    // 3. Store::switch MUST hard-block switching into banned AlphaCard with exact contract message.
    let switch_err = store
        .switch(&rec_a.id, "BetaCard", &Policy::default(), &Reporter::channel(None))
        .expect_err("switching into banned account must fail");
    assert_eq!(
        switch_err,
        "该账号已移入封禁归档区；如需切入 CLI，请先在封禁归档区将其恢复为正常账号。"
    );
    // Live ~/.claude.json remains BetaSynth untouched!
    let live_after = std::fs::read_to_string(home.join(".claude.json")).unwrap();
    assert!(live_after.contains("synth-ban-uuid-b"));

    // 4. Usage statistics & request logs retain 100% of AlphaCard's tokens/requests and expose banned=true.
    let post_usage =
        usage::read_at_with_timezone_now(&vault, &home, "all", None, 0, None, None, snap_now)
            .unwrap();
    let post_acc_a = post_usage
        .accounts
        .iter()
        .find(|a| a.id == rec_a.id)
        .expect("AlphaCard preserved in usage");
    assert!(post_acc_a.banned, "SNAPSHOT_CACHE must invalidate when banned_identities.json changes");
    assert_eq!(post_acc_a.totals.total_tokens, 440);
    assert_eq!(post_acc_a.totals.requests, 1);
    let post_acc_b = post_usage
        .accounts
        .iter()
        .find(|a| a.id == rec_b.id)
        .expect("BetaCard in usage");
    assert!(!post_acc_b.banned);
    let post_json = serde_json::to_value(&post_usage).unwrap();
    let json_a = post_json["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == rec_a.id)
        .unwrap();
    let json_b = post_json["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == rec_b.id)
        .unwrap();
    assert_eq!(json_a["banned"], serde_json::json!(true));
    assert!(json_b.get("banned").is_none(), "false banned flag must be omitted");

    let logs_query = usage::logs::RequestLogsQuery {
        period: "all",
        account_id: None,
        model: None,
        effort: None,
        source_filter: None,
        session_key: None,
        search: None,
        sort_by: "time",
        sort_desc: true,
        page: 1,
        page_size: 25,
        offset_minutes: 0,
        timezone: None,
    };
    let logs_snap =
        usage::logs::read_request_logs_at(&vault, &home, &logs_query, snap_now).unwrap();
    assert_eq!(logs_snap.total_count, 1);
    assert_eq!(logs_snap.items[0].account_id.as_deref(), Some(rec_a.id.as_str()));
    let opt_a = logs_snap
        .available_accounts
        .iter()
        .find(|a| a.id == rec_a.id)
        .expect("AlphaCard in available_accounts");
    assert!(opt_a.banned);
    assert_eq!(opt_a.requests, 1);

    // 5. Encrypted backup export, verify & restore_from_archive round-trips banned_identities.json.
    let pkg_with_ban = folder.join("with-banned.clbk");
    let receipt =
        backup::export_from_root(&app_dir, &pkg_with_ban, b"ban-backup-pass-2026", false).unwrap();
    assert!(receipt.verified);
    let restored =
        backup::restore_from_archive(&pkg_with_ban, &restore_root, b"ban-backup-pass-2026")
            .unwrap();
    assert!(restored.verified);
    let restored_vault = std::path::PathBuf::from(&restored.path).join("identity-vault");
    let restored_bans = banned::read_store_checked(&restored_vault).unwrap();
    assert_eq!(
        restored_bans.by_id.get(&rec_a.id).unwrap().note.as_deref(),
        Some("申诉中")
    );
    assert_eq!(
        restored_bans.by_id.get(&rec_a.id).unwrap().banned_at,
        1_772_390_000
    );

    // 6. Unban restores normal CLI switching; re-ban and Store::delete cleans up orphan banned entry.
    banned::set_banned_in_for_test(
        &app_dir,
        &vault,
        Some(&home),
        &rec_a.id,
        false,
        None,
        None,
        1_772_395_000,
    )
    .unwrap();
    store
        .switch(&rec_a.id, "BetaCard", &Policy::default(), &Reporter::channel(None))
        .expect("unbanned account can switch into CLI");
    store
        .switch(&rec_b.id, "AlphaCard", &Policy::default(), &Reporter::channel(None))
        .unwrap();

    banned::set_banned_in_for_test(
        &app_dir,
        &vault,
        Some(&home),
        &rec_a.id,
        true,
        Some("manual"),
        Some("永久封禁待清理"),
        1_772_396_000,
    )
    .unwrap();
    assert!(banned::load_ids(&vault).contains(&rec_a.id));
    store
        .delete(&rec_a.id, &Policy::default(), &Reporter::channel(None))
        .unwrap();
    assert!(
        !banned::load_ids(&vault).contains(&rec_a.id),
        "Store::delete must remove orphan record from banned_identities.json"
    );

    //SQLite user_version remains 3 throughout.
    let uv: i64 = store
        .db
        .connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(uv, 3);

    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn phase0_banned_corrupt_fails_closed_and_forget_cleans_browser_binding() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("phase0-banned-forget-{}", new_id().unwrap()));
    let app_dir = folder.join("app");
    let vault = app_dir.join("identity-vault");
    let home = folder.join("home");
    private::directory(&vault).unwrap();
    private::directory(&home.join(".claude")).unwrap();

    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"p0-u-a","organizationUuid":"p0-o-a","displayName":"P0Alpha","emailAddress":"p0a@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-p0a","refreshToken":"ref-p0a"}}"#,
    )
    .unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    store
        .save_current("P0Alpha", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let rec_a = store
        .records()
        .into_iter()
        .find(|r| r.name == "P0Alpha")
        .unwrap();

    // Ensure browser binding exists for rec_a.
    store.db.ensure_identity_binding(&rec_a.id).unwrap();
    assert!(store.db.browser_for(&rec_a.id).unwrap().is_some());

    // Corrupt banned_identities.json -> load_ids_strict must fail-closed and write a .corrupt.* backup!
    let banned_path = vault.join(banned::FILE_NAME);
    private::write(&banned_path, b"{not-valid-json").unwrap();
    let err = banned::load_ids_strict(&vault).unwrap_err();
    assert!(err.contains("损坏") || err.contains("无效"), "unexpected err: {err}");
    let has_corrupt_backup = std::fs::read_dir(&vault)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
    assert!(has_corrupt_backup, "corrupt banned store must be backed up");
    std::fs::remove_file(&banned_path).unwrap();

    // Database::forget must also remove orphan browser_bindings row.
    store.db.forget(&rec_a.id).unwrap();
    assert!(
        store.db.browser_for(&rec_a.id).unwrap().is_none(),
        "Database::forget must delete orphan browser_bindings row"
    );

    // NO_PROXY trailing dot neutralization (FQDN bypass guard).
    let (host, _) = store::parse_no_proxy_host_token("claude.ai.").unwrap();
    assert_eq!(host, "claude.ai");
    assert!(store::is_protected_no_proxy_host(host));

    drop(store);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn phase0_large_history_preceding_keyed_configs_passes_stream_verification() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("phase0-large-history-{}", new_id().unwrap()));
    let vault = folder.join("vault");
    let home = folder.join("home");
    private::directory(&vault).unwrap();
    private::directory(&home.join(".claude")).unwrap();

    fixture_write(
        home.join(".claude.json"),
        r#"{"oauthAccount":{"accountUuid":"p0-hist-u","organizationUuid":"p0-hist-o","displayName":"HistUser","emailAddress":"hist@example.invalid"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/.credentials.json"),
        r#"{"claudeAiOauth":{"accessToken":"tok-hist","refreshToken":"ref-hist"}}"#,
    )
    .unwrap();
    fixture_write(
        home.join(".claude/settings.json"),
        r#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899"}}"#,
    )
    .unwrap();
    // Create a history.jsonl that sorts before settings.json alphabetically.
    fixture_write(home.join(".claude/history.jsonl"), "{\"msg\":\"line\"}\n").unwrap();

    let mut store = store::Store::open(&vault, &home).unwrap();
    store
        .save_current("HistCard", &Policy::default(), &Reporter::channel(None))
        .unwrap();
    let rec = store
        .records()
        .into_iter()
        .find(|r| r.name == "HistCard")
        .unwrap();
    let manifest = store
        .verify_archive_stream(&rec, archive_limits::Limits::default())
        .unwrap();
    // Keyed JSON configs must be packed before unkeyed bulk files like history.jsonl.
    let first_unkeyed = manifest
        .sources
        .iter()
        .position(|s| s.keys.is_empty())
        .unwrap_or(manifest.sources.len());
    assert!(
        manifest.sources[..first_unkeyed]
            .iter()
            .all(|s| !s.keys.is_empty()),
        "keyed configs must precede unkeyed files in archive manifest"
    );
    assert!(
        manifest.sources[first_unkeyed..]
            .iter()
            .all(|s| s.keys.is_empty()),
        "all keyed configs must come before unkeyed bulk entries"
    );

    drop(store);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn phase0_adopt_sessions_discovers_nested_session_stem_subagent_jsonl() {
    let folder = canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("phase0-adopt-subagent-{}", new_id().unwrap()));
    let home = folder.join("home");
    let job_dir = home.join(".claude/jobs/job12345");
    let nested_sub = home
        .join(".claude/projects/proj-a/session-root-uuid/subagents/sub-agent-99.jsonl");
    private::directory(&job_dir).unwrap();
    private::directory(nested_sub.parent().unwrap()).unwrap();
    fixture_write(&nested_sub, "{\"role\":\"assistant\"}\n").unwrap();
    let adopt = serde_json::json!({
        "shells": [{ "pid": std::process::id() }],
        "agents": [{ "status": "running", "sessionId": "sub-agent-99" }]
    });
    fixture_write(job_dir.join("adopt.json"), &adopt.to_string()).unwrap();

    let preserved = profile::live_adopt_referenced_paths(&home);
    let expected = canonicalize(&nested_sub).unwrap();
    assert!(
        preserved.contains(&expected),
        "live_adopt_referenced_paths must protect projects/<proj>/<session_stem>/subagents/<id>.jsonl"
    );

    let _ = std::fs::remove_dir_all(folder);
}
