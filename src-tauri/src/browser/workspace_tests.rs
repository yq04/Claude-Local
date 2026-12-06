// [INPUT]: 临时应用数据目录、虚构浏览器资料与身份绑定配置。
// [OUTPUT]: 临时 Cookie/缓存/种子隔离、真实养号保留/转正/恢复编排决策、删除前空槽位脱离及路径逃逸拒绝回归。
// [POS]: 浏览器存储边界的离线证明，不启动真实用户的浏览器或访问钥匙串。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::*;
#[test]
fn linked_profiles_keep_separate_data_and_configs_without_compressing_or_copying() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    crate::identities::private::directory(&root).unwrap();
    let legacy = root.join("profile/Default");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("Bookmarks"), b"old").unwrap();
    let mut db = workspaces::database(&root).unwrap();
    let a = crate::identities::new_id().unwrap();
    let b = crate::identities::new_id().unwrap();
    db.configure_browser(true, false, Some(&a)).unwrap();
    let scope_a = workspaces::ensure(&root).unwrap();
    assert_eq!(
        config::load(&scope_a).unwrap().seed,
        crate::identities::browser_link::seed(&a, 0)
    );
    let data_a = scope_a.join("profile/Default");
    fs::create_dir_all(&data_a).unwrap();
    fs::write(data_a.join("Cookies"), b"A").unwrap();
    let mut config_a = config::load(&scope_a).unwrap();
    config_a.seed = 12345;
    config::save(&scope_a, &config_a).unwrap();
    db.configure_browser(true, false, Some(&b)).unwrap();
    let scope_b = workspaces::ensure(&root).unwrap();
    assert_ne!(scope_a, scope_b);
    let data_b = scope_b.join("profile/Default");
    assert!(!data_b.exists());
    fs::create_dir_all(data_b.join("Cache")).unwrap();
    fs::write(data_b.join("Cookies"), b"B").unwrap();
    fs::write(data_b.join("Cache/data"), b"cache").unwrap();
    profile::clear(&scope_b.join("profile"), false, |_, _| {}).unwrap();
    assert_eq!(fs::read(data_a.join("Cookies")).unwrap(), b"A");
    assert_eq!(fs::read(data_b.join("Cookies")).unwrap(), b"B");
    db.configure_browser(true, false, Some(&a)).unwrap();
    assert_eq!(workspaces::ensure(&root).unwrap(), scope_a);
    assert_eq!(config::load(&scope_a).unwrap().seed, 12345);
    db.configure_browser(false, false, None).unwrap();
    let disabled_scope = workspaces::scope(&root).unwrap();
    assert_ne!(disabled_scope, root);
    assert!(disabled_scope.starts_with(root.join("contexts")));
    assert_eq!(fs::read(legacy.join("Bookmarks")).unwrap(), b"old");
    for bad in ["../escape", "/tmp", "", "Default", "AABB"] {
        assert!(workspaces::slot_path(&root, bad).is_err());
    }
    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}
#[test]
fn recovery_refuses_profile_launch_preparation() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let db = workspaces::database(&root).unwrap();
    drop(db);
    let connection =
        rusqlite::Connection::open(fixture.join("identity-vault/identities.sqlite")).unwrap();
    connection
        .execute(
            "INSERT INTO state VALUES('recovery',?1)",
            [crate::identities::new_id().unwrap()],
        )
        .unwrap();
    assert!(workspaces::ensure(&root).unwrap_err().contains("恢复"));
    drop(connection);
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn warming_workspace_selection_preserves_cli_files_and_per_slot_cookie_config() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let mut db = workspaces::database(&root).unwrap();
    let cli = fixture.join("synthetic-cli");
    crate::identities::private::directory(&cli).unwrap();
    crate::identities::private::write(&cli.join(".claude.json"), b"synthetic CLI bytes").unwrap();
    let a = db
        .bind_warming(&crate::identities::new_id().unwrap())
        .unwrap();
    let b = db
        .bind_warming(&crate::identities::new_id().unwrap())
        .unwrap();
    let active = db.get("active").unwrap();
    db.switch_browser_slot_only(&a.0).unwrap();
    let scope_a = workspaces::ensure(&root).unwrap();
    fs::write(scope_a.join("profile/Cookies"), b"synthetic A cookie").unwrap();
    let mut cfg = config::load(&scope_a).unwrap();
    cfg.follow_machine = false;
    cfg.timezone = "America/New_York".into();
    config::save(&scope_a, &cfg).unwrap();
    db.switch_browser_slot_only(&b.0).unwrap();
    let scope_b = workspaces::ensure(&root).unwrap();
    assert_ne!(scope_a, scope_b);
    assert!(!scope_b.join("profile/Cookies").exists());
    assert_eq!(config::load(&scope_b).unwrap().seed, b.1);
    db.switch_browser_slot_only(&a.0).unwrap();
    assert_eq!(workspaces::ensure(&root).unwrap(), scope_a);
    assert_eq!(config::load(&scope_a).unwrap().seed, a.1);
    assert_eq!(config::load(&scope_a).unwrap().timezone, "America/New_York");
    assert_eq!(
        fs::read(scope_a.join("profile/Cookies")).unwrap(),
        b"synthetic A cookie"
    );
    assert_eq!(
        fs::read(cli.join(".claude.json")).unwrap(),
        b"synthetic CLI bytes"
    );
    assert_eq!(db.get("active").unwrap(), active);
    let detached = workspaces::fresh_browser_slot(&root, &db).unwrap();
    assert!(crate::identities::valid_id(&detached));
    assert_ne!(detached, a.0);
    assert_ne!(detached, b.0);
    assert!(db.browser_seed(&detached).unwrap().is_none());
    assert!(!workspaces::slot_path(&root, &detached).unwrap().exists());
    db.switch_browser_slot_only(&detached).unwrap();
    let blank_scope = workspaces::ensure(&root).unwrap();
    assert!(!blank_scope.join("profile/Cookies").exists());
    assert_eq!(
        fs::read(scope_a.join("profile/Cookies")).unwrap(),
        b"synthetic A cookie"
    );
    assert_eq!(config::load(&scope_a).unwrap().seed, a.1);
    assert_eq!(db.get("active").unwrap(), active);
    assert_eq!(
        fs::read(cli.join(".claude.json")).unwrap(),
        b"synthetic CLI bytes"
    );
    for mode in ["claude_ai", "verify", "switch_only"] {
        workspaces::validate_warming_open_mode(mode).unwrap();
    }
    for mode in ["", "https://example.invalid", "arbitrary"] {
        assert!(workspaces::validate_warming_open_mode(mode).is_err());
    }
    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn cli_transition_preserves_only_verified_warming_and_coordinates_promotion_or_recovery() {
    use workspaces::TransitionMode::{Coordinate, PreserveWarming, Unlinked};
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let vault = fixture.join("identity-vault");
    let mut db = workspaces::database(&root).unwrap();
    let mode = |db: &crate::identities::database::Database, force| {
        workspaces::transition_mode(db, force).unwrap()
    };
    assert_eq!(
        mode(&db, false),
        Coordinate,
        "an empty draft is not warming"
    );
    let id = crate::identities::new_id().unwrap();
    let (slot, _) = db.bind_warming(&id).unwrap();
    db.switch_browser_slot_only(&slot).unwrap();
    assert_eq!(
        mode(&db, false),
        Coordinate,
        "a binding alone is not a card"
    );
    crate::identities::private::write(
        &vault.join("warming_cards.json"),
        &serde_json::to_vec(&serde_json::json!({
            "version": 1, "cards": [{ "id": id, "name": "Synthetic warming", "email": null, "note": null,
            "stage": "pro_ready", "created_ymd": "2026-10-01", "last_warmed_ymd": null, "created_at": 1, "updated_at": 1 }]
        })).unwrap(),
    ).unwrap();
    let selected = workspaces::ensure(&root).unwrap();
    fs::write(selected.join("profile/Cookies"), b"synthetic browser state").unwrap();
    assert_eq!(mode(&db, false), PreserveWarming);
    assert_eq!(
        mode(&db, true),
        Coordinate,
        "explicit promotion/configuration must close the browser"
    );
    db.prepare_warming_promotion(&id, &slot).unwrap();
    assert_eq!(
        mode(&db, false),
        Coordinate,
        "a pending promotion owns the browser"
    );
    db.rollback_warming_promotion(&id).unwrap();
    assert_eq!(mode(&db, false), PreserveWarming);
    let cli = crate::identities::database::Record {
        id: crate::identities::new_id().unwrap(),
        name: "Synthetic CLI".into(),
        archive: "synthetic.baga".into(),
        saved_at: 1,
        bytes: 1,
        policy: crate::identities::Policy::default(),
        empty: false,
        account_key: None,
    };
    db.pending(&cli, "empty").unwrap();
    assert_eq!(
        mode(&db, false),
        Coordinate,
        "recovery never bypasses blocking/quit"
    );
    assert!(workspaces::ensure(&root).is_err());
    db.complete(&cli.id).unwrap();
    assert_eq!(mode(&db, false), PreserveWarming);
    assert_eq!(
        fs::read(selected.join("profile/Cookies")).unwrap(),
        b"synthetic browser state"
    );
    db.configure_browser(false, false, None).unwrap();
    assert_eq!(mode(&db, false), Unlinked);
    assert_eq!(mode(&db, true), Coordinate);
    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn new_slot_proxy_priority_prefers_slot_proxy_then_claude_home_over_donor_and_syncs_cleanly() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let home = fixture.join("home");
    let claude_dir = home.join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    let mut db = workspaces::database(&root).unwrap();

    let id_a = crate::identities::new_id().unwrap();
    let id_b = crate::identities::new_id().unwrap();
    let id_c = crate::identities::new_id().unwrap();
    let now_s = 1_760_000_000u64;
    for (id, name, acct) in [
        (&id_a, "Acct-A", "acct-a"),
        (&id_b, "Acct-B", "acct-b"),
        (&id_c, "Acct-C", "acct-c"),
    ] {
        db.remember(&crate::identities::database::Record {
            id: id.clone(),
            name: name.into(),
            archive: format!("{id}.baga"),
            saved_at: now_s,
            bytes: 1,
            policy: crate::identities::Policy::default(),
            empty: false,
            account_key: Some(acct.into()),
        })
        .unwrap();
    }
    db.configure_browser(true, false, Some(&id_a)).unwrap();
    let (slot_a, _) = db.ensure_identity_binding(&id_a).unwrap();
    let (slot_b, _) = db.ensure_identity_binding(&id_b).unwrap();
    let (slot_c, _) = db.ensure_identity_binding(&id_c).unwrap();
    db.switch_browser_slot_only(&slot_a).unwrap();

    // Seed active slot A with a custom browser port (19991) and credentials in root_cfg (17897).
    let mut root_cfg = config::load(&root).unwrap();
    root_cfg.proxy = "socks5://127.0.0.1:17897".into();
    config::save(&root, &root_cfg).unwrap();
    let scope_a = workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_a, Some(&home), true)
        .unwrap();
    let mut cfg_a = config::load(&scope_a).unwrap();
    cfg_a.proxy = "socks5://user:pass@127.0.0.1:19991".into();
    config::save(&scope_a, &cfg_a).unwrap();

    // Global ~/.claude baseline in settings.local.json (takes precedence over settings.json) -> 18080.
    fs::write(
        claude_dir.join("settings.json"),
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7897"}}"#,
    )
    .unwrap();
    fs::write(
        claude_dir.join("settings.local.json"),
        br#"{"env":{"HTTPS_PROXY":"http://localhost:18080"}}"#,
    )
    .unwrap();
    // Configure slotProxies only on id_c -> [::1]:19090.
    let mut relay_cfg = crate::identities::orchestrator::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(id_c.clone(), "http://[::1]:19090".into());
    crate::identities::orchestrator::save_config(&fixture, &relay_cfg).unwrap();

    // New unbound slot B: ~/.claude (18080 -> socks5://127.0.0.1:18080) beats root_cfg (17897) and active donor A (19991).
    let scope_b = workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_b, Some(&home), true)
        .unwrap();
    assert_eq!(config::load(&scope_b).unwrap().proxy, "socks5://127.0.0.1:18080");

    // Existing manually configured slot B keeps its manual proxy unless synced explicitly.
    let mut manual_b = config::load(&scope_b).unwrap();
    manual_b.proxy = "socks5://127.0.0.1:22222".into();
    config::save(&scope_b, &manual_b).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_b, Some(&home), true).unwrap();
    assert_eq!(config::load(&scope_b).unwrap().proxy, "socks5://127.0.0.1:22222");

    // New slot C with slotProxies[id_c] beats ~/.claude baseline.
    let scope_c = workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true)
        .unwrap();
    assert_eq!(config::load(&scope_c).unwrap().proxy, "socks5://127.0.0.1:19090");

    // bound_slot_browser_proxies strips user:pass credentials cleanly.
    let records = db.records().unwrap();
    let proxies_view = workspaces::bound_slot_browser_proxies(&root, &db, &records);
    assert_eq!(
        proxies_view.get(&id_a).map(|v| v.proxy.as_str()),
        Some("socks5://127.0.0.1:19991")
    );
    assert_eq!(
        proxies_view.get(&id_b).map(|v| v.proxy.as_str()),
        Some("socks5://127.0.0.1:22222")
    );

    // sync_identity_browser_proxy_in refuses while running, and updates config.json when stopped.
    let err_running = workspaces::sync_identity_browser_proxy_in(
        &root,
        &fixture,
        &home,
        &id_b,
        &|_| Ok(true),
    )
    .unwrap_err();
    assert!(err_running.contains("正在运行"));

    let (synced_slot, changed, is_active) = workspaces::sync_identity_browser_proxy_in(
        &root,
        &fixture,
        &home,
        &id_b,
        &|_| Ok(false),
    )
    .unwrap();
    assert_eq!(synced_slot, slot_b);
    assert!(changed);
    assert!(!is_active);
    assert_eq!(config::load(&scope_b).unwrap().proxy, "socks5://127.0.0.1:18080");

    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn restricted_host_disables_follow_machine_without_donor_and_preserves_non_restricted_host() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let mut db = workspaces::database(&root).unwrap();

    let id_restricted = crate::identities::new_id().unwrap();
    let id_unrestricted = crate::identities::new_id().unwrap();
    for (id, name, acct) in [
        (&id_restricted, "Restricted", "acct-r"),
        (&id_unrestricted, "Unrestricted", "acct-u"),
    ] {
        db.remember(&crate::identities::database::Record {
            id: id.clone(),
            name: name.into(),
            archive: format!("{id}.baga"),
            saved_at: 1_760_000_000,
            bytes: 1,
            policy: crate::identities::Policy::default(),
            empty: false,
            account_key: Some(acct.into()),
        })
        .unwrap();
    }
    let (slot_r, _) = db.ensure_identity_binding(&id_restricted).unwrap();
    let (slot_u, _) = db.ensure_identity_binding(&id_unrestricted).unwrap();

    // 1) First slot on restricted host without any donor defaults follow_machine=false + en-US/America/New_York.
    let scope_r = workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_r, None, true).unwrap();
    let cfg_r = config::load(&scope_r).unwrap();
    assert!(!cfg_r.follow_machine);
    assert_eq!(cfg_r.language, "en-US");
    assert_eq!(cfg_r.timezone, "America/New_York");

    // 2) Manually flipping a stopped slot back to follow_machine=true + zh-Hans/Asia/Shanghai heals cleanly.
    let mut dirty = cfg_r.clone();
    dirty.follow_machine = true;
    dirty.language = "zh-Hans".into();
    dirty.timezone = "Asia/Shanghai".into();
    config::save(&scope_r, &dirty).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_r, None, true).unwrap();
    let healed = config::load(&scope_r).unwrap();
    assert!(!healed.follow_machine);
    assert_eq!(healed.language, "en-US");
    assert_eq!(healed.timezone, "America/New_York");

    // 3) Non-restricted host without donor preserves follow_machine=true.
    let scope_u = workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_u, None, false).unwrap();
    let cfg_u = config::load(&scope_u).unwrap();
    assert!(cfg_u.follow_machine);

    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn isolated_slot_path_rejects_legacy_and_slot_gate_orders_multislot_locks() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    crate::identities::private::directory(&root).unwrap();

    // isolated_slot_path rejects "legacy" and malformed IDs, accepts 32-hex slot IDs under contexts/.
    assert!(workspaces::isolated_slot_path(&root, "legacy").is_err());
    assert!(workspaces::isolated_slot_path(&root, "../escape").is_err());
    let slot_a = crate::identities::new_id().unwrap();
    let slot_b = crate::identities::new_id().unwrap();
    let path_a = workspaces::isolated_slot_path(&root, &slot_a).unwrap();
    assert_eq!(path_a, root.join("contexts").join(&slot_a));

    // Concurrent multi-slot lock acquisition in reversed input orders never deadlocks.
    let browser = std::sync::Arc::new(Browser::default());
    let mut handles = Vec::new();
    for i in 0..8 {
        let b = std::sync::Arc::clone(&browser);
        let sa = slot_a.clone();
        let sb = slot_b.clone();
        handles.push(std::thread::spawn(move || {
            for _ in 0..25 {
                let order = if i % 2 == 0 {
                    vec![sa.clone(), sb.clone()]
                } else {
                    vec![sb.clone(), sa.clone()]
                };
                b.with_slots_then_gate(|| Ok(order.clone()), || Ok(())).unwrap();
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }

    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn to_browser_proxy_from_raw_handles_multibyte_utf8_and_trailing_slash_without_panic() {
    assert_eq!(workspaces::to_browser_proxy_from_raw("socks5h:\u{4e2d}x"), None);
    assert_eq!(
        workspaces::to_browser_proxy_from_raw("SOCKS5H://127.0.0.1:7899/").as_deref(),
        Some("socks5://127.0.0.1:7899")
    );
}

#[test]
fn browser_slots_use_proxy_baseline_and_ensure_never_rolls_back_manual_non_empty_proxy() {
    let fixture = tests::sample();
    let root = fixture.join("browser");
    let home = fixture.join("home");
    let claude_dir = home.join(".claude");
    crate::identities::private::directory(&root).unwrap();
    crate::identities::private::directory(&claude_dir).unwrap();

    // Live ~/.claude/settings.json holds active slot A's override (:7901), while proxy_baseline holds global :7899.
    fs::write(
        claude_dir.join("settings.json"),
        br#"{"env":{"HTTPS_PROXY":"http://127.0.0.1:7901"}}"#,
    )
    .unwrap();

    let mut db = workspaces::database(&root).unwrap();
    let id_b = crate::identities::new_id().unwrap();
    let id_c = crate::identities::new_id().unwrap();
    for (id, name, acct) in [(&id_b, "Acct B", "acct-b"), (&id_c, "Acct C", "acct-c")] {
        db.remember(&crate::identities::database::Record {
            id: id.clone(),
            name: name.into(),
            archive: format!("{id}.baga"),
            saved_at: 1_760_000_000,
            bytes: 1,
            policy: crate::identities::Policy::default(),
            empty: false,
            account_key: Some(acct.into()),
        })
        .unwrap();
    }
    db.configure_browser(true, false, Some(&id_b)).unwrap();
    let (slot_b, _) = db.ensure_identity_binding(&id_b).unwrap();
    let (slot_c, _) = db.ensure_identity_binding(&id_c).unwrap();

    // Write proxy_baseline in SQLite directly via Database::set_state.
    let baseline_json = serde_json::json!({
        "settings_env": {"HTTPS_PROXY": "http://127.0.0.1:7899"},
        "settings_local_env": null,
        "applied_slot_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "applied_proxy": "http://127.0.0.1:7901"
    })
    .to_string();
    db.set_state("proxy_baseline", &baseline_json).unwrap();

    // Pin slotProxies only on id_c -> :19090.
    let mut relay_cfg = crate::identities::orchestrator::SmartRelayConfig::default();
    relay_cfg
        .slot_proxies
        .insert(id_c.clone(), "http://127.0.0.1:19090".into());
    crate::identities::orchestrator::save_config(&fixture, &relay_cfg).unwrap();

    // 1. New unpinned slot B initializes from proxy_baseline (:7899), NOT live override (:7901)!
    let scope_b =
        workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_b, Some(&home), true)
            .unwrap();
    assert_eq!(
        config::load(&scope_b).unwrap().proxy,
        "socks5://127.0.0.1:7899"
    );

    // 2. Empty proxy auto-heal on unpinned slot B heals from proxy_baseline (:7899), NOT :7901!
    let mut empty_b = config::load(&scope_b).unwrap();
    empty_b.proxy.clear();
    config::save(&scope_b, &empty_b).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_b, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_b).unwrap().proxy,
        "socks5://127.0.0.1:7899"
    );

    // 3. sync_identity_browser_proxy_in on unpinned id_b syncs to baseline (:7899), NOT :7901!
    let mut custom_b = config::load(&scope_b).unwrap();
    custom_b.proxy = "socks5://127.0.0.1:22222".into();
    config::save(&scope_b, &custom_b).unwrap();
    let (_, changed, _) = workspaces::sync_identity_browser_proxy_in(
        &root,
        &fixture,
        &home,
        &id_b,
        &|_| Ok(false),
    )
    .unwrap();
    assert!(changed);
    assert_eq!(
        config::load(&scope_b).unwrap().proxy,
        "socks5://127.0.0.1:7899"
    );

    // 4. Slot C initializes from slotProxies[id_c] (:19090), then manual edit (:23333) MUST NOT be rolled back by ensure!
    let scope_c =
        workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true)
            .unwrap();
    assert_eq!(
        config::load(&scope_c).unwrap().proxy,
        "socks5://127.0.0.1:19090"
    );
    let mut manual_c = config::load(&scope_c).unwrap();
    manual_c.proxy = "socks5://127.0.0.1:23333".into();
    config::save(&scope_c, &manual_c).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_c).unwrap().proxy,
        "socks5://127.0.0.1:23333",
        "ensure must never silently roll back a user-saved non-empty browser proxy"
    );

    // 5. Clearing scope_c proxy to empty WITHOUT explicit direct marker still auto-heals from slotProxies[id_c] (:19090).
    manual_c.proxy.clear();
    config::save(&scope_c, &manual_c).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_c).unwrap().proxy,
        "socks5://127.0.0.1:19090"
    );

    // 6. Explicit direct save (browser_save saving empty proxy + proxy.direct marker) MUST survive ensure!
    manual_c.proxy.clear();
    config::save(&scope_c, &manual_c).unwrap();
    workspaces::set_explicit_direct_proxy(&root, &scope_c, true).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_c).unwrap().proxy,
        "",
        "explicit direct browser_save must survive subsequent workspaces::ensure / browser_launch"
    );

    // 7. Re-setting a non-empty proxy clears the direct marker cleanly.
    manual_c.proxy = "socks5://127.0.0.1:24444".into();
    config::save(&scope_c, &manual_c).unwrap();
    workspaces::set_explicit_direct_proxy(&root, &scope_c, false).unwrap();
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_c, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_c).unwrap().proxy,
        "socks5://127.0.0.1:24444"
    );

    // 8. Syncing an unpinned slot against a direct global baseline sets explicit direct and survives ensure!
    let direct_baseline = serde_json::json!({
        "settings_env": null,
        "settings_local_env": null,
        "applied_slot_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "applied_proxy": "http://127.0.0.1:7901"
    })
    .to_string();
    db.set_state("proxy_baseline", &direct_baseline).unwrap();
    let (_, changed_direct, _) = workspaces::sync_identity_browser_proxy_in(
        &root,
        &fixture,
        &home,
        &id_b,
        &|_| Ok(false),
    )
    .unwrap();
    assert!(changed_direct);
    assert_eq!(config::load(&scope_b).unwrap().proxy, "");
    workspaces::ensure_slot_with_home_and_policy(&root, &db, &slot_b, Some(&home), true).unwrap();
    assert_eq!(
        config::load(&scope_b).unwrap().proxy,
        "",
        "direct baseline synced to browser must survive subsequent ensure"
    );

    drop(db);
    fs::remove_dir_all(fixture).unwrap();
}
