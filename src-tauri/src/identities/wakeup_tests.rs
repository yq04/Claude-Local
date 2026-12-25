// [INPUT]: Synthetic summaries, fixed clock values, fake collector outcomes and private temporary files.
// [OUTPUT]: Disabled local readiness, scheduler scope, durable admission, preparation failure and recovery regressions.
// [POS]: No live identity, Python process, HTTP request or system mutation.
use super::*;
fn item() -> Candidate {
    Candidate {
        account_id: "current".into(),
        identity: "a".repeat(64),
        reset: Some(100),
        inferred: true,
        trusted_observed_at_ms: None,
        used: 0,
        weekly: Some(30),
        running: false,
        capability: "http_connect".into(),
    }
}
fn enabled() -> Snapshot {
    let mut s = Snapshot::default();
    s.migrated = true;
    s.config.enabled = true;
    s.config.use_time_window = false;
    s.targets = vec!["a".repeat(64)];
    s
}

#[test]
fn one_owner_journals_before_transport_and_shares_manual_auto_budget() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-owner-{}",
        super::super::new_id().unwrap()
    ));
    super::super::private::directory(&dir).unwrap();
    let owner = WakeupOwner {
        path: dir.join("scheduler.json"),
        inner: Arc::new((
            Mutex::new(Inner {
                snapshot: enabled(),
                active: false,
                stopped: false,
                writable: true,
            }),
            Condvar::new(),
        )),
    };
    let c = item();
    let mut fake_transport_calls = 0;
    owner
        .prepare_dispatch(&c, &[c.clone()], false, c.reset, 200_000, 0, 0)
        .unwrap();
    // The fake transport sees a durable running/unknown journal before dispatch.
    assert!(read_disk(&owner.path).unwrap().accounts[&c.identity].unknown);
    fake_transport_calls += 1;
    assert!(owner
        .prepare_dispatch(&c, &[c.clone()], false, c.reset, 200_001, 0, 0)
        .is_err());
    {
        let mut guard = owner.inner.0.lock().unwrap();
        guard.active = false;
        finish(
            &mut guard.snapshot,
            &c.identity,
            c.reset,
            200_002,
            &result(serde_json::json!({"status":"rate_limited","retry_at_ms":4_000_000})),
        );
        owner.save_locked(&mut guard).unwrap();
        let a = guard.snapshot.accounts.get_mut(&c.identity).unwrap();
        a.scheduled_at_ms = Some(200_000);
        a.scheduled_for_reset_sec = c.reset;
    }
    assert!(owner
        .prepare_dispatch(&c, &[c.clone()], true, c.reset, 300_000, 0, 7)
        .is_err());
    assert_eq!(fake_transport_calls, 1);
    owner.stop();
    assert!(owner
        .prepare_dispatch(&c, &[c.clone()], false, c.reset, 5_000_000, 0, 7)
        .is_err());
    drop(owner);
    std::fs::remove_file(dir.join("scheduler.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn storage_failure_and_disabled_schedule_never_dispatch() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-denied-{}",
        super::super::new_id().unwrap()
    ));
    let owner = WakeupOwner {
        path: dir.join("missing-parent/scheduler.json"),
        inner: Arc::new((
            Mutex::new(Inner {
                snapshot: enabled(),
                active: false,
                stopped: false,
                writable: true,
            }),
            Condvar::new(),
        )),
    };
    let c = item();
    assert!(owner
        .prepare_dispatch(&c, &[c.clone()], false, c.reset, 200_000, 0, 0)
        .is_err());
    let guard = owner.inner.0.lock().unwrap();
    assert!(!guard.active);
    assert!(!guard.writable);
    assert_eq!(guard.snapshot.status, "storage_error");
    drop(guard);
    let mut s = enabled();
    s.config.enabled = false;
    let owner = WakeupOwner {
        path: dir.join("scheduler.json"),
        inner: Arc::new((
            Mutex::new(Inner {
                snapshot: s,
                active: false,
                stopped: false,
                writable: true,
            }),
            Condvar::new(),
        )),
    };
    assert!(owner
        .prepare_dispatch(&c, &[c.clone()], true, c.reset, 200_000, 0, 0)
        .is_err());
    assert!(!owner.path.exists());
}
#[test]
fn disabled_owner_refreshes_local_readiness_without_authorizing_dispatch() {
    let mut state = Snapshot::default();
    let mut c = item();
    assert!(plan(&mut state, &[c.clone()], Some(80), 200_000, 0, 0).is_none());
    assert_eq!(state.status, "disabled");
    assert_eq!(state.accounts[&c.identity].capability, "http_connect");
    assert_eq!(state.accounts[&c.identity].decision, "scheduled");
    assert_eq!(state.accounts[&c.identity].scheduled_at_ms, None);
    assert_eq!(state.accounts[&c.identity].last_attempt_at_ms, None);
    assert!(state.targets.is_empty()); // Local discovery never opts in a scope.
    c.capability = "auth_required".into();
    plan(&mut state, &[c.clone()], Some(80), 200_001, 0, 0);
    assert_eq!(state.accounts[&c.identity].decision, "auth_blocked");
    grant_recovery(state.accounts.get_mut(&c.identity).unwrap()).unwrap();
    plan(&mut state, &[c.clone()], Some(80), 200_002, 0, 0);
    assert!(state.accounts[&c.identity].recovery_allowed);
    assert_eq!(state.accounts[&c.identity].decision, "scheduled");
    assert!(dispatch_blocker(&state, &c, &[c.clone()], true, c.reset, 200_002, 0).is_some());
    assert!(state.accounts[&c.identity].recovery_allowed);
    assert_eq!(state.next_global_at_ms, 0);
}

#[test]
fn local_resynchronization_keeps_auth_history_and_other_account_guards() {
    let mut state = Snapshot::default();
    let c = item();
    let mut other = c.clone();
    other.identity = "b".repeat(64);
    let blocked = Account {
        auth_blocked: true,
        last_status: Some("auth_required".into()),
        backoff_until_ms: Some(9_000_000),
        ..Account::default()
    };
    state.accounts.insert(c.identity.clone(), blocked.clone());
    state.accounts.insert(
        other.identity.clone(),
        Account {
            auth_blocked: true,
            last_status: Some("rate_limited".into()),
            backoff_until_ms: Some(8_000_000),
            ..Account::default()
        },
    );
    state.next_global_at_ms = 7_000_000;
    plan(&mut state, &[c.clone(), other.clone()], None, 200_000, 0, 0);
    assert_eq!(state.accounts[&c.identity].last_status, blocked.last_status);
    assert_eq!(
        state.accounts[&c.identity].backoff_until_ms,
        blocked.backoff_until_ms
    );
    grant_recovery(state.accounts.get_mut(&c.identity).unwrap()).unwrap();
    assert_eq!(state.accounts[&c.identity].backoff_until_ms, None);
    assert!(!state.accounts[&other.identity].recovery_allowed);
    assert_eq!(
        state.accounts[&other.identity].backoff_until_ms,
        Some(8_000_000)
    );
    assert_eq!(state.next_global_at_ms, 7_000_000);
}

#[test]
fn preparation_evidence_does_not_confuse_auth_validation_or_uncertain_transport() {
    let probe = result(serde_json::json!({"status":"unavailable","runtime_stage":"probe","runtime_reason":"missing_dependency"})).unwrap();
    assert!(local_preparation_failed(&probe));
    let denied = result(serde_json::json!({"status":"auth_required","stage":"profile"})).unwrap();
    assert!(!local_preparation_failed(&denied));
    let ambiguous = result(
        serde_json::json!({"status":"unavailable","runtime_stage":"execute","runtime_reason":"timeout"}),
    );
    assert!(!local_preparation_failed(ambiguous.as_ref().unwrap()));
    let mut state = enabled();
    let c = item();
    finish(&mut state, &c.identity, c.reset, 200_000, &ambiguous);
    assert!(state.accounts[&c.identity].unknown);
    assert!(grant_recovery(state.accounts.get_mut(&c.identity).unwrap()).is_err());
}
fn result(value: serde_json::Value) -> Result<OnlineQuotaResult, String> {
    Ok(serde_json::from_value(value).unwrap())
}

#[test]
fn manual_admission_reports_the_gate_and_shared_retry_without_dispatch() {
    let mut s = enabled();
    let mut c = item();
    let mut a = Account::default();
    a.auth_blocked = true;
    a.backoff_until_ms = Some(700_000);
    s.next_global_at_ms = 800_000;
    s.accounts.insert(c.identity.clone(), a);
    let blocked = dispatch_blocker(&s, &c, &[c.clone()], false, c.reset, 200_000, 0).unwrap();
    assert_eq!(blocked.status, OnlineStatus::AuthRequired);
    assert_eq!(blocked.stage.as_deref(), Some("scheduler"));
    assert_eq!(blocked.reason.as_deref(), Some("auth_required"));
    assert_eq!(blocked.retry_at_ms, Some(800_000));
    assert_eq!(blocked.wakeup_effect, None); // No POST was attempted.
    s.accounts.get_mut(&c.identity).unwrap().recovery_allowed = true;
    c.capability = "auth_required".into();
    let waiting = dispatch_blocker(&s, &c, &[c.clone()], false, c.reset, 200_000, 0).unwrap();
    assert_eq!(waiting.status, OnlineStatus::Cooldown);
    assert_eq!(waiting.reason.as_deref(), Some("backoff_cooldown"));
    assert_eq!(waiting.retry_at_ms, Some(800_000));
    assert!(dispatch_blocker(&s, &c, &[c.clone()], false, c.reset, 800_000, 0).is_none());
    s.accounts.get_mut(&c.identity).unwrap().unknown = true;
    let unknown = dispatch_blocker(&s, &c, &[c.clone()], false, c.reset, 900_000, 0).unwrap();
    assert_eq!(unknown.reason.as_deref(), Some("outcome_unknown"));
    assert_eq!(unknown.wakeup_effect, None);
    c.running = true;
    assert_eq!(dispatch_blocker(&s, &c, &[c.clone()], false, c.reset, 900_000, 0).unwrap().reason.as_deref(), Some("cli_active"));
}

#[test]
fn plan_is_stable_across_ticks_and_page_unmount_has_no_input() {
    let mut s = enabled();
    let c = item();
    assert!(plan(&mut s, &[c.clone()], Some(80), 200_000, 0, 123).is_none());
    let at = s.accounts[&c.identity].scheduled_at_ms.unwrap();
    assert!(plan(&mut s, &[c.clone()], Some(80), 210_000, 0, 400_000).is_none());
    assert_eq!(s.accounts[&c.identity].scheduled_at_ms, Some(at));
    // There is no page/visibility/mount input; one plan remains ready once.
    assert!(plan(&mut s, &[c], Some(80), at, 0, 7).is_some());
    s.config.enabled = false;
    assert!(plan(&mut s, &[item()], Some(80), at + 1, 0, 7).is_none());
}
#[test]
fn time_windows_include_cross_midnight() {
    let mut c = Config::default();
    c.start_minute = 1260;
    c.end_minute = 120;
    assert!(c.within(1300));
    assert!(c.within(119));
    assert!(!c.within(120));
    assert!(!c.within(900));
    c.start_minute = 120;
    assert!(c.within(900));
}
#[test]
fn scope_change_pauses_but_current_slot_change_keeps_authorization() {
    let mut s = enabled();
    let mut c = item();
    c.account_id = "b".repeat(32);
    plan(&mut s, &[c.clone()], Some(80), 200_000, 0, 0);
    assert_eq!(s.status, "waiting");
    c.identity = "b".repeat(64);
    assert!(plan(&mut s, &[c], Some(80), 400_000, 0, 0).is_none());
    assert_eq!(s.status, "scope_changed");
}
#[test]
fn running_cli_weekly_gate_exclusion_and_unsupported_transport_hold() {
    let mut s = enabled();
    let mut c = item();
    c.running = true;
    plan(&mut s, &[c.clone()], Some(30), 200_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "cli_active");
    c.running = false;
    c.weekly = Some(95);
    plan(&mut s, &[c.clone()], Some(30), 200_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "low_7d_quota");
    c.weekly = Some(20);
    c.capability = "transport_unsupported".into();
    plan(&mut s, &[c.clone()], Some(30), 200_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "capability_blocked");
    s.config.excluded_identities = vec![c.identity.clone()];
    plan(&mut s, &[c.clone()], Some(30), 200_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "disabled_by_user");
}
#[test]
fn idle_settlement_is_once_and_waits_for_main_account() {
    let mut s = enabled();
    let c = item();
    let mut a = Account::default();
    a.unused_streak = 1;
    a.woken_window_reset_sec = c.reset;
    s.accounts.insert(c.identity.clone(), a);
    assert!(plan(&mut s, &[c.clone()], Some(80), 200_000, 0, 0).is_none());
    assert_eq!(s.accounts[&c.identity].unused_streak, 2);
    assert_eq!(s.accounts[&c.identity].decision, "standby_idle");
    plan(&mut s, &[c.clone()], Some(30), 200_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].scheduled_at_ms, Some(290_000));
    plan(&mut s, &[c.clone()], Some(30), 205_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].unused_streak, 2);
}
#[test]
fn auth_stays_blocked_until_explicit_one_attempt_recovery() {
    let mut s = enabled();
    let mut c = item();
    finish(
        &mut s,
        &c.identity,
        c.reset,
        200_000,
        &result(serde_json::json!({"status":"auth_required"})),
    );
    plan(&mut s, &[c.clone()], Some(30), 500_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "auth_blocked");
    s.config.enabled = false;
    s.config.enabled = true;
    plan(&mut s, &[c.clone()], Some(30), 500_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "auth_blocked");
    grant_recovery(s.accounts.get_mut(&c.identity).unwrap()).unwrap();
    assert_eq!(s.accounts[&c.identity].backoff_until_ms, None);
    c.capability = "auth_required".into(); // stale local expiry is not a network verdict
    plan(&mut s, &[c.clone()], Some(30), 500_000, 0, 0);
    assert_eq!(s.accounts[&c.identity].decision, "scheduled");
    // Failed controlled recovery consumes its one-attempt grant and blocks again.
    let a = s.accounts.get_mut(&c.identity).unwrap();
    a.recovery_allowed = false;
    finish(
        &mut s,
        &c.identity,
        c.reset,
        510_000,
        &result(serde_json::json!({"status":"auth_required"})),
    );
    assert!(s.accounts[&c.identity].auth_blocked);
    assert!(!s.accounts[&c.identity].recovery_allowed);

    // Recovery cannot erase an ambiguous/429 delay or the shared dispatch gap.
    s.next_global_at_ms = 4_000_000;
    let a = s.accounts.get_mut(&c.identity).unwrap();
    a.last_status = Some("rate_limited".into());
    a.backoff_until_ms = Some(4_000_000);
    grant_recovery(a).unwrap();
    assert_eq!(a.backoff_until_ms, Some(4_000_000));
    assert_eq!(s.next_global_at_ms, 4_000_000);
    let a = s.accounts.get_mut(&c.identity).unwrap();
    a.recovery_allowed = false;
    a.unknown = true;
    assert_eq!(grant_recovery(a).unwrap_err(), "wakeup.outcomeUnknown");
    assert!(!a.recovery_allowed);
}

#[test]
fn route_projection_rejects_unsupported_protocol_auth_and_url_parts() {
    assert_eq!(
        route_capability("http://127.0.0.1:8080", false),
        "http_connect"
    );
    assert_eq!(route_capability("127.0.0.1:8080", true), "http_connect");
    for proxy in [
        "https://127.0.0.1:8080",
        "socks5://127.0.0.1:8080",
        "http://user:pass@localhost:8080",
        "http://localhost:0",
        "http://localhost/path",
        "http://localhost/?route=1",
    ] {
        assert_eq!(route_capability(proxy, false), "transport_unsupported");
    }
}
#[test]
fn unknown_outcome_never_automatically_replays_and_rate_limit_sets_global_budget() {
    let mut s = enabled();
    let c = item();
    finish(
        &mut s,
        &c.identity,
        c.reset,
        200_000,
        &Err("fake interrupted transport".into()),
    );
    assert!(plan(&mut s, &[c.clone()], Some(30), 9_000_000, 0, 0).is_none());
    assert_eq!(s.accounts[&c.identity].decision, "outcome_unknown");
    s.accounts.clear();
    finish(
        &mut s,
        &c.identity,
        c.reset,
        200_000,
        &result(serde_json::json!({"status":"rate_limited","retry_at_ms":4_000_000})),
    );
    assert_eq!(s.next_global_at_ms, 4_000_000);
    assert_eq!(s.accounts[&c.identity].backoff_until_ms, Some(4_000_000));
}

#[test]
fn unknown_requires_a_fresh_trusted_future_window_even_when_disabled() {
    let mut s = enabled();
    let mut c = item();
    let mut a = Account::default();
    a.unknown = true;
    a.auth_blocked = true;
    a.last_attempt_at_ms = Some(200_000);
    a.scheduled_for_reset_sec = Some(100);
    a.last_status = Some("outcome_unknown".into());
    s.accounts.insert(c.identity.clone(), a);
    c.reset = Some(19_000);
    c.inferred = false;
    // A future local estimate and an old server observation both keep the guard.
    plan(&mut s, &[c.clone()], Some(30), 210_000, 0, 0);
    assert!(s.accounts[&c.identity].unknown);
    assert_eq!(s.accounts[&c.identity].scheduled_for_reset_sec, Some(100));
    c.trusted_observed_at_ms = Some(199_999);
    plan(&mut s, &[c.clone()], Some(30), 210_000, 0, 0);
    assert!(s.accounts[&c.identity].unknown);
    c.trusted_observed_at_ms = Some(200_001);
    s.config.enabled = false;
    assert!(plan(&mut s, &[c.clone()], Some(30), 210_000, 0, 0).is_none());
    let a = &s.accounts[&c.identity];
    assert!(!a.unknown);
    assert_eq!(a.last_woken_for_reset_sec, Some(100));
    assert_eq!(a.woken_window_reset_sec, Some(19_000));
    assert!(a.auth_blocked); // Ordinary server GET/passive evidence cannot authorize messages.
}
#[test]
fn confirmed_window_is_idempotent_and_seven_day_only_is_not_confirmation() {
    let mut s = enabled();
    let c = item();
    finish(
        &mut s,
        &c.identity,
        c.reset,
        200_000,
        &result(
            serde_json::json!({"status":"updated","updated_windows":["7d"],"wakeup_effect":"quota_observed"}),
        ),
    );
    assert_eq!(s.accounts[&c.identity].last_woken_for_reset_sec, None);
    finish(
        &mut s,
        &c.identity,
        c.reset,
        200_000,
        &result(
            serde_json::json!({"status":"updated","updated_windows":["5h"],"wakeup_effect":"new_5h_confirmed","wakeup_5h_reset_at":19000}),
        ),
    );
    assert_eq!(s.accounts[&c.identity].last_woken_for_reset_sec, c.reset);
    assert!(plan(&mut s, &[c.clone()], Some(30), 300_000, 0, 0).is_none());
    assert_eq!(s.accounts[&c.identity].decision, "already_woken");
}
#[test]
fn durable_dispatch_recovers_unknown_and_corruption_never_enables_defaults() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-{}",
        super::super::new_id().unwrap()
    ));
    super::super::private::directory(&dir).unwrap();
    let path = dir.join("scheduler.json");
    let mut s = enabled();
    let mut a = Account::default();
    a.decision = "running".into();
    a.unknown = true;
    a.last_attempt_at_ms = Some(200_000);
    s.accounts.insert("a".repeat(64), a);
    persist(&path, &s).unwrap();
    let restarted = read_disk(&path).unwrap();
    assert!(restarted.accounts[&"a".repeat(64)].unknown);
    assert_eq!(
        restarted.accounts[&"a".repeat(64)].last_status.as_deref(),
        Some("outcome_unknown")
    );
    super::super::private::write(&path, br#"{"schema":1,"enabled":true}"#).unwrap();
    assert!(read_disk(&path).is_err());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn schema_rejects_invalid_scope_config_and_unbounded_migration() {
    let mut s = enabled();
    assert!(s.valid());
    s.config.start_minute = 1500;
    assert!(!s.valid());
    s.config.start_minute = 480;
    let mut route_blocked = Account::default();
    route_blocked.capability = "route_required".into();
    route_blocked.decision = "capability_blocked".into();
    s.accounts.insert("b".repeat(64), route_blocked);
    assert!(s.valid());
    s.targets = vec!["not-an-identity".into()];
    assert!(!s.valid());
    assert!(serde_json::from_value::<Migration>(serde_json::json!({"schema":1,"config":Config::default(),"state":{"lastGlobalWakeupAtMs":0,"accounts":{}},"url":"https://invalid.example"})).is_err());
}

#[test]
fn route_unavailable_marks_route_required_and_preserves_recovery_grant() {
    let route_req = result(serde_json::json!({
        "status": "route_unavailable",
        "reason": "route_required",
        "stage": "route"
    }));
    assert!(local_preparation_failed(route_req.as_ref().unwrap()));

    let mut s = enabled();
    let c = item();
    finish(&mut s, &c.identity, c.reset, 200_000, &route_req);
    let acct = &s.accounts[&c.identity];
    assert!(!acct.unknown);
    assert_eq!(acct.capability, "route_required");
    assert_eq!(acct.decision, "capability_blocked");
    assert_eq!(acct.last_status.as_deref(), Some("route_unavailable"));
    assert!(s.valid());
}

fn parking_pair(enabled: bool, writable: bool, active: bool) -> Arc<(Mutex<Inner>, Condvar)> {
    let mut snapshot = Snapshot::default();
    snapshot.config.enabled = enabled;
    Arc::new((
        Mutex::new(Inner {
            snapshot,
            active,
            stopped: false,
            writable,
        }),
        Condvar::new(),
    ))
}

fn spawn_parker(
    pair: &Arc<(Mutex<Inner>, Condvar)>,
) -> (
    std::sync::mpsc::Receiver<(bool, bool, usize)>,
    std::thread::JoinHandle<()>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = pair.clone();
    let handle = std::thread::spawn(move || {
        let (lock, cv) = &*worker;
        let (guard, wakeups) = park_until_runnable(cv, lock.lock().unwrap());
        let _ = tx.send((guard.stopped, worker_runnable(&guard), wakeups));
    });
    (rx, handle)
}

#[test]
fn disabled_owner_parks_without_periodic_wakeups_until_configured() {
    let pair = parking_pair(false, true, false);
    assert!(!worker_runnable(&pair.0.lock().unwrap()));
    let (rx, handle) = spawn_parker(&pair);
    // No timeout-driven polling: a disabled owner stays parked indefinitely.
    assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
    // A notify that does not change readiness is consumed and the owner parks again.
    pair.1.notify_all();
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    pair.0.lock().unwrap().snapshot.config.enabled = true;
    pair.1.notify_all();
    let (stopped, runnable, wakeups) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!stopped);
    assert!(runnable);
    assert!((1..10).contains(&wakeups));
    handle.join().unwrap();
}

#[test]
fn busy_or_unwritable_owner_parks_and_stop_releases_it() {
    for (writable, active) in [(false, false), (true, true)] {
        let pair = parking_pair(true, writable, active);
        assert!(!worker_runnable(&pair.0.lock().unwrap()));
        let (rx, handle) = spawn_parker(&pair);
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        pair.0.lock().unwrap().stopped = true;
        pair.1.notify_all();
        let (stopped, runnable, _) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(stopped);
        assert!(!runnable);
        handle.join().unwrap();
    }
    // An enabled, writable, idle owner never parks.
    let pair = parking_pair(true, true, false);
    let (lock, cv) = &*pair;
    let (_guard, wakeups) = park_until_runnable(cv, lock.lock().unwrap());
    assert_eq!(wakeups, 0);
}

fn route_context(app_data_dir: Option<PathBuf>) -> ProxyContext {
    let mut relay_cfg: crate::identities::orchestrator::config::SmartRelayConfig =
        Default::default();
    relay_cfg
        .slot_proxies
        .insert("slot-b".into(), "http://slot.invalid:8080".into());
    relay_cfg.max_same_exit_concurrency = 1;
    ProxyContext {
        app_data_dir,
        relay_cfg,
        claude_dir_proxy: Some("http://home.invalid:8080".into()),
    }
}

#[test]
fn candidate_route_projection_never_scans_browsers_and_dispatch_scans_once() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-route-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(dir.join("browser")).unwrap();
    let ctx = route_context(Some(dir.clone()));
    let scans = std::cell::Cell::new(0usize);
    let mut scan = |_: &Path| {
        scans.set(scans.get() + 1);
        Vec::<(String, PathBuf)>::new()
    };
    // Readiness projection for N candidates is pure: slot > summary > ~/.claude.
    assert_eq!(
        effective_route(&ctx, "current", "slot-b", Some("http://summary.invalid:8080")),
        ("http://slot.invalid:8080".to_string(), false)
    );
    assert_eq!(
        effective_route(&ctx, "current", "slot-c", Some(" http://summary.invalid:8080 ")),
        ("http://summary.invalid:8080".to_string(), false)
    );
    assert_eq!(
        effective_route(&ctx, "current", "current", None),
        ("http://home.invalid:8080".to_string(), false)
    );
    assert_eq!(
        effective_route(&ctx, "slot-b", "current", None),
        ("http://slot.invalid:8080".to_string(), false)
    );
    assert_eq!(scans.get(), 0);
    // Dispatch-time cap check performs exactly one browser snapshot.
    let idle = RouteView {
        active_id: "current",
        cli_running: false,
        current_proxy: None,
        busy_slots: vec![],
    };
    assert!(!exit_capped(&ctx, &idle, "http://slot.invalid:8080", &mut scan));
    assert_eq!(scans.get(), 1);
    let busy = RouteView {
        active_id: "current",
        cli_running: true,
        current_proxy: None,
        busy_slots: vec![("slot-b", None)],
    };
    assert!(exit_capped(&ctx, &busy, "http://home.invalid:8080", &mut scan));
    assert_eq!(scans.get(), 2);
    // Without a browser root there is nothing to scan at all.
    let no_root = route_context(None);
    assert!(!exit_capped(&no_root, &idle, "http://slot.invalid:8080", &mut scan));
    assert_eq!(scans.get(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rate_limit_wakeup_propagates_clamped_cooldown_and_rotation_tick() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-rl-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let rec_id = "0123456789abcdef0123456789abcdef";
    let now_sec = 1_760_000_000u64;

    // Clamps retry_at earlier than now + 60 up to now + 60, bumps tick, and cleans "current".
    let mut initial = crate::identities::orchestrator::load_config(&dir);
    initial.cooldown_until_sec.insert("current".into(), now_sec + 300);
    initial.rotation_tick.insert(rec_id.into(), 2);
    crate::identities::orchestrator::save_config(&dir, &initial).unwrap();

    propagate_rate_limit_cooldown_in(&dir, "current", Some((now_sec + 500) * 1000), now_sec * 1000)
        .unwrap();
    propagate_rate_limit_cooldown_in(&dir, rec_id, Some((now_sec + 10) * 1000), now_sec * 1000)
        .unwrap();
    let after_clamp = crate::identities::orchestrator::load_config(&dir);
    assert!(!after_clamp.cooldown_until_sec.contains_key("current"));
    assert_eq!(after_clamp.cooldown_until_sec.get(rec_id).copied(), Some(now_sec + 60));
    assert_eq!(after_clamp.rotation_tick.get(rec_id).copied(), Some(3));

    // When retry_at is absent, defaults to 900s and keeps monotonic max cooldown & tick.
    propagate_rate_limit_cooldown_in(&dir, rec_id, None, now_sec * 1000).unwrap();
    let after_default = crate::identities::orchestrator::load_config(&dir);
    assert_eq!(after_default.cooldown_until_sec.get(rec_id).copied(), Some(now_sec + 900));
    assert_eq!(after_default.rotation_tick.get(rec_id).copied(), Some(4));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn proxy_context_load_in_uses_proxy_baseline_instead_of_active_slot_override() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-base-{}-{}",
        std::process::id(),
        now_ms()
    ));
    let home = dir.join("home");
    let vault = dir.join("identity-vault");
    std::fs::create_dir_all(home.join(".claude")).unwrap();

    // Live ~/.claude/settings.json temporarily reflects active account A's :7901 override,
    // while SQLite state.proxy_baseline preserves the true global baseline :7899.
    std::fs::write(
        home.join(".claude/settings.json"),
        br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7901","HTTPS_PROXY":"http://127.0.0.1:7901"}}"#,
    )
    .unwrap();
    let db = crate::identities::database::Database::open(&vault).unwrap();
    let baseline_json = serde_json::json!({
        "settings_env": {"HTTP_PROXY": "http://127.0.0.1:7899", "HTTPS_PROXY": "http://127.0.0.1:7899"},
        "settings_local_env": null,
        "applied_slot_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "applied_proxy": "http://127.0.0.1:7901"
    })
    .to_string();
    db.set_state("proxy_baseline", &baseline_json).unwrap();
    drop(db);

    let ctx = ProxyContext::load_in(Some(dir.clone()), Some(&home));
    assert_eq!(
        ctx.claude_dir_proxy.as_deref(),
        Some("http://127.0.0.1:7899")
    );
    // Unpinned account B must route through baseline :7899 instead of bleeding into active :7901!
    assert_eq!(
        effective_route(
            &ctx,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            None,
        ),
        ("http://127.0.0.1:7899".to_string(), false)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exit_cap_deduplicates_owner_and_ignores_candidate_own_bound_browser() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-owner-{}-{}",
        std::process::id(),
        now_ms()
    ));
    let app = dir.join("app");
    let vault = app.join("identity-vault");
    let browser_root = app.join("browser");
    let slot_a = "11111111111111111111111111111111";
    let rec_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let rec_b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    let scope_a = browser_root.join("contexts").join(slot_a);
    let profile_a = scope_a.join("profile");
    std::fs::create_dir_all(&profile_a).unwrap();
    let mut browser_cfg = crate::browser::config::Config::default();
    browser_cfg.proxy = "http://127.0.0.1:7899".into();
    crate::browser::config::save(&scope_a, &browser_cfg).unwrap();

    let db = crate::identities::database::Database::open(&vault).unwrap();
    db.connection
        .execute(
            "INSERT INTO identities(id,name,archive,saved_at,bytes,policy,empty,account_key) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            rusqlite::params![
                rec_a,
                "Acct A",
                "a.baga",
                1i64,
                1i64,
                serde_json::to_string(&crate::identities::Policy::default()).unwrap(),
                0i64,
                "u-a",
            ],
        )
        .unwrap();
    db.connection
        .execute(
            "INSERT INTO browser_bindings(identity,slot,seed) VALUES(?1,?2,?3)",
            rusqlite::params![rec_a, slot_a, 1u32],
        )
        .unwrap();
    drop(db);

    let mut relay_cfg = crate::identities::orchestrator::SmartRelayConfig::default();
    relay_cfg.max_same_exit_concurrency = 1;
    relay_cfg.slot_proxies.insert(rec_a.into(), "http://127.0.0.1:7899".into());
    relay_cfg.slot_proxies.insert(rec_b.into(), "http://127.0.0.1:7899".into());
    crate::identities::orchestrator::save_config(&app, &relay_cfg).unwrap();

    let ctx = ProxyContext::load_in(Some(app.clone()), None);
    let view = RouteView {
        active_id: rec_a,
        cli_running: false,
        current_proxy: None,
        busy_slots: vec![],
    };
    let mut scan = |_root: &Path| vec![(slot_a.to_string(), profile_a.clone())];

    // Candidate rec_a owns slot_a -> its own bound browser MUST NOT self-block its 5h wakeup.
    assert!(!exit_capped_for_candidate(
        &ctx,
        &view,
        Some(rec_a),
        "http://127.0.0.1:7899",
        &mut scan,
    ));
    // Candidate rec_b does NOT own slot_a -> blocked by rec_a's running browser on :7899.
    assert!(exit_capped_for_candidate(
        &ctx,
        &view,
        Some(rec_b),
        "http://127.0.0.1:7899",
        &mut scan,
    ));

    // When rec_a's CLI AND rec_a's bound browser are BOTH active on :7899, they count as 1 identity (not 2).
    let mut relay_cfg2 = relay_cfg.clone();
    relay_cfg2.max_same_exit_concurrency = 2;
    crate::identities::orchestrator::save_config(&app, &relay_cfg2).unwrap();
    let ctx2 = ProxyContext::load_in(Some(app.clone()), None);
    let view_cli = RouteView {
        active_id: rec_a,
        cli_running: true,
        current_proxy: Some("http://127.0.0.1:7899"),
        busy_slots: vec![],
    };
    assert!(!exit_capped_for_candidate(
        &ctx2,
        &view_cli,
        Some(rec_b),
        "http://127.0.0.1:7899",
        &mut scan,
    ));

    // Empty/whitespace current_proxy or busy_slots summary_proxy MUST fall back to claude_dir_proxy.
    let mut ctx_blank = ProxyContext {
        app_data_dir: None,
        relay_cfg: crate::identities::orchestrator::SmartRelayConfig::default(),
        claude_dir_proxy: Some("http://127.0.0.1:7899".into()),
    };
    ctx_blank.relay_cfg.max_same_exit_concurrency = 1;
    let view_blank_cli = RouteView {
        active_id: rec_a,
        cli_running: true,
        current_proxy: Some("   "),
        busy_slots: vec![],
    };
    let mut no_browsers = |_root: &Path| Vec::new();
    assert!(
        exit_capped_for_candidate(
            &ctx_blank,
            &view_blank_cli,
            Some(rec_b),
            "http://127.0.0.1:7899",
            &mut no_browsers,
        ),
        "blank current_proxy must fall back to claude_dir_proxy :7899 and cap other candidate"
    );
    let view_blank_slot = RouteView {
        active_id: rec_a,
        cli_running: false,
        current_proxy: None,
        busy_slots: vec![(rec_a, Some(""))],
    };
    assert!(
        exit_capped_for_candidate(
            &ctx_blank,
            &view_blank_slot,
            Some(rec_b),
            "http://127.0.0.1:7899",
            &mut no_browsers,
        ),
        "empty busy_slots summary_proxy must fall back to claude_dir_proxy :7899 and cap other candidate"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rate_limit_wakeup_propagates_sunk_order_in_sink_to_end_mode() {
    let dir = std::env::temp_dir().join(format!(
        "claude-local-wakeup-sink-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let rec_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let rec_b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let now_sec = 1_760_000_000u64;

    let mut cfg = crate::identities::orchestrator::SmartRelayConfig::default();
    cfg.rate_limit_mode = "sink_to_end".into();
    cfg.sunk_order.insert(rec_a.into(), 1);
    cfg.sunk_order.insert(rec_b.into(), 2);
    crate::identities::orchestrator::save_config(&dir, &cfg).unwrap();

    propagate_rate_limit_cooldown_in(&dir, rec_a, Some((now_sec + 300) * 1000), now_sec * 1000)
        .unwrap();
    let after = crate::identities::orchestrator::load_config(&dir);
    assert_eq!(after.sunk_order.get(rec_b).copied(), Some(2));
    assert_eq!(after.sunk_order.get(rec_a).copied(), Some(3));
    assert_eq!(after.cooldown_until_sec.get(rec_a).copied(), Some(now_sec + 300));

    let _ = std::fs::remove_dir_all(&dir);
}
