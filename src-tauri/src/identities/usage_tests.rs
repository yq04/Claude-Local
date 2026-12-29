// [INPUT]: Synthetic usage fragments and isolated temporary files/SQLite ledgers.
// [OUTPUT]: Synthetic regressions for conserved all/unknown scopes, immutable historical ownership, proven session evidence, live registration, login windows, parser migration and DST calendars.
// [POS]: Unit tests for identities::usage; never touches the user's Claude profile or identity vault.
// [PROTOCOL]: Keep all fixtures synthetic and scoped to temporary directories.
use super::usage::{self, Counts, Event};
use rusqlite::OptionalExtension;
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(label: &str) -> PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("claude-local-usage-{label}-{id}"));
    super::private::directory(&path).unwrap();
    path
}
fn event(key: &str, ts: u64, counts: Counts) -> Event {
    Event {
        event_key: key.into(),
        message_key: None,
        session_key: None,
        session_start: None,
        ts,
        ts_ms: Some(ts.saturating_mul(1000)),
        duration_ms: None,
        request_start_ms: None,
        model: "sonnet".into(),
        effort: String::new(),
        stop_reason: String::new(),
        tool_count: 0,
        speed: String::new(),
        source_kind: "main".into(),
        counts,
        account: None,
        weak: false,
        sidechain: false,
    }
}

#[test]
fn stream_duplicates_merge_by_component_max_and_are_globally_idempotent() {
    let dir = temp_dir("dedup");
    let conn = usage::open_ledger(&dir.join("usage.sqlite")).unwrap();
    let first = Counts {
        input: 100,
        output: 20,
        creation: 30,
        read: 40,
        reasoning: Some(5),
    };
    let later = Counts {
        input: 100,
        output: 24,
        creation: 10,
        read: 42,
        reasoning: Some(7),
    };
    let mut events = HashMap::new();
    events.insert("stable-hash".into(), event("stable-hash", 100, first));
    usage::persist_scan(&conn, events, &[(1, Some("opaque-account".into()))], &[]).unwrap();
    let mut events = HashMap::new();
    events.insert("stable-hash".into(), event("stable-hash", 101, later));
    usage::persist_scan(&conn, events, &[(1, Some("opaque-account".into()))], &[]).unwrap();
    let mut replay = HashMap::new();
    replay.insert("stable-hash".into(), event("stable-hash", 101, later));
    usage::persist_scan(&conn, replay, &[(1, Some("opaque-account".into()))], &[]).unwrap();
    let row: (i64, i64, i64, i64, Option<i64>, i64) = conn
        .query_row(
            "SELECT input,output,creation,cache_read,reasoning,COUNT(*) FROM events",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(row, (100, 24, 30, 42, Some(7), 1));
    drop(conn);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_identity_window_stays_unattributed_even_after_a_later_boundary() {
    let dir = temp_dir("window");
    let conn = usage::open_ledger(&dir.join("usage.sqlite")).unwrap();
    let counts = Counts {
        input: 10,
        output: 3,
        creation: 0,
        read: 2,
        reasoning: None,
    };
    let mut events = HashMap::new();
    events.insert("old-event".into(), event("old-event", 100, counts));
    usage::persist_scan(&conn, events, &[], &[]).unwrap();
    let mut replay = HashMap::new();
    replay.insert("old-event".into(), event("old-event", 100, counts));
    usage::persist_scan(&conn, replay, &[(50, Some("later-account".into()))], &[]).unwrap();
    let owner: Option<String> = conn
        .query_row("SELECT account_key FROM events", [], |r| r.get(0))
        .unwrap();
    assert_eq!(owner, None);
    drop(conn);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn explicit_reasoning_is_optional_and_is_not_added_to_total() {
    let without = Counts::from_usage(
        &json!({"input_tokens":2,"output_tokens":5,"cache_read_input_tokens":3}),
    )
    .unwrap();
    let explicit=Counts::from_usage(&json!({"input_tokens":2,"output_tokens":5,"reasoning_tokens":4,"cache_read_input_tokens":3})).unwrap();
    assert_eq!(without.reasoning, None);
    assert_eq!(explicit.reasoning, Some(4));
    assert_eq!(without.input + without.output + without.read, 10);
    assert_eq!(explicit.input + explicit.output + explicit.read, 10);
}

#[test]
fn parser_skips_bad_lines_and_hashes_request_identifiers_before_persistence() {
    let dir = temp_dir("parse");
    let path = dir.join("fake-session.jsonl");
    let mut f = fs::File::create(&path).unwrap();
    writeln!(f, "not json").unwrap();
    writeln!(f,"{{\"type\":\"assistant\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"requestId\":\"synthetic-request\",\"message\":{{\"id\":\"synthetic-message\",\"model\":\"claude-sonnet-4\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":2}}}}}}").unwrap();
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    usage::parse_file(&path, "synthetic-session-hash", &mut events, &mut warnings).unwrap();
    assert_eq!(events.len(), 1);
    let stored_key = events.keys().next().unwrap();
    assert!(!stored_key.contains("synthetic-request"));
    assert!(!stored_key.contains("synthetic-message"));
    assert!(warnings.contains(&"invalid_records".into()));
    drop(f);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parser_streams_large_files_and_refuses_links() {
    let dir = temp_dir("bounds");
    let large = dir.join("large.jsonl");
    let mut f = fs::File::create(&large).unwrap();
    writeln!(f,"{{\"type\":\"assistant\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"requestId\":\"req\",\"message\":{{\"id\":\"msg\",\"usage\":{{\"input_tokens\":1}}}}}}").unwrap();
    f.set_len(70 * 1024 * 1024).unwrap();
    drop(f);
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    assert!(usage::parse_file(&large, "large-session", &mut events, &mut warnings).is_some());
    assert_eq!(events.len(), 1);
    let link = dir.join("linked.jsonl");
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&large, &link).is_ok();
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&large, &link).is_ok();
    if linked {
        assert!(usage::parse_file(&link, "linked-session", &mut events, &mut warnings).is_none());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parser_uses_message_identity_without_request_id_and_rejects_synthetic_usage() {
    let dir = temp_dir("fallback");
    let path = dir.join("session.jsonl");
    let mut f = fs::File::create(&path).unwrap();
    for out in [2, 9] {
        writeln!(f,"{{\"type\":\"assistant\",\"sessionId\":\"sess\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"message\":{{\"id\":\"same-message\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":{out}}}}}}}").unwrap();
    }
    writeln!(f,"{{\"type\":\"assistant\",\"timestamp\":\"2026-01-02T03:04:06Z\",\"requestId\":\"synthetic\",\"message\":{{\"id\":\"fake\",\"model\":\"<synthetic>\",\"usage\":{{\"input_tokens\":999}}}}}}").unwrap();
    drop(f);
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    usage::parse_file(&path, "file-session-hash", &mut events, &mut warnings).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events.values().next().unwrap().counts.output, 9);
    assert!(events.keys().all(|key| !key.contains("same-message")));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parent_message_beats_sidechain_replay_with_larger_cached_counts() {
    let dir = temp_dir("sidechain");
    let conn = usage::open_ledger(&dir.join("usage.sqlite")).unwrap();
    let message_key = "hashed-message".to_string();
    let mut parent = event(
        "parent-request",
        100,
        Counts {
            input: 2,
            output: 20,
            creation: 0,
            read: 0,
            reasoning: None,
        },
    );
    parent.message_key = Some(message_key.clone());
    let mut replay = event(
        "replay-request",
        101,
        Counts {
            input: 2,
            output: 50,
            creation: 0,
            read: 0,
            reasoning: None,
        },
    );
    replay.message_key = Some(message_key);
    replay.sidechain = true;
    let mut events = HashMap::new();
    events.insert(parent.event_key.clone(), parent);
    events.insert(replay.event_key.clone(), replay);
    usage::persist_scan(&conn, events, &[(1, Some("account".into()))], &[]).unwrap();
    let row: (i64, i64) = conn
        .query_row("SELECT COUNT(*),SUM(output) FROM events", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(row, (1, 20));
    drop(conn);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn offset_day_bucket_uses_the_supplied_local_utc_offset() {
    let ts = 1_767_225_600; // 2026-01-01 00:00 UTC
    assert_eq!(usage::day_label(ts, 0), "2026-01-01");
    assert_eq!(usage::day_label(ts, -300), "2025-12-31");
}

#[test]
fn aggregate_filters_keep_account_and_unattributed_totals_global_and_ignore_removed_accounts() {
    let dir = temp_dir("aggregate");
    let vault = dir.join("vault");
    super::private::directory(&vault).unwrap();
    let home = dir.join("home");
    super::private::directory(&home).unwrap();
    let db_path = vault.join("identities.sqlite");
    super::private::create(&db_path)
        .unwrap()
        .sync_all()
        .unwrap();
    let index = rusqlite::Connection::open(&db_path).unwrap();
    index.execute_batch("CREATE TABLE identities(id TEXT,name TEXT,archive TEXT,saved_at INTEGER,bytes INTEGER,policy TEXT,empty INTEGER,account_key TEXT); CREATE TABLE state(key TEXT PRIMARY KEY,value TEXT); CREATE TABLE identity_summaries(id TEXT PRIMARY KEY,summary TEXT);").unwrap();
    let aid = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let bid = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    for (id, name, key, email) in [
        (aid, "Alpha", "acct-a", "a@example.invalid"),
        (bid, "Beta", "acct-b", "b@example.invalid"),
    ] {
        index
            .execute(
                "INSERT INTO identities VALUES(?1,?2,'x',1,0,'{}',0,?3)",
                rusqlite::params![id, name, key],
            )
            .unwrap();
        index
            .execute(
                "INSERT INTO identity_summaries VALUES(?1,?2)",
                rusqlite::params![id, json!({"email":email}).to_string()],
            )
            .unwrap();
    }
    let legacy_id = "cccccccccccccccccccccccccccccccc";
    index
        .execute(
            "INSERT INTO identities VALUES(?1,'Legacy','x',1,0,'{}',0,NULL)",
            [legacy_id],
        )
        .unwrap();
    drop(index);
    let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let c = Counts {
        input: 1,
        output: 0,
        creation: 0,
        read: 0,
        reasoning: None,
    };
    let mut events = HashMap::new();
    for (key, ts) in [
        ("a", t - 1000),
        ("b", t - 900),
        ("u", t - 800),
        ("removed", t - 700),
    ] {
        events.insert(key.into(), event(key, ts, c));
    }
    let boundaries = vec![
        (t - 1100, Some("acct-a".into())),
        (t - 950, Some("acct-b".into())),
        (t - 850, None),
        (t - 750, Some("deleted-account".into())),
    ];
    usage::persist_scan(&conn, events, &boundaries, &[]).unwrap();
    drop(conn);

    let all = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(all.totals.input_tokens, 4); // all includes unresolved and removed owners
    assert_eq!(all.unattributed.input_tokens, 2);
    assert_eq!(
        all.accounts
            .iter()
            .map(|a| a.totals.input_tokens)
            .sum::<u64>(),
        2
    );
    assert!(all
        .accounts
        .iter()
        .any(|a| a.id == legacy_id && a.totals.input_tokens == 0));
    assert_eq!(
        all.accounts
            .iter()
            .find(|a| a.id == aid)
            .unwrap()
            .email
            .as_deref(),
        Some("a@example.invalid")
    );
    let one = usage::read_at(&vault, &home, "all", Some(aid), 0).unwrap();
    assert_eq!(one.totals.input_tokens, 1);
    assert_eq!(one.unattributed.input_tokens, 2); // independent of account filter
    assert_eq!(
        one.accounts
            .iter()
            .map(|a| a.totals.input_tokens)
            .sum::<u64>(),
        2
    );
    let unknown = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(unknown.totals.input_tokens, 2);
    assert_eq!(
        unknown
            .daily
            .iter()
            .map(|d| d.totals.input_tokens)
            .sum::<u64>(),
        2
    );
    // A statistics read with fallback_name does NOT silently write to meta.
    let in_memory_read =
        usage::read_at_with_fallback(&vault, &home, "all", None, 0, Some("Alpha")).unwrap();
    assert_eq!(in_memory_read.totals.input_tokens, 4);
    let meta_conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let has_meta: Option<String> = meta_conn
        .query_row(
            "SELECT value FROM meta WHERE key='fallback_account_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .unwrap();
    assert_eq!(
        has_meta, None,
        "read() must not auto-seed fallback_account_id into meta"
    );
    drop(meta_conn);

    // Explicit fallback command sets the stable ID in meta.
    let config = usage::set_fallback_account_id(&vault, aid).unwrap();
    assert_eq!(config.fallback_account_id.as_deref(), Some(aid));
    assert_eq!(config.fallback_account_name.as_deref(), Some("Alpha"));

    // An explicit fallback absorbs both unknown and no-longer-mapped owners.
    let assigned =
        usage::read_at_with_fallback(&vault, &home, "all", None, 0, Some("Alpha")).unwrap();
    assert_eq!(assigned.unattributed.requests, 0);
    assert_eq!(assigned.totals.input_tokens, 4);
    assert_eq!(
        assigned
            .accounts
            .iter()
            .find(|a| a.id == aid)
            .unwrap()
            .totals
            .input_tokens,
        3
    );
    assert_eq!(
        assigned
            .daily
            .iter()
            .map(|d| d.totals.input_tokens)
            .sum::<u64>(),
        4
    );
    assert_eq!(
        assigned
            .models
            .iter()
            .map(|m| m.totals.input_tokens)
            .sum::<u64>(),
        4
    );
    // A later name preference cannot silently redirect the saved ID.
    let index = rusqlite::Connection::open(&db_path).unwrap();
    index
        .execute("UPDATE identities SET name='Renamed' WHERE id=?1", [aid])
        .unwrap();
    let assigned =
        usage::read_at_with_fallback(&vault, &home, "all", Some(aid), 0, Some("Beta")).unwrap();
    assert_eq!(assigned.totals.input_tokens, 3);
    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let mut later = HashMap::new();
    later.insert(
        "future-unknown".into(),
        event(
            "future-unknown",
            t - 600,
            Counts {
                input: 7,
                ..Counts::default()
            },
        ),
    );
    usage::persist_scan(&ledger, later, &[], &[]).unwrap();
    drop(ledger);
    let repeated = usage::read_at(&vault, &home, "all", Some(aid), 0).unwrap();
    assert_eq!(repeated.totals.input_tokens, 3);
    assert_eq!(repeated.unattributed.input_tokens, 7);
    assert_eq!(
        usage::read_at(&vault, &home, "all", Some(aid), 0)
            .unwrap()
            .totals
            .input_tokens,
        3
    );
    drop(index);
    drop(all);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn empty_identity_vault_returns_a_readable_empty_snapshot_without_creating_identity_index() {
    let dir = temp_dir("empty");
    let vault = dir.join("new-vault");
    let home = dir.join("home");
    let snapshot = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert!(snapshot.accounts.is_empty());
    assert_eq!(snapshot.totals.total_tokens, 0);
    assert!(!vault.join("identities.sqlite").exists());
    assert!(vault.join("usage.sqlite").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn first_unbound_scan_stays_unknown_then_save_current_starts_a_verified_new_window() {
    let dir = temp_dir("first-bind");
    let vault = dir.join("vault");
    let home = dir.join("home");
    super::private::directory(&vault).unwrap();
    super::private::directory(&home.join(".claude/projects/project")).unwrap();
    let session = home.join(".claude/projects/project/session.jsonl");
    let mut file = fs::File::create(&session).unwrap();
    writeln!(file, "{{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"requestId\":\"old-request\",\"message\":{{\"id\":\"old-message\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":2}}}}}}").unwrap();
    drop(file);

    let first = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(first.tracking_since.is_some(), true);
    assert_eq!(first.unattributed.input_tokens, 2);
    assert!(!vault.join("identities.sqlite").exists());

    let id = "dddddddddddddddddddddddddddddddd";
    let key = vec![7u8; 32];
    let config = json!({"oauthAccount":{"accountUuid":"synthetic-account","organizationUuid":"synthetic-org","emailAddress":"synthetic@example.invalid"}});
    fs::write(home.join(".claude.json"), config.to_string()).unwrap();
    let key_path = vault.join("key.bin");
    let mut key_file = super::private::create(&key_path).unwrap();
    key_file.write_all(&key).unwrap();
    drop(key_file);
    let account_key = super::catalog::account_key(&config, &key).unwrap();
    let db_path = vault.join("identities.sqlite");
    let db_file = super::private::create(&db_path).unwrap();
    db_file.sync_all().unwrap();
    drop(db_file);
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch("CREATE TABLE identities(id TEXT PRIMARY KEY,name TEXT,archive TEXT,saved_at INTEGER,bytes INTEGER,policy TEXT,empty INTEGER,account_key TEXT); CREATE TABLE state(key TEXT PRIMARY KEY,value TEXT); CREATE TABLE identity_summaries(id TEXT PRIMARY KEY,summary TEXT);").unwrap();
    db.execute(
        "INSERT INTO identities VALUES(?1,'Bound','x',1,0,'{}',0,?2)",
        rusqlite::params![id, account_key],
    )
    .unwrap();
    db.execute("INSERT INTO state VALUES('active',?1)", [id])
        .unwrap();
    drop(db);

    // This is the post-commit save_current hook: it verifies the live HMAC and active slot.
    usage::commit_switch_boundary(&vault, &home, Some(&account_key));
    let mut file = fs::OpenOptions::new().append(true).open(&session).unwrap();
    writeln!(file, "{{\"type\":\"assistant\",\"timestamp\":\"2099-01-01T00:00:02Z\",\"requestId\":\"new-request\",\"message\":{{\"id\":\"new-message\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":3}}}}}}").unwrap();
    drop(file);
    let after = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(after.unattributed.input_tokens, 2);
    // This fixture deliberately uses a timestamp far in the future; invalid future
    // records must not inflate visible totals or create a trend bucket.
    assert_eq!(after.totals.input_tokens, 2);
    assert_eq!(
        after
            .daily
            .iter()
            .map(|bucket| bucket.totals.input_tokens)
            .sum::<u64>(),
        2
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn damaged_file_warning_survives_cached_reads_without_double_counting() {
    let dir = temp_dir("damaged-repeat");
    let vault = dir.join("vault");
    let home = dir.join("home");
    super::private::directory(&vault).unwrap();
    let project = home.join(".claude/projects/project");
    super::private::directory(&project).unwrap();
    let path = project.join("damaged.jsonl");
    let mut f = fs::File::create(&path).unwrap();
    writeln!(f,"{{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"requestId\":\"once\",\"message\":{{\"id\":\"one\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":4}}}}}}").unwrap();
    writeln!(f, "not-json").unwrap();
    drop(f);
    let first = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    let second = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert!(first.warnings.contains(&"invalid_records".into()));
    assert!(second.warnings.contains(&"invalid_records".into()));
    assert_eq!(first.unattributed.input_tokens, 4);
    assert_eq!(second.unattributed.input_tokens, 4);
    let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    // A terminated invalid line is permanent in an append-only log: the cursor is cached
    // with a damage flag (so the file is not re-parsed every scan) and the warning replays.
    let (cached, damaged, offset): (i64, i64, i64) = conn
        .query_row(
            "SELECT COUNT(*),COALESCE(MAX(damaged),0),COALESCE(MAX(offset),0) FROM files",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(cached, 1);
    assert_eq!(damaged, 1);
    assert_eq!(offset as u64, fs::metadata(&path).unwrap().len());
    drop(conn);
    // Appending a valid record resumes from the cached cursor and keeps the warning.
    let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(f,"{{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:01Z\",\"requestId\":\"twice\",\"message\":{{\"id\":\"two\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":5}}}}}}").unwrap();
    drop(f);
    let third = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert!(third.warnings.contains(&"invalid_records".into()));
    assert_eq!(third.unattributed.input_tokens, 9);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn incremental_scan_retries_only_an_unterminated_tail_after_append() {
    let dir = temp_dir("append-tail");
    let path = dir.join("session.jsonl");
    let complete = b"{\"type\":\"assistant\",\"timestamp\":\"2026-01-02T03:04:05Z\",\"requestId\":\"one\",\"message\":{\"id\":\"first\",\"model\":\"sonnet\",\"usage\":{\"input_tokens\":2}}}\n";
    let tail = b"{\"type\":\"assistant\",\"timestamp\":\"2026-01-02T03:04:06Z\",\"requestId\":\"two\",\"message\":{\"id\":\"second\",\"model\":\"sonnet\",\"usage\":{";
    let mut file = fs::File::create(&path).unwrap();
    file.write_all(complete).unwrap();
    file.write_all(tail).unwrap();
    drop(file);

    let tag = "synthetic-file-tag";
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    let (_, _, offset, complete_scan) =
        usage::parse_file_from(&path, tag, &mut events, &mut warnings, 0).unwrap();
    assert!(complete_scan);
    assert_eq!(offset, complete.len() as u64);
    assert_eq!(events.len(), 1);

    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"\"input_tokens\":3}}}\n").unwrap();
    drop(file);
    let mut appended = HashMap::new();
    let (_, _, next_offset, complete_scan) =
        usage::parse_file_from(&path, tag, &mut appended, &mut warnings, offset).unwrap();
    assert!(complete_scan);
    assert_eq!(appended.len(), 1);
    assert_eq!(appended.values().next().unwrap().counts.input, 3);
    assert_eq!(next_offset, fs::metadata(&path).unwrap().len());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn trend_bucket_spans_are_hourly_today_and_seven_or_thirty_local_days() {
    let now = 1_767_225_600; // 2026-01-01 00:00 UTC
    let (first, last) = usage::bucket_span("today", now + 13 * 3600 + 17 * 60, 0, None);
    assert_eq!(last - first + 1, 14);
    let (first, last) = usage::bucket_span("yesterday", now + 13 * 3600 + 17 * 60, 0, None);
    assert_eq!(last - first + 1, 24);
    let (first, last) = usage::bucket_span("week", now, 0, None);
    assert_eq!(last - first + 1, 7);
    let (first, last) = usage::bucket_span("month", now, 0, None);
    assert_eq!(last - first + 1, 30);
    let (first, last) = usage::bucket_span("all", now, 0, Some(20_000));
    assert_eq!(first, 20_000);
    assert!(last > first);
}

#[test]
fn oversized_unterminated_tail_keeps_its_boundary_until_a_newline_arrives() {
    let dir = temp_dir("oversized-tail");
    let path = dir.join("session.jsonl");
    fs::write(&path, vec![b'x'; 2 * 1024 * 1024 + 64]).unwrap();
    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    let (_, _, offset, complete) =
        usage::parse_file_from(&path, "oversized", &mut events, &mut warnings, 0).unwrap();
    assert!(complete);
    assert_eq!(offset, 0);
    assert!(warnings.is_empty());
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file).unwrap();
    writeln!(
        file,
        "{}",
        json!({"type":"assistant","timestamp":"2026-01-01T01:00:00Z",
        "requestId":"after-oversized","message":{"id":"after","usage":{"input_tokens":7}}})
    )
    .unwrap();
    drop(file);
    let (_, _, offset, complete) =
        usage::parse_file_from(&path, "oversized", &mut events, &mut warnings, offset).unwrap();
    assert!(!complete);
    assert_eq!(offset, fs::metadata(&path).unwrap().len());
    assert_eq!(events.len(), 1);
    assert!(warnings.contains(&"invalid_records".into()));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cached_ingestion_detects_larger_rewrites_truncation_and_same_size_changes() {
    let dir = temp_dir("cursor-rewrites");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let project = home.join(".claude/projects/project");
    super::private::directory(&project).unwrap();
    let path = project.join("session.jsonl");
    let record = |id: &str, count| {
        format!(
            "{}\n",
            json!({"type":"assistant",
        "timestamp":"2026-01-01T01:00:00Z","requestId":id,
        "message":{"id":id,"usage":{"input_tokens":count}}})
        )
    };
    fs::write(&path, record("first", 2)).unwrap();
    let read = || usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(read().totals.input_tokens, 2);
    fs::write(&path, record("first", 20) + &record("second", 3)).unwrap();
    assert_eq!(
        read().totals.input_tokens,
        23,
        "A larger rewrite must re-read the changed prefix"
    );
    fs::write(&path, record("first", 90)).unwrap();
    assert_eq!(
        read().totals.input_tokens,
        93,
        "Truncation re-reads while preserving ledger history"
    );
    fs::write(&path, record("first", 99)).unwrap();
    assert_eq!(
        read().totals.input_tokens,
        102,
        "Same-size edits must not reuse the old cursor"
    );
    let mut append = fs::OpenOptions::new().append(true).open(&path).unwrap();
    append.write_all(record("third", 7).as_bytes()).unwrap();
    drop(append);
    assert_eq!(read().totals.input_tokens, 109);
    assert_eq!(
        read().totals.input_tokens,
        109,
        "Cache hits must remain idempotent"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_file_cursor_migrates_without_changing_explicit_history_ownership() {
    let dir = temp_dir("legacy-cursor");
    let path = dir.join("usage.sqlite");
    super::private::create(&path).unwrap().sync_all().unwrap();
    let legacy = rusqlite::Connection::open(&path).unwrap();
    legacy.execute_batch("CREATE TABLE files(file_key TEXT PRIMARY KEY,size INTEGER NOT NULL,mtime INTEGER NOT NULL); INSERT INTO files VALUES('old-file',123,456);").unwrap();
    drop(legacy);
    let conn = usage::open_ledger(&path).unwrap();
    assert_eq!(
        conn.query_row("SELECT offset FROM files", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        123
    );
    assert_eq!(
        conn.query_row("SELECT guard FROM files", [], |r| r.get::<_, String>(0))
            .unwrap(),
        ""
    );
    assert_eq!(
        conn.query_row("SELECT effort FROM files", [], |r| r.get::<_, String>(0))
            .unwrap(),
        ""
    );
    assert_eq!(
        conn.query_row("SELECT parser_version FROM files", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    let counts = Counts {
        input: 4,
        ..Counts::default()
    };
    let mut first = HashMap::new();
    first.insert("history".into(), event("history", 100, counts));
    usage::persist_scan(&conn, first, &[], &[]).unwrap();
    conn.execute("UPDATE events SET account_key='explicit-history-owner'", [])
        .unwrap();
    let mut replay = HashMap::new();
    replay.insert(
        "history".into(),
        event("history", 101, Counts { input: 6, ..counts }),
    );
    replay.insert("new-unknown".into(), event("new-unknown", 102, counts));
    usage::persist_scan(&conn, replay, &[], &[]).unwrap();
    let row: (String, i64) = conn
        .query_row(
            "SELECT account_key,input FROM events WHERE event_key='history'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, ("explicit-history-owner".into(), 6));
    assert_eq!(
        conn.query_row(
            "SELECT account_key FROM events WHERE event_key='new-unknown'",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap(),
        None
    );
    drop(conn);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn snapshots_include_hourly_today_full_history_and_consistent_period_totals() {
    let dir = temp_dir("snapshot-buckets");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut records = HashMap::new();
    for (key, ts, count) in [
        ("today", now, 11),
        ("history", now - 65 * 86400, 23),
        ("future", now + 86400, 37),
    ] {
        records.insert(
            key.into(),
            event(
                key,
                ts,
                Counts {
                    input: count,
                    ..Counts::default()
                },
            ),
        );
    }
    usage::persist_scan(&conn, records, &[], &[]).unwrap();
    drop(conn);
    for offset in [-300, 330] {
        for (period, expected, total) in [
            ("today", 0, 11),
            ("week", 7, 11),
            ("month", 30, 11),
            ("all", 66, 34),
        ] {
            let snapshot =
                usage::read_at(&vault, &home, period, Some("unattributed"), offset).unwrap();
            assert_eq!(snapshot.totals.input_tokens, total);
            assert_eq!(
                snapshot
                    .daily
                    .iter()
                    .map(|row| row.totals.input_tokens)
                    .sum::<u64>(),
                total
            );
            if period == "today" {
                assert_eq!(snapshot.granularity, "hour");
                let hours = ((snapshot.generated_at as i64 + offset as i64 * 60).rem_euclid(86400)
                    / 3600
                    + 1) as usize;
                assert_eq!(snapshot.daily.len(), hours);
                assert!(snapshot.daily.iter().all(|row| row.day.contains('T')));
            } else {
                assert_eq!(snapshot.granularity, "day");
                assert_eq!(snapshot.daily.len(), expected);
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

fn timezone_fixture(
    period: &str,
    timezone: Option<&str>,
    clock: u64,
    records: &[(&str, u64, u64)],
) -> usage::UsageSnapshot {
    let dir = temp_dir("timezone");
    let vault = dir.join("vault");
    let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let events = records
        .iter()
        .map(|(key, ts, count)| {
            (
                (*key).into(),
                event(
                    key,
                    *ts,
                    Counts {
                        input: *count,
                        ..Counts::default()
                    },
                ),
            )
        })
        .collect();
    usage::persist_scan(&conn, events, &[], &[]).unwrap();
    drop(conn);
    let snapshot = usage::read_at_with_timezone_now(
        &vault,
        &dir.join("home"),
        period,
        Some("unattributed"),
        0,
        None,
        timezone,
        clock,
    )
    .unwrap();
    fs::remove_dir_all(dir).unwrap();
    snapshot
}

#[test]
fn named_timezone_spring_day_has_23_real_hours_and_calendar_boundaries() {
    // New York 2026-03-08 spans 05:00Z through 04:00Z next day.
    let midnight = 1_772_946_000;
    let records = [
        ("before", midnight - 1, 100),
        ("start", midnight, 2),
        ("after-jump", midnight + 2 * 3600, 3),
        ("late", midnight + 23 * 3600 - 1, 5),
        ("future", midnight + 23 * 3600, 1000),
    ];
    let snapshot = timezone_fixture(
        "today",
        Some("America/New_York"),
        midnight + 23 * 3600 - 1,
        &records,
    );
    assert_eq!(snapshot.timezone.as_deref(), Some("America/New_York"));
    assert_eq!(snapshot.daily.len(), 23);
    assert_eq!(snapshot.daily[0].day, "2026-03-08T00:00-05:00");
    assert_eq!(snapshot.daily[2].day, "2026-03-08T03:00-04:00");
    assert_eq!(snapshot.totals.input_tokens, 10);
    assert_eq!(
        snapshot
            .daily
            .iter()
            .map(|row| row.totals.input_tokens)
            .sum::<u64>(),
        10
    );
    assert_eq!(snapshot.daily.first().unwrap().start_at, Some(midnight));
    assert_eq!(
        snapshot.daily.last().unwrap().end_at,
        Some(midnight + 23 * 3600)
    );
    let week = timezone_fixture(
        "week",
        Some("America/New_York"),
        midnight + 23 * 3600 + 12 * 3600,
        &records,
    );
    assert_eq!(week.daily.len(), 7);
    assert_eq!(week.daily[0].day, "2026-03-03");
    assert_eq!(week.daily.last().unwrap().day, "2026-03-09");
    assert_eq!(
        week.daily
            .iter()
            .find(|row| row.day == "2026-03-07")
            .unwrap()
            .totals
            .input_tokens,
        100
    );
    assert_eq!(
        week.daily
            .iter()
            .find(|row| row.day == "2026-03-08")
            .unwrap()
            .totals
            .input_tokens,
        10
    );
}

#[test]
fn named_timezone_fall_repeated_hours_keep_offsets_and_conserve_totals() {
    // New York 2026-11-01 spans 04:00Z through 05:00Z next day.
    let midnight = 1_793_505_600;
    let records = [
        ("before", midnight - 1, 100),
        ("first-one", midnight + 5400, 7),
        ("second-one", midnight + 9000, 11),
        ("late", midnight + 25 * 3600 - 1, 13),
    ];
    let snapshot = timezone_fixture(
        "today",
        Some("America/New_York"),
        midnight + 25 * 3600 - 1,
        &records,
    );
    assert_eq!(snapshot.daily.len(), 25);
    assert_eq!(snapshot.daily[1].day, "2026-11-01T01:00-04:00");
    assert_eq!(snapshot.daily[2].day, "2026-11-01T01:00-05:00");
    assert_eq!(snapshot.daily[1].totals.input_tokens, 7);
    assert_eq!(snapshot.daily[2].totals.input_tokens, 11);
    assert_eq!(snapshot.totals.input_tokens, 31);
    assert_eq!(
        snapshot
            .daily
            .iter()
            .map(|row| row.totals.input_tokens)
            .sum::<u64>(),
        31
    );
    for pair in snapshot.daily.windows(2) {
        assert_eq!(pair[0].end_at, pair[1].start_at);
    }
    let month = timezone_fixture(
        "month",
        Some("America/New_York"),
        midnight + 25 * 3600 + 12 * 3600,
        &records,
    );
    assert_eq!(month.daily.len(), 30);
    assert_eq!(month.daily[0].day, "2026-10-04");
    assert_eq!(month.daily.last().unwrap().day, "2026-11-02");
    assert_eq!(
        month
            .daily
            .iter()
            .find(|row| row.day == "2026-10-31")
            .unwrap()
            .totals
            .input_tokens,
        100
    );
    assert_eq!(
        month
            .daily
            .iter()
            .find(|row| row.day == "2026-11-01")
            .unwrap()
            .totals
            .input_tokens,
        31
    );
}

#[test]
fn named_timezone_utc_future_slots_and_legacy_offset_remain_compatible() {
    let midnight = 1_767_225_600; // 2026-01-01T00:00Z
    let records = [
        ("now", midnight + 3600, 7),
        ("future", midnight + 7200, 100),
    ];
    let named = timezone_fixture("today", Some("UTC"), midnight + 3600, &records);
    assert_eq!(named.daily.len(), 24);
    assert_eq!(named.daily[0].day, "2026-01-01T00:00+00:00");
    assert_eq!(named.totals.input_tokens, 7);
    assert!(named
        .daily
        .iter()
        .skip(2)
        .all(|row| row.totals.requests == 0));
    let legacy = timezone_fixture("today", None, midnight + 3600, &records);
    assert_eq!(legacy.timezone, None);
    assert_eq!(legacy.daily.len(), 2);
    assert_eq!(legacy.daily[0].day, "2026-01-01T00:00");
    assert!(legacy
        .daily
        .iter()
        .all(|row| row.start_at.is_none() && row.end_at.is_none()));
    assert_eq!(legacy.totals.input_tokens, named.totals.input_tokens);
}

#[test]
fn named_timezone_invalid_input_fails_before_opening_a_ledger() {
    let dir = temp_dir("invalid-timezone");
    for timezone in ["", "America/Invented", "UTC+05:00"] {
        let result = usage::read_at_with_timezone_now(
            &dir.join("vault"),
            &dir.join("home"),
            "today",
            None,
            330,
            None,
            Some(timezone),
            1_767_225_600,
        );
        assert_eq!(result.err().as_deref(), Some("usage timezone is invalid"));
        assert!(!dir.join("vault").exists());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn named_timezone_lord_howe_half_hour_rollback_keeps_exact_intervals() {
    let midnight = chrono::DateTime::parse_from_rfc3339("2026-04-05T00:00:00+11:00")
        .unwrap()
        .timestamp() as u64;
    let records = [
        ("first", midnight + 100 * 60, 3),
        ("repeated", midnight + 130 * 60, 5),
        ("after", midnight + 151 * 60, 7),
        ("late", midnight + 1470 * 60 - 1, 11),
    ];
    let snapshot = timezone_fixture(
        "today",
        Some("Australia/Lord_Howe"),
        midnight + 1470 * 60 - 1,
        &records,
    );
    assert_eq!(snapshot.daily.len(), 25);
    assert_eq!(snapshot.daily[1].day, "2026-04-05T01:00+11:00");
    assert_eq!(snapshot.daily[2].day, "2026-04-05T01:30+10:30");
    assert_eq!(
        snapshot.daily[2].end_at.unwrap() - snapshot.daily[2].start_at.unwrap(),
        1800
    );
    assert_eq!(
        snapshot
            .daily
            .iter()
            .map(|row| row.end_at.unwrap() - row.start_at.unwrap())
            .sum::<u64>(),
        1470 * 60
    );
    assert_eq!(
        snapshot
            .daily
            .iter()
            .map(|row| row.totals.input_tokens)
            .sum::<u64>(),
        26
    );
    assert_eq!(snapshot.totals.input_tokens, 26);
    for pair in snapshot.daily.windows(2) {
        assert_eq!(pair[0].end_at, pair[1].start_at);
    }
    let week = timezone_fixture(
        "week",
        Some("Australia/Lord_Howe"),
        midnight + 1470 * 60 + 3600,
        &records,
    );
    assert_eq!(
        week.daily
            .iter()
            .find(|row| row.day == "2026-04-05")
            .unwrap()
            .totals
            .input_tokens,
        26
    );
}

#[test]
fn named_timezone_windows_use_start_date_offset_and_history_keeps_zero_dates() {
    for (date, timezone) in [
        ("2026-03-09T12:00:00-04:00", "America/New_York"),
        ("2026-11-02T12:00:00-05:00", "America/New_York"),
    ] {
        let clock = chrono::DateTime::parse_from_rfc3339(date)
            .unwrap()
            .timestamp() as u64;
        for (period, first_date) in [
            (
                "week",
                if date.contains("03-09") {
                    "2026-03-03T00:00:00-05:00"
                } else {
                    "2026-10-27T00:00:00-04:00"
                },
            ),
            (
                "month",
                if date.contains("03-09") {
                    "2026-02-08T00:00:00-05:00"
                } else {
                    "2026-10-04T00:00:00-04:00"
                },
            ),
        ] {
            let start = chrono::DateTime::parse_from_rfc3339(first_date)
                .unwrap()
                .timestamp() as u64;
            let snapshot = timezone_fixture(
                period,
                Some(timezone),
                clock,
                &[("before", start - 1, 100), ("start", start, 7)],
            );
            assert_eq!(snapshot.totals.input_tokens, 7);
            assert_eq!(snapshot.daily[0].totals.input_tokens, 7);
        }
        let past = clock - 10 * 86400;
        let snapshot = timezone_fixture(
            "all",
            Some(timezone),
            clock,
            &[("past", past, 7), ("now", clock, 11)],
        );
        assert_eq!(snapshot.daily.len(), 11);
        assert_eq!(
            snapshot
                .daily
                .iter()
                .map(|row| row.totals.input_tokens)
                .sum::<u64>(),
            18
        );
        assert!(snapshot.daily[1..10]
            .iter()
            .all(|row| row.totals.requests == 0));
    }
}

#[test]
fn fallback_attribution_stable_id_lifecycle_and_invariance() {
    let dir = temp_dir("attribution-lifecycle");
    let vault = dir.join("vault");
    let home = dir.join("home");
    fs::create_dir_all(&vault).unwrap();
    fs::create_dir_all(&home).unwrap();

    let db_path = vault.join("identities.sqlite");
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE identities(id TEXT PRIMARY KEY,name TEXT NOT NULL,account_key TEXT,saved_at INTEGER NOT NULL,empty INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE state(key TEXT PRIMARY KEY,value TEXT NOT NULL);
         CREATE TABLE identity_summaries(id TEXT PRIMARY KEY,summary TEXT NOT NULL);"
    ).unwrap();

    let acc1_id = "0192e2b3aaaa70008000000000000001";
    let acc2_id = "0192e2b3bbbb70008000000000000002";
    db.execute("INSERT INTO identities(id,name,account_key,saved_at,empty) VALUES(?1,'Work','hmac-work-1',100,0)", [acc1_id]).unwrap();
    db.execute("INSERT INTO identities(id,name,account_key,saved_at,empty) VALUES(?1,'Work','hmac-work-2',100,0)", [acc2_id]).unwrap();

    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let mut initial_events = HashMap::new();
    initial_events.insert(
        "e-work-1".into(),
        event(
            "e-work-1",
            100,
            Counts {
                input: 10,
                output: 5,
                ..Counts::default()
            },
        ),
    );
    initial_events.insert(
        "e-work-2".into(),
        event(
            "e-work-2",
            101,
            Counts {
                input: 20,
                output: 10,
                ..Counts::default()
            },
        ),
    );
    initial_events.insert(
        "e-unassigned-1".into(),
        event(
            "e-unassigned-1",
            102,
            Counts {
                input: 30,
                output: 15,
                ..Counts::default()
            },
        ),
    );
    initial_events.insert(
        "e-unassigned-2".into(),
        event(
            "e-unassigned-2",
            103,
            Counts {
                input: 40,
                output: 20,
                ..Counts::default()
            },
        ),
    );
    usage::persist_scan(
        &ledger,
        initial_events,
        &[
            (100, Some("hmac-work-1".into())),
            (101, Some("hmac-work-2".into())),
            (102, None),
        ],
        &[],
    )
    .unwrap();
    drop(ledger);

    // 1. Initial state: no fallback set
    let snap0 = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(snap0.attribution.fallback_account_id, None);
    assert_eq!(snap0.attribution.unassigned_requests, 2);
    assert_eq!(snap0.attribution.unassigned_tokens, 105);
    assert_eq!(snap0.unattributed.requests, 2);
    assert_eq!(snap0.unattributed.total_tokens, 105);
    let acc1_tokens = snap0
        .accounts
        .iter()
        .find(|a| a.id == acc1_id)
        .unwrap()
        .totals
        .total_tokens;
    let acc2_tokens = snap0
        .accounts
        .iter()
        .find(|a| a.id == acc2_id)
        .unwrap()
        .totals
        .total_tokens;
    assert_eq!(acc1_tokens, 15);
    assert_eq!(acc2_tokens, 30);
    assert_eq!(snap0.totals.total_tokens, 150);

    // 2. Invalid ID: no write to meta
    let invalid_id = "0192e2b3ffff70008000000000000099";
    assert!(usage::set_fallback_account_id(&vault, invalid_id).is_err());
    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let meta_val: Option<String> = ledger
        .query_row(
            "SELECT value FROM meta WHERE key='fallback_account_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .unwrap();
    assert_eq!(meta_val, None);
    drop(ledger);

    // 3. Same-name / two accounts: explicitly bind acc2_id (both named 'Work')
    let config = usage::set_fallback_account_id(&vault, acc2_id).unwrap();
    assert_eq!(config.fallback_account_id.as_deref(), Some(acc2_id));
    assert_eq!(config.fallback_account_name.as_deref(), Some("Work"));

    // 4. Totals / trends / models / filters consistency with fallback active
    let snap1 = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(
        snap1.attribution.fallback_account_id.as_deref(),
        Some(acc2_id)
    );
    assert_eq!(
        snap1.attribution.fallback_account_name.as_deref(),
        Some("Work")
    );
    assert_eq!(snap1.unattributed.requests, 0);
    assert_eq!(
        snap1
            .accounts
            .iter()
            .find(|a| a.id == acc1_id)
            .unwrap()
            .totals
            .total_tokens,
        15
    );
    assert_eq!(
        snap1
            .accounts
            .iter()
            .find(|a| a.id == acc2_id)
            .unwrap()
            .totals
            .total_tokens,
        135
    );
    assert_eq!(snap1.totals.total_tokens, 150);
    assert_eq!(
        snap1
            .daily
            .iter()
            .map(|d| d.totals.total_tokens)
            .sum::<u64>(),
        150
    );
    assert_eq!(
        snap1
            .models
            .iter()
            .map(|m| m.totals.total_tokens)
            .sum::<u64>(),
        150
    );
    let snap_acc2 = usage::read_at(&vault, &home, "all", Some(acc2_id), 0).unwrap();
    assert_eq!(snap_acc2.totals.total_tokens, 135);

    // 5. Raw events table remains completely unchanged (unaltered event evidence)
    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let unassigned_count: i64 = ledger
        .query_row(
            "SELECT COUNT(*) FROM events WHERE account_key IS NULL OR account_key=''",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        unassigned_count, 2,
        "Raw event ownership in events table must never be rewritten"
    );
    drop(ledger);

    // 6. Rename: Renaming acc2 in catalog preserves binding
    db.execute(
        "UPDATE identities SET name='Work (Personal)' WHERE id=?1",
        [acc2_id],
    )
    .unwrap();
    let snap_renamed = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(
        snap_renamed.attribution.fallback_account_id.as_deref(),
        Some(acc2_id)
    );
    assert_eq!(
        snap_renamed.attribution.fallback_account_name.as_deref(),
        Some("Work (Personal)")
    );
    assert_eq!(
        snap_renamed
            .accounts
            .iter()
            .find(|a| a.id == acc2_id)
            .unwrap()
            .totals
            .total_tokens,
        135
    );

    // 7. Clear fallback rule: reversible back to unassigned state
    let cleared = usage::clear_fallback_account_id(&vault).unwrap();
    assert_eq!(cleared.fallback_account_id, None);
    assert_eq!(cleared.fallback_account_name, None);
    let snap_cleared = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(snap_cleared.attribution.fallback_account_id, None);
    assert_eq!(snap_cleared.unattributed.requests, 2);
    assert_eq!(snap_cleared.unattributed.total_tokens, 105);
    assert_eq!(
        snap_cleared
            .accounts
            .iter()
            .find(|a| a.id == acc2_id)
            .unwrap()
            .totals
            .total_tokens,
        30
    );
    assert_eq!(snap_cleared.totals.total_tokens, 150);

    // 8. Timezone source preserved
    let snap_tz = usage::read_at_with_timezone_now(
        &vault,
        &home,
        "today",
        None,
        0,
        None,
        Some("America/New_York"),
        1000,
    )
    .unwrap();
    assert_eq!(snap_tz.timezone.as_deref(), Some("America/New_York"));

    drop(db);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn model_effort_tiers_are_parsed_and_aggregated_per_model() {
    let dir = temp_dir("effort-tiers");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();
    let jsonl = projects.join("session.jsonl");
    let mut f = super::private::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-04-20T10:00:00Z",
            "requestId": "req-1",
            "perTurnEffort": "xhigh",
            "message": {
                "id": "msg-1",
                "model": "claude-opus-5-5",
                "usage": { "input_tokens": 100, "output_tokens": 50, "cache_read_input_tokens": 850 }
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-04-20T10:05:00Z",
            "requestId": "req-2",
            "effort": "high",
            "message": {
                "id": "msg-2",
                "model": "claude-opus-5-5",
                "usage": { "input_tokens": 80, "output_tokens": 20, "cache_read_input_tokens": 300 }
            }
        })
    )
    .unwrap();
    f.sync_all().unwrap();
    drop(f);

    let snap = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap.models.len(), 1);
    assert_eq!(snap.models[0].model, "claude-opus-5-5");
    assert_eq!(snap.models[0].totals.total_tokens, 1400);
    assert_eq!(snap.models[0].efforts.len(), 2);
    assert_eq!(snap.models[0].efforts[0].effort, "xhigh");
    assert_eq!(snap.models[0].efforts[0].totals.total_tokens, 1000);
    assert_eq!(snap.models[0].efforts[1].effort, "high");
    assert_eq!(snap.models[0].efforts[1].totals.total_tokens, 400);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn incremental_effort_cursor_preserves_tiers_across_appends_and_handles_migration_and_resets() {
    let dir = temp_dir("effort-cursor-lifecycle");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("test-proj");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();
    let jsonl = projects.join("session.jsonl");

    // 1. Initial write: user turn sets perTurnEffort="high", assistant has msg-1 (100 in, 50 out) without inline effort.
    let mut f = super::private::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "perTurnEffort": "high"
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T10:00:00Z",
            "requestId": "req-1",
            "message": {
                "id": "msg-1",
                "model": "claude-opus-test",
                "usage": { "input_tokens": 100, "output_tokens": 50 }
            }
        })
    )
    .unwrap();
    f.sync_all().unwrap();
    drop(f);

    // First scan: should record msg-1 as high effort, and persist cursor effort='high', parser_version=1.
    let snap1 = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap1.totals.total_tokens, 150);
    assert_eq!(snap1.totals.requests, 1);
    assert_eq!(snap1.models.len(), 1);
    assert_eq!(snap1.models[0].model, "claude-opus-test");
    assert_eq!(snap1.models[0].totals.total_tokens, 150);
    assert_eq!(snap1.models[0].efforts.len(), 1);
    assert_eq!(snap1.models[0].efforts[0].effort, "high");
    assert_eq!(snap1.models[0].efforts[0].totals.total_tokens, 150);

    // Verify files table cursor has recorded effort='high' and parser_version=1 in SQLite ledger.
    let ledger_path = vault.join("usage.sqlite");
    let conn = usage::open_ledger(&ledger_path).unwrap();
    let cursor_row: (i64, String, String, i64) = conn
        .query_row(
            "SELECT offset, guard, effort, parser_version FROM files",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert!(cursor_row.0 > 0);
    assert!(!cursor_row.1.is_empty());
    assert_eq!(cursor_row.2, "high");
    assert_eq!(cursor_row.3, usage::USAGE_PARSER_VERSION);
    drop(conn);

    // 2. Incremental append: second assistant turn (msg-2, 80 in, 20 out) without inline effort.
    let mut append = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
    writeln!(
        append,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T10:05:00Z",
            "requestId": "req-2",
            "message": {
                "id": "msg-2",
                "model": "claude-opus-test",
                "usage": { "input_tokens": 80, "output_tokens": 20 }
            }
        })
    )
    .unwrap();
    append.sync_all().unwrap();
    drop(append);

    // Incremental read: must inherit 'high' effort from cursor, total tokens=250, requests=2.
    let snap2 = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap2.totals.total_tokens, 250);
    assert_eq!(snap2.totals.requests, 2);
    assert_eq!(snap2.models[0].efforts.len(), 1);
    assert_eq!(snap2.models[0].efforts[0].effort, "high");
    assert_eq!(snap2.models[0].efforts[0].totals.total_tokens, 250);
    assert_eq!(snap2.models[0].efforts[0].totals.requests, 2);

    // 3. Equivalence check: scan identical file from byte 0 in a fresh vault.
    let fresh_vault = dir.join("fresh-vault");
    super::private::directory(&fresh_vault).unwrap();
    let snap_fresh = usage::read_at(&fresh_vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap_fresh.totals.total_tokens, snap2.totals.total_tokens);
    assert_eq!(snap_fresh.totals.requests, snap2.totals.requests);
    assert_eq!(
        snap_fresh.models[0].efforts.len(),
        snap2.models[0].efforts.len()
    );
    assert_eq!(
        snap_fresh.models[0].efforts[0].effort,
        snap2.models[0].efforts[0].effort
    );
    assert_eq!(
        snap_fresh.models[0].efforts[0].totals.total_tokens,
        snap2.models[0].efforts[0].totals.total_tokens
    );

    // 4. Mid-stream effort switch: user sets perTurnEffort="medium", assistant msg-3 (40 in, 10 out) without inline effort.
    let mut append2 = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
    writeln!(
        append2,
        "{}",
        json!({
            "type": "user",
            "perTurnEffort": "medium"
        })
    )
    .unwrap();
    writeln!(
        append2,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T10:10:00Z",
            "requestId": "req-3",
            "message": {
                "id": "msg-3",
                "model": "claude-opus-test",
                "usage": { "input_tokens": 40, "output_tokens": 10 }
            }
        })
    )
    .unwrap();
    append2.sync_all().unwrap();
    drop(append2);

    let snap3 = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap3.totals.total_tokens, 300);
    assert_eq!(snap3.totals.requests, 3);
    assert_eq!(snap3.models[0].efforts.len(), 2);
    // efforts are sorted: high (250 tokens), then medium (50 tokens)
    assert_eq!(snap3.models[0].efforts[0].effort, "high");
    assert_eq!(snap3.models[0].efforts[0].totals.total_tokens, 250);
    assert_eq!(snap3.models[0].efforts[1].effort, "medium");
    assert_eq!(snap3.models[0].efforts[1].totals.total_tokens, 50);

    // Verify cursor updated to 'medium'
    let conn = usage::open_ledger(&ledger_path).unwrap();
    let current_effort: String = conn
        .query_row("SELECT effort FROM files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(current_effort, "medium");
    drop(conn);

    // 5. Truncation / rewrite / guard invalidation resets context: does NOT leak previous effort
    // Overwrite the file with a completely different session having no effort specified.
    fs::write(
        &jsonl,
        format!(
            "{}
",
            json!({
                "type": "assistant",
                "timestamp": "2026-10-25T11:00:00Z",
                "requestId": "req-truncated",
                "message": {
                    "id": "msg-truncated",
                    "model": "claude-opus-test",
                    "usage": { "input_tokens": 15, "output_tokens": 5 }
                }
            })
        ),
    )
    .unwrap();

    let _ = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    let truncated_event_effort: String = usage::open_ledger(&ledger_path)
        .unwrap()
        .query_row(
            "SELECT effort FROM events WHERE event_key LIKE '%msg-truncated%' OR message_key IS NOT NULL ORDER BY ts DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        truncated_event_effort, "",
        "Truncated/rewritten file must reset context and not bleed previous effort"
    );

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn legacy_cursor_bounded_recovery_and_conservative_unknown_handling() {
    let dir = temp_dir("legacy-effort-recovery");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("legacy-proj");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();
    let jsonl = projects.join("session.jsonl");

    // Line 1: user turn with perTurnEffort="xhigh"
    // Line 2: assistant turn (msg-leg-1)
    let line1 = format!(
        "{}
",
        json!({"type": "user", "perTurnEffort": "xhigh"})
    );
    let line2 = format!(
        "{}
",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T08:00:00Z",
            "requestId": "req-leg-1",
            "message": {
                "id": "msg-leg-1",
                "model": "claude-haiku-test",
                "usage": { "input_tokens": 50, "output_tokens": 10 }
            }
        })
    );
    fs::write(&jsonl, format!("{line1}{line2}")).unwrap();

    // First scan creates normal baseline:
    let _ = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();

    // Simulate an old ledger that was created before effort tracking:
    // downgrade parser_version to 0 and blank out effort in files table!
    let ledger_path = vault.join("usage.sqlite");
    let conn = usage::open_ledger(&ledger_path).unwrap();
    conn.execute("UPDATE files SET parser_version=0, effort=''", [])
        .unwrap();
    drop(conn);

    // Append new assistant turn without effort:
    let line3 = format!(
        "{}
",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T08:05:00Z",
            "requestId": "req-leg-2",
            "message": {
                "id": "msg-leg-2",
                "model": "claude-haiku-test",
                "usage": { "input_tokens": 30, "output_tokens": 10 }
            }
        })
    );
    let mut append = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
    append.write_all(line3.as_bytes()).unwrap();
    append.sync_all().unwrap();
    drop(append);

    // Read again: with parser_version=0 on existing offset, bounded prefix recovery must find 'xhigh'
    // in the prefix and correctly attribute msg-leg-2 to 'xhigh', upgrading parser_version to 1!
    let snap = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    let haiku = snap
        .models
        .iter()
        .find(|m| m.model == "claude-haiku-test")
        .unwrap();
    assert_eq!(haiku.efforts.len(), 1);
    assert_eq!(haiku.efforts[0].effort, "xhigh");
    assert_eq!(haiku.efforts[0].totals.total_tokens, 100);

    let conn = usage::open_ledger(&ledger_path).unwrap();
    let (migrated_effort, migrated_ver): (String, i64) = conn
        .query_row("SELECT effort, parser_version FROM files", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(migrated_effort, "xhigh");
    assert_eq!(migrated_ver, usage::USAGE_PARSER_VERSION);
    drop(conn);

    // Subcase A: file with NO effort anywhere in prefix should stay unknown (""), NOT guessed as high.
    let jsonl_no_effort = projects.join("no-effort.jsonl");
    fs::write(
        &jsonl_no_effort,
        format!(
            "{}
",
            json!({
                "type": "assistant",
                "timestamp": "2026-10-25T09:00:00Z",
                "requestId": "req-no-effort",
                "message": {
                    "id": "msg-no-effort",
                    "model": "claude-haiku-test",
                    "usage": { "input_tokens": 20, "output_tokens": 5 }
                }
            })
        ),
    )
    .unwrap();
    let _ = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();

    let tag_no_effort = ring::digest::digest(
        &ring::digest::SHA256,
        jsonl_no_effort.to_string_lossy().as_bytes(),
    );
    let tag_hex = tag_no_effort
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let conn = usage::open_ledger(&ledger_path).unwrap();
    conn.execute(
        "UPDATE files SET parser_version=0, effort='' WHERE file_key=?1",
        [&tag_hex],
    )
    .unwrap();
    drop(conn);

    // Append another turn without effort:
    let mut append2 = fs::OpenOptions::new()
        .append(true)
        .open(&jsonl_no_effort)
        .unwrap();
    writeln!(
        append2,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T09:05:00Z",
            "requestId": "req-no-effort-2",
            "message": {
                "id": "msg-no-effort-2",
                "model": "claude-haiku-test",
                "usage": { "input_tokens": 15, "output_tokens": 5 }
            }
        })
    )
    .unwrap();
    append2.sync_all().unwrap();
    drop(append2);

    let snap_after = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    let haiku_after = snap_after
        .models
        .iter()
        .find(|m| m.model == "claude-haiku-test")
        .unwrap();
    // In UsageModel, efforts only holds explicit non-empty tiers (here only xhigh=100);
    // unknown effort is not fabricated as an empty bucket; model totals contain all 145 tokens.
    assert_eq!(haiku_after.efforts.len(), 1);
    assert_eq!(haiku_after.efforts[0].effort, "xhigh");
    assert_eq!(haiku_after.efforts[0].totals.total_tokens, 100);
    assert_eq!(haiku_after.totals.total_tokens, 145);
    assert!(haiku_after.efforts.iter().all(|e| e.effort != "high"));

    let conn = usage::open_ledger(&ledger_path).unwrap();
    let unk_events_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM events WHERE model='claude-haiku-test' AND effort=''",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(unk_events_count, 2);
    let no_effort_cursor: (String, i64) = conn
        .query_row(
            "SELECT effort, parser_version FROM files WHERE file_key=?1",
            [&tag_hex],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(no_effort_cursor.0, "");
    assert_eq!(no_effort_cursor.1, usage::USAGE_PARSER_VERSION);
    drop(conn);

    // Subcase B: file head has effort, BUT padding exceeds 64 KiB tail window.
    // The bounded tail window [start_offset - 64KiB, start_offset] does NOT reach the head effort.
    // The recovery strategy must NOT guess or forge 'max', but strictly return unknown ("").
    let jsonl_far = projects.join("far-effort.jsonl");
    let mut far_file = super::private::create(&jsonl_far).unwrap();
    writeln!(
        far_file,
        "{}",
        json!({"type": "user", "perTurnEffort": "max"})
    )
    .unwrap();
    // Write 70 KiB of padding lines without effort
    let padding_chunk = "x".repeat(1000);
    for i in 0..70 {
        writeln!(
            far_file,
            "{}",
            json!({
                "type": "assistant",
                "timestamp": "2026-10-25T07:00:00Z",
                "requestId": format!("req-pad-{i}"),
                "message": {
                    "id": format!("msg-pad-{i}"),
                    "model": "claude-far-test",
                    "comment": &padding_chunk,
                    "usage": { "input_tokens": 1, "output_tokens": 1 }
                }
            })
        )
        .unwrap();
    }
    far_file.sync_all().unwrap();
    drop(far_file);

    // Initial scan
    let _ = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();

    // Downgrade to legacy cursor
    let tag_far = ring::digest::digest(
        &ring::digest::SHA256,
        jsonl_far.to_string_lossy().as_bytes(),
    );
    let tag_far_hex = tag_far
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let conn = usage::open_ledger(&ledger_path).unwrap();
    conn.execute(
        "UPDATE files SET parser_version=0, effort='' WHERE file_key=?1",
        [&tag_far_hex],
    )
    .unwrap();
    drop(conn);

    // Append new turn without effort beyond 70 KiB
    let mut append_far = fs::OpenOptions::new()
        .append(true)
        .open(&jsonl_far)
        .unwrap();
    writeln!(
        append_far,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-10-25T07:30:00Z",
            "requestId": "req-far-new",
            "message": {
                "id": "msg-far-new",
                "model": "claude-far-test",
                "usage": { "input_tokens": 10, "output_tokens": 10 }
            }
        })
    )
    .unwrap();
    append_far.sync_all().unwrap();
    drop(append_far);

    let snap_far = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    let far_model = snap_far
        .models
        .iter()
        .find(|m| m.model == "claude-far-test")
        .unwrap();
    // Parser v2 replays old-version files from their beginning once to recover
    // session evidence. The explicit head effort is therefore proven on replay.
    assert_eq!(far_model.totals.requests, 71);
    assert_eq!(far_model.totals.total_tokens, 160);
    assert_eq!(far_model.efforts.len(), 1);
    assert_eq!(far_model.efforts[0].effort, "max");
    assert_eq!(far_model.efforts[0].totals.total_tokens, 160);

    let conn = usage::open_ledger(&ledger_path).unwrap();
    let far_event_effort: String = conn
        .query_row(
            "SELECT effort FROM events WHERE model='claude-far-test' ORDER BY ts DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        far_event_effort, "max",
        "Full version migration retains the explicit head effort"
    );
    let far_cursor: (String, i64) = conn
        .query_row(
            "SELECT effort, parser_version FROM files WHERE file_key=?1",
            [&tag_far_hex],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(far_cursor.0, "max");
    assert_eq!(far_cursor.1, usage::USAGE_PARSER_VERSION);
    drop(conn);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn object_shaped_effort_and_output_config_backfill_from_parser_v2() {
    let dir = temp_dir("dict-effort-v3-backfill");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("v322-proj");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();
    let jsonl = projects.join("session.jsonl");

    let mut f = super::private::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-11-10T10:00:00Z",
            "requestId": "req-obj-1",
            "effort": {"level": "high"},
            "message": {
                "id": "msg-obj-1",
                "model": "claude-fable-5-2",
                "usage": {"input_tokens": 100, "output_tokens": 50}
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-11-10T10:02:00Z",
            "requestId": "req-obj-2",
            "perTurnEffort": {"effort": "xhigh"},
            "message": {
                "id": "msg-obj-2",
                "model": "claude-fable-5-2",
                "usage": {"input_tokens": 200, "output_tokens": 50}
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "timestamp": "2026-11-10T10:04:00Z",
            "requestId": "req-obj-3",
            "message": {
                "id": "msg-obj-3",
                "model": "claude-fable-5-2",
                "output_config": {"effort": {"effortLevel": "max"}},
                "usage": {"input_tokens": 300, "output_tokens": 50}
            }
        })
    )
    .unwrap();
    f.sync_all().unwrap();
    drop(f);

    let snap0 = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    assert_eq!(snap0.totals.total_tokens, 750);
    assert_eq!(snap0.totals.requests, 3);
    assert_eq!(snap0.models[0].efforts.len(), 3);

    // Simulate a v2 ledger before v2.1.322 dict-effort support where effort was stored as '' and account_key was attributed.
    let ledger_path = vault.join("usage.sqlite");
    let conn = usage::open_ledger(&ledger_path).unwrap();
    conn.execute(
        "UPDATE events SET effort='', account_key='hmac-preserved'",
        [],
    )
    .unwrap();
    conn.execute("UPDATE files SET parser_version=2, effort=''", [])
        .unwrap();
    drop(conn);

    // Next read must automatically re-parse and backfill effort via ON CONFLICT(event_key) without altering totals or account_key!
    let snap_backfilled = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    assert_eq!(snap_backfilled.totals.total_tokens, 750);
    assert_eq!(snap_backfilled.totals.requests, 3);
    let fable = snap_backfilled
        .models
        .iter()
        .find(|m| m.model == "claude-fable-5-2")
        .unwrap();
    assert_eq!(fable.efforts.len(), 3);
    assert!(fable.efforts.iter().any(|e| e.effort == "max" && e.totals.total_tokens == 350));
    assert!(fable.efforts.iter().any(|e| e.effort == "xhigh" && e.totals.total_tokens == 250));
    assert!(fable.efforts.iter().any(|e| e.effort == "high" && e.totals.total_tokens == 150));

    let conn = usage::open_ledger(&ledger_path).unwrap();
    let preserved_owner_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM events WHERE account_key='hmac-preserved'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let ver: i64 = conn
        .query_row("SELECT parser_version FROM files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(preserved_owner_count, 3);
    assert_eq!(ver, usage::USAGE_PARSER_VERSION);
    drop(conn);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn per_account_models_exposed_and_transient_identity_db_error_skips_false_gap() {
    let dir = temp_dir("account-models-and-gap-guard");
    let vault = dir.join("vault");
    let home = dir.join("home");
    super::private::directory(&vault).unwrap();
    super::private::directory(&home).unwrap();

    let db_path = vault.join("identities.sqlite");
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE identities(id TEXT PRIMARY KEY,name TEXT NOT NULL,account_key TEXT,saved_at INTEGER NOT NULL,empty INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE state(key TEXT PRIMARY KEY,value TEXT NOT NULL);
         CREATE TABLE identity_summaries(id TEXT PRIMARY KEY,summary TEXT NOT NULL);",
    )
    .unwrap();
    let acc_id = "0192e2b3cccc70008000000000000003";
    db.execute(
        "INSERT INTO identities(id,name,account_key,saved_at,empty) VALUES(?1,'Alpha','hmac-alpha',100,0)",
        [acc_id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO state(key,value) VALUES('active_identity',?1)",
        [acc_id],
    )
    .unwrap();
    drop(db);

    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let mut initial_events = HashMap::new();
    let mut ev1 = event(
        "e-alpha-1",
        200,
        Counts {
            input: 500,
            output: 250,
            ..Counts::default()
        },
    );
    ev1.model = "claude-mythos-preview".into();
    initial_events.insert("e-alpha-1".into(), ev1);
    usage::persist_scan(
        &ledger,
        initial_events,
        &[(100, Some("hmac-alpha".into()))],
        &[],
    )
    .unwrap();
    drop(ledger);

    let snap = usage::read_at(&vault, &home, "all", None, 0).unwrap();
    let alpha = snap.accounts.iter().find(|a| a.id == acc_id).unwrap();
    assert_eq!(alpha.models.len(), 1);
    assert_eq!(alpha.models[0].model, "claude-mythos-preview");
    assert_eq!(alpha.models[0].totals.total_tokens, 750);

    // Replace identities.sqlite with non-SQLite bytes to simulate transient unreadable/locked DB while file exists.
    fs::write(&db_path, b"not-a-valid-sqlite-header").unwrap();
    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    ledger
        .execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES('last_observed_account','hmac-alpha')",
            [],
        )
        .unwrap();
    drop(ledger);

    let _ = usage::read_at(&vault, &home, "all", Some("unattributed"), 0).unwrap();
    let ledger = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    let null_gaps: i64 = ledger
        .query_row(
            "SELECT COUNT(*) FROM boundaries WHERE account_key IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        null_gaps, 0,
        "Transient identity DB open/query failure must not insert a permanent NULL boundary gap"
    );
    drop(ledger);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_parse_duration_tps_tools_incremental_boundary_and_filters() {
    assert_eq!(
        usage::parse_iso_epoch_ms("2026-10-17T06:59:59.4Z"),
        Some(1_792_220_399_400)
    );
    assert_eq!(
        usage::parse_iso_epoch_ms("2026-10-17T06:59:59.45Z"),
        Some(1_792_220_399_450)
    );
    assert_eq!(
        usage::parse_iso_epoch_ms("2026-10-17T06:59:59.456789+00:00"),
        Some(1_792_220_399_456)
    );
    assert_eq!(
        usage::parse_iso_epoch_ms("2026-10-17T02:59:59-04:00"),
        Some(1_792_220_399_000)
    );

    let dir = temp_dir("request-logs-full");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();

    // Seed a synthetic JSONL with:
    // 1) Normal user prompt -> 2 streamed assistant chunks (with tool_use + final stop_reason) -> 2500ms duration, 200 output => 80.0 TPS
    // 2) Huge (>1500 byte) tool_result user line (tests LightEnvelope fast path!) -> assistant response 4000ms, 100 output => 25.0 TPS
    // 3) Idle gap > 10 min (15 min delta) -> duration_ms=None, tps=None (never fabricated)
    let jsonl = projects.join("sess-alpha.jsonl");
    let huge_payload = "x".repeat(1600);
    let mut f = fs::File::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-1",
            "sessionId": "sess-alpha",
            "timestamp": "2026-10-25T10:00:00.000Z",
            "message": { "role": "user", "content": "hello" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-1a",
            "parentUuid": "u-1",
            "sessionId": "sess-alpha",
            "requestId": "req-1",
            "timestamp": "2026-10-25T10:00:01.200Z",
            "effort": "high",
            "message": {
                "id": "msg-1",
                "model": "claude-opus-4-6",
                "content": [{ "type": "tool_use", "id": "tu-1", "name": "Read" }],
                "usage": { "input_tokens": 500, "output_tokens": 80, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 1800 }
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-1b",
            "parentUuid": "a-1a",
            "sessionId": "sess-alpha",
            "requestId": "req-1",
            "timestamp": "2026-10-25T10:00:02.500Z",
            "message": {
                "id": "msg-1",
                "model": "claude-opus-4-6",
                "stop_reason": "tool_use",
                "content": [
                    { "type": "tool_use", "id": "tu-1", "name": "Read" },
                    { "type": "tool_use", "id": "tu-2", "name": "Grep" }
                ],
                "usage": { "input_tokens": 500, "output_tokens": 200, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 1800, "speed": "fast" }
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-2-huge",
            "parentUuid": "a-1b",
            "sessionId": "sess-alpha",
            "timestamp": "2026-10-25T10:00:03.000Z",
            "message": { "role": "user", "content": huge_payload }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-2",
            "parentUuid": "u-2-huge",
            "sessionId": "sess-alpha",
            "requestId": "req-2",
            "isSidechain": true,
            "timestamp": "2026-10-25T10:00:07.000Z",
            "effort": "low",
            "message": {
                "id": "msg-2",
                "model": "claude-haiku-4-5",
                "stop_reason": "end_turn",
                "usage": { "input_tokens": 100, "output_tokens": 100, "cache_read_input_tokens": 900 }
            }
        })
    )
    .unwrap();
    // Write a user prompt whose assistant reply will arrive in a SECOND incremental scan!
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-3-split",
            "parentUuid": "a-2",
            "sessionId": "sess-alpha",
            "timestamp": "2026-10-25T10:01:00.000Z",
            "message": { "role": "user", "content": "next turn" }
        })
    )
    .unwrap();
    drop(f);

    let snapshot_now = usage::parse_iso_epoch_ms("2026-10-25T12:00:00.000Z").unwrap() / 1000;
    let base_query = usage::logs::RequestLogsQuery {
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
    let snap1 = usage::logs::read_request_logs_at(&vault, &home, &base_query, snapshot_now).unwrap();
    assert_eq!(snap1.total_count, 2);
    assert_eq!(snap1.items.len(), 2);

    // Item 0 is newer (a-2, sidechain, 4000ms, 25.0 TPS)
    let r2 = &snap1.items[0];
    assert_eq!(r2.model, "claude-haiku-4-5");
    assert!(r2.sidechain);
    assert_eq!(r2.duration_ms, Some(4000));
    assert_eq!(r2.tps, Some(25.0));
    assert_eq!(r2.stop_reason, "end_turn");
    assert_eq!(r2.tool_count, 0);

    // Item 1 is older (a-1, streamed across 2 chunks, 2500ms, 200 out => 80.0 TPS, 2 unique tools, fast)
    let r1 = &snap1.items[1];
    assert_eq!(r1.model, "claude-opus-4-6");
    assert!(!r1.sidechain);
    assert_eq!(r1.duration_ms, Some(2500));
    assert_eq!(r1.tps, Some(80.0));
    assert_eq!(r1.stop_reason, "tool_use");
    assert_eq!(r1.tool_count, 2);
    assert_eq!(r1.speed, "fast");
    assert_eq!(r1.effort, "high");
    // Weighted avg TPS = (200 + 100) / (2.5 + 4.0) = 300 / 6.5 = 46.2
    assert_eq!(snap1.summary.avg_tps, Some(46.2));
    assert_eq!(snap1.summary.peak_tps, Some(80.0));
    assert_eq!(snap1.summary.timed_requests, 2);
    assert_eq!(snap1.summary.avg_duration_ms, Some(3250));
    assert!(snap1.summary.total_cost_usd > 0.0);

    // Now append assistant reply to u-3-split (2000ms later) AND an idle-gap reply (>10m) in Scan 2!
    let mut append = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
    writeln!(
        append,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-3-split",
            "parentUuid": "u-3-split",
            "sessionId": "sess-alpha",
            "requestId": "req-3",
            "timestamp": "2026-10-25T10:01:02.000Z",
            "message": {
                "id": "msg-3",
                "model": "claude-sonnet-4-6",
                "stop_reason": "end_turn",
                "usage": { "input_tokens": 300, "output_tokens": 120 }
            }
        })
    )
    .unwrap();
    writeln!(
        append,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-4-idle",
            "parentUuid": "u-3-split",
            "sessionId": "sess-alpha",
            "requestId": "req-4",
            "timestamp": "2026-10-25T10:25:00.000Z",
            "message": {
                "id": "msg-4",
                "model": "claude-sonnet-4-6",
                "stop_reason": "end_turn",
                "usage": { "input_tokens": 50, "output_tokens": 50 }
            }
        })
    )
    .unwrap();
    drop(append);

    let snap2 = usage::logs::read_request_logs_at(&vault, &home, &base_query, snapshot_now).unwrap();
    assert_eq!(snap2.total_count, 4);
    // a-4-idle has 24min gap -> duration_ms None, tps None
    assert_eq!(snap2.items[0].duration_ms, None);
    assert_eq!(snap2.items[0].tps, None);
    // a-3-split paired across incremental cursor via recover_prefix_timestamps! 2000ms, 120 out => 60.0 TPS
    assert_eq!(snap2.items[1].duration_ms, Some(2000));
    assert_eq!(snap2.items[1].tps, Some(60.0));
    assert_eq!(snap2.summary.timed_requests, 3);

    // Filter by source_filter = "subagent"
    let mut sub_query = base_query.clone();
    sub_query.source_filter = Some("subagent");
    let snap_sub = usage::logs::read_request_logs_at(&vault, &home, &sub_query, snapshot_now).unwrap();
    assert_eq!(snap_sub.total_count, 1);
    assert_eq!(snap_sub.items[0].model, "claude-haiku-4-5");

    // Sort by TPS descending -> 80.0 first, 60.0 second, 25.0 third, None last
    let mut tps_query = base_query.clone();
    tps_query.sort_by = "tps";
    tps_query.sort_desc = true;
    let snap_tps = usage::logs::read_request_logs_at(&vault, &home, &tps_query, snapshot_now).unwrap();
    assert_eq!(snap_tps.items[0].tps, Some(80.0));
    assert_eq!(snap_tps.items[1].tps, Some(60.0));
    assert_eq!(snap_tps.items[2].tps, Some(25.0));
    assert_eq!(snap_tps.items[3].tps, None);

    // Sort by TPS ascending -> NULLS LAST! 25.0 first, 60.0 second, 80.0 third, None STILL last!
    let mut tps_asc_query = base_query.clone();
    tps_asc_query.sort_by = "tps";
    tps_asc_query.sort_desc = false;
    let snap_tps_asc =
        usage::logs::read_request_logs_at(&vault, &home, &tps_asc_query, snapshot_now).unwrap();
    assert_eq!(snap_tps_asc.items[0].tps, Some(25.0));
    assert_eq!(snap_tps_asc.items[1].tps, Some(60.0));
    assert_eq!(snap_tps_asc.items[2].tps, Some(80.0));
    assert_eq!(snap_tps_asc.items[3].tps, None);

    // Sort by duration ascending -> NULLS LAST! 2000ms first, 2500ms second, 4000ms third, None last!
    let mut dur_asc_query = base_query.clone();
    dur_asc_query.sort_by = "duration";
    dur_asc_query.sort_desc = false;
    let snap_dur_asc =
        usage::logs::read_request_logs_at(&vault, &home, &dur_asc_query, snapshot_now).unwrap();
    assert_eq!(snap_dur_asc.items[0].duration_ms, Some(2000));
    assert_eq!(snap_dur_asc.items[1].duration_ms, Some(2500));
    assert_eq!(snap_dur_asc.items[2].duration_ms, Some(4000));
    assert_eq!(snap_dur_asc.items[3].duration_ms, None);

    // Filter by session_key prefix
    let session_prefix = snap2.items[0].session_key.as_deref().unwrap()[..8].to_string();
    let mut sess_query = base_query.clone();
    sess_query.session_key = Some(&session_prefix);
    let snap_sess = usage::logs::read_request_logs_at(&vault, &home, &sess_query, snapshot_now).unwrap();
    assert_eq!(snap_sess.total_count, 4);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_stream_chunks_across_cursor_and_intermediate_progress_preserve_duration_and_tools()
{
    let dir = temp_dir("request-logs-stream-boundary");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();

    let jsonl = projects.join("sess-stream.jsonl");
    let mut f = fs::File::create(&jsonl).unwrap();
    // Turn 1: user -> intermediate progress record (2.9s later) -> assistant chunk 1 (3.0s later, tool tu-1)
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-1",
            "sessionId": "sess-stream",
            "timestamp": "2026-10-25T10:00:00.000Z",
            "message": { "role": "user", "content": "run checks" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "progress",
            "uuid": "p-1",
            "parentUuid": "u-1",
            "sessionId": "sess-stream",
            "timestamp": "2026-10-25T10:00:02.900Z",
            "data": { "type": "hook_progress" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-1a",
            "parentUuid": "p-1",
            "sessionId": "sess-stream",
            "requestId": "req-stream-1",
            "timestamp": "2026-10-25T10:00:03.000Z",
            "message": {
                "id": "msg-stream-1",
                "model": "claude-sonnet-4-6",
                "content": [{ "type": "tool_use", "id": "tu-1", "name": "Read" }],
                "usage": { "input_tokens": 200, "output_tokens": 60, "cache_read_input_tokens": 800 }
            }
        })
    )
    .unwrap();
    drop(f);

    let snapshot_now = usage::parse_iso_epoch_ms("2026-10-25T12:00:00.000Z").unwrap() / 1000;
    let query = usage::logs::RequestLogsQuery {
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

    // Scan 1: intermediate progress must NOT reset start time (must be 3000ms, not 100ms!)
    let snap1 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap1.total_count, 1);
    assert_eq!(snap1.items[0].duration_ms, Some(3000));
    assert_eq!(snap1.items[0].tps, Some(20.0));
    assert_eq!(snap1.items[0].tool_count, 1);

    // Scan 2: streaming chunk 2 arrives AFTER incremental cursor with ONLY tool tu-2 and 5.0s total elapsed!
    let mut append = fs::OpenOptions::new().append(true).open(&jsonl).unwrap();
    writeln!(
        append,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-1b",
            "parentUuid": "a-1a",
            "sessionId": "sess-stream",
            "requestId": "req-stream-1",
            "timestamp": "2026-10-25T10:00:05.000Z",
            "message": {
                "id": "msg-stream-1",
                "model": "claude-sonnet-4-6",
                "stop_reason": "tool_use",
                "content": [{ "type": "tool_use", "id": "tu-2", "name": "Bash" }],
                "usage": { "input_tokens": 200, "output_tokens": 250, "cache_read_input_tokens": 800 }
            }
        })
    )
    .unwrap();
    drop(append);

    let snap2 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap2.total_count, 1);
    // Duration must trace back through a-1a -> p-1 -> u-1 => 5000ms (NOT 2000ms from a-1a!)
    assert_eq!(snap2.items[0].duration_ms, Some(5000));
    assert_eq!(snap2.items[0].tps, Some(50.0));
    // Tool count must combine tu-1 from prefix + tu-2 from incremental append => 2!
    assert_eq!(snap2.items[0].tool_count, 2);
    assert_eq!(snap2.items[0].stop_reason, "tool_use");
    assert!(snap2.items[0].ts_precise);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_interleaved_tool_results_long_turn_and_outlier_repair_stay_accurate() {
    let dir = temp_dir("request-logs-interleaved-long");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();

    // Reproduce real-world >10min Opus multi-tool sidechain turn where Claude Code interleaves
    // `user` tool_result lines between streaming chunks of the SAME (message.id, requestId).
    // Previously MAX_DURATION_MS=600s rejected the true 655s span and fell back to 444ms -> 174,941 TPS!
    let jsonl = projects.join("sess-long-tools.jsonl");
    let mut f = fs::File::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-start",
            "sessionId": "sess-long-tools",
            "isSidechain": true,
            "timestamp": "2026-10-30T10:20:30.232Z",
            "message": { "role": "user", "content": "deep analysis" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-chunk-1",
            "parentUuid": "u-start",
            "sessionId": "sess-long-tools",
            "requestId": "req-long-1",
            "isSidechain": true,
            "timestamp": "2026-10-30T10:31:21.085Z",
            "message": {
                "id": "msg-long-1",
                "model": "claude-opus-5-5",
                "stop_reason": "tool_use",
                "content": [{ "type": "tool_use", "id": "tu-a", "name": "Read" }],
                "usage": { "input_tokens": 2, "output_tokens": 77674, "cache_creation_input_tokens": 38104, "cache_read_input_tokens": 165292 }
            }
        })
    )
    .unwrap();
    // Interleaved tool_result whose parent is a-chunk-1
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-tool-res",
            "parentUuid": "a-chunk-1",
            "sessionId": "sess-long-tools",
            "isSidechain": true,
            "timestamp": "2026-10-30T10:31:25.385Z",
            "message": { "role": "user", "content": "tool result" }
        })
    )
    .unwrap();
    // Final chunk of the SAME (msg-long-1, req-long-1) 444ms after u-tool-res!
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-chunk-2",
            "parentUuid": "u-tool-res",
            "sessionId": "sess-long-tools",
            "requestId": "req-long-1",
            "isSidechain": true,
            "timestamp": "2026-10-30T10:31:25.829Z",
            "message": {
                "id": "msg-long-1",
                "model": "claude-opus-5-5",
                "stop_reason": "tool_use",
                "content": [{ "type": "tool_use", "id": "tu-b", "name": "Grep" }],
                "usage": { "input_tokens": 2, "output_tokens": 77674, "cache_creation_input_tokens": 38104, "cache_read_input_tokens": 165292 }
            }
        })
    )
    .unwrap();
    drop(f);

    let snapshot_now = usage::parse_iso_epoch_ms("2026-10-30T12:00:00.000Z").unwrap() / 1000;
    let query = usage::logs::RequestLogsQuery {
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

    let snap = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap.total_count, 1);
    assert_eq!(snap.unattributed_count, 1);
    assert!(snap.has_unattributed);
    let item = &snap.items[0];
    // True duration is 10:20:30.232 -> 10:31:25.829 = 655,597 ms (~118.5 TPS, NEVER 444ms / 174,941 TPS!)
    assert_eq!(item.duration_ms, Some(655_597));
    assert_eq!(item.tps, Some(118.5));
    assert_eq!(item.tool_count, 2);
    assert!(item.ts_precise);
    assert_eq!(snap.summary.peak_tps, Some(118.5));

    // Also verify a legacy archived row (ts_ms IS NULL) + an impossible outlier (>2000 tok/s) injected directly in SQLite:
    let conn = rusqlite::Connection::open(vault.join("usage.sqlite")).unwrap();
    conn.execute(
        "INSERT INTO events(event_key,message_key,session_key,ts,ts_ms,duration_ms,model,effort,stop_reason,tool_count,speed,source_kind,input,output,creation,cache_read,reasoning,account_key,weak,sidechain) VALUES(?1,NULL,NULL,?2,NULL,NULL,'claude-opus-5-5','','',0,'','main',10,100,0,0,NULL,NULL,0,0)",
        rusqlite::params!["legacy0000000000000000000000000000000000000000000000000000000001", (snapshot_now - 7200) as i64],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO events(event_key,message_key,session_key,ts,ts_ms,duration_ms,model,effort,stop_reason,tool_count,speed,source_kind,input,output,creation,cache_read,reasoning,account_key,weak,sidechain) VALUES(?1,NULL,NULL,?2,?3,200,'claude-opus-5-5','','tool_use',1,'','main',10,50000,0,0,NULL,NULL,0,1)",
        rusqlite::params!["outlier000000000000000000000000000000000000000000000000000000002", (snapshot_now - 3600) as i64, ((snapshot_now - 3600) * 1000) as i64],
    )
    .unwrap();
    drop(conn);

    let snap2 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap2.total_count, 3);
    assert_eq!(snap2.unattributed_count, 3);
    // Outlier row (50,000 output in 200ms = 250,000 TPS) must be sanitized to None so peak_tps stays 118.5!
    let outlier = snap2.items.iter().find(|r| r.event_key.starts_with("outlier")).unwrap();
    assert_eq!(outlier.duration_ms, None);
    assert_eq!(outlier.tps, None);
    assert_eq!(snap2.summary.peak_tps, Some(118.5));
    assert_eq!(snap2.summary.timed_requests, 1);

    let legacy = snap2.items.iter().find(|r| r.event_key.starts_with("legacy")).unwrap();
    assert!(!legacy.ts_precise);
    assert_eq!(legacy.duration_ms, None);
    assert_eq!(legacy.tps, None);

    // Verify sub-100ms impossible outlier (5000 output in 60ms = 83,333 TPS) is also sanitized.
    let conn = rusqlite::Connection::open(vault.join("usage.sqlite")).unwrap();
    conn.execute(
        "INSERT INTO events(event_key,message_key,session_key,ts,ts_ms,duration_ms,model,effort,stop_reason,tool_count,speed,source_kind,input,output,creation,cache_read,reasoning,account_key,weak,sidechain) VALUES(?1,NULL,NULL,?2,?3,60,'claude-opus-5-5','','tool_use',1,'','main',10,5000,0,0,NULL,NULL,0,1)",
        rusqlite::params!["sub100ms0000000000000000000000000000000000000000000000000000003", (snapshot_now - 1800) as i64, ((snapshot_now - 1800) * 1000) as i64],
    )
    .unwrap();
    drop(conn);

    let snap3 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    let sub100 = snap3.items.iter().find(|r| r.event_key.starts_with("sub100ms")).unwrap();
    assert_eq!(sub100.duration_ms, None);
    assert_eq!(sub100.tps, None);
    assert_eq!(snap3.summary.timed_requests, 1);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_multi_hop_interleaved_tool_results_and_v5_sql_repair_work() {
    let dir = temp_dir("request-logs-multihop-v5-repair");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();

    // Pre-create a pre-v5 ledger containing an impossible outlier row (50,000 output in 200ms)
    // and NO `duration_outlier_repaired_v5` meta flag so `open_ledger_full` executes the SQL repair.
    let ledger_path = vault.join("usage.sqlite");
    {
        let conn = rusqlite::Connection::open(&ledger_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE events(event_key TEXT PRIMARY KEY,message_key TEXT,session_key TEXT,ts INTEGER NOT NULL,ts_ms INTEGER,duration_ms INTEGER,model TEXT NOT NULL,effort TEXT NOT NULL DEFAULT '',stop_reason TEXT NOT NULL DEFAULT '',tool_count INTEGER NOT NULL DEFAULT 0,speed TEXT NOT NULL DEFAULT '',source_kind TEXT NOT NULL DEFAULT 'main',input INTEGER NOT NULL,output INTEGER NOT NULL,creation INTEGER NOT NULL,cache_read INTEGER NOT NULL,reasoning INTEGER,account_key TEXT,weak INTEGER NOT NULL,sidechain INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE files(file_key TEXT PRIMARY KEY,size INTEGER NOT NULL,mtime INTEGER NOT NULL,offset INTEGER NOT NULL DEFAULT 0,guard TEXT NOT NULL DEFAULT '',effort TEXT NOT NULL DEFAULT '',parser_version INTEGER NOT NULL DEFAULT 4,damaged INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE boundaries(ts INTEGER NOT NULL,account_key TEXT);
             CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO events(event_key,ts,ts_ms,duration_ms,model,input,output,creation,cache_read,weak,sidechain) VALUES('pre_v5_outlier',1761820000,1761820000000,200,'claude-opus-5-5',10,50000,0,0,0,0)",
            [],
        )
        .unwrap();
    }

    // Multi-hop interleaved chain: u-start -> a-chunk-1 -> progress -> u-tool-1 -> u-tool-2 -> a-chunk-2
    let jsonl = projects.join("sess-multihop.jsonl");
    let mut f = fs::File::create(&jsonl).unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-start",
            "sessionId": "sess-multihop",
            "timestamp": "2026-10-30T10:00:00.000Z",
            "message": { "role": "user", "content": "parallel tools" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-chunk-1",
            "parentUuid": "u-start",
            "sessionId": "sess-multihop",
            "requestId": "req-mh-1",
            "timestamp": "2026-10-30T10:02:00.000Z",
            "message": {
                "id": "msg-mh-1",
                "model": "claude-opus-5-5",
                "stop_reason": "tool_use",
                "content": [{ "type": "tool_use", "id": "tu-1", "name": "Read" }],
                "usage": { "input_tokens": 10, "output_tokens": 4000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "progress",
            "uuid": "p-mid",
            "parentUuid": "a-chunk-1",
            "sessionId": "sess-multihop",
            "timestamp": "2026-10-30T10:02:01.000Z"
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-tool-1",
            "parentUuid": "p-mid",
            "sessionId": "sess-multihop",
            "timestamp": "2026-10-30T10:02:02.000Z",
            "message": { "role": "user", "content": "tool 1 done" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-tool-2",
            "parentUuid": "u-tool-1",
            "sessionId": "sess-multihop",
            "timestamp": "2026-10-30T10:02:03.000Z",
            "message": { "role": "user", "content": "tool 2 done" }
        })
    )
    .unwrap();
    writeln!(
        f,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-chunk-2",
            "parentUuid": "u-tool-2",
            "sessionId": "sess-multihop",
            "requestId": "req-mh-1",
            "timestamp": "2026-10-30T10:02:03.300Z",
            "message": {
                "id": "msg-mh-1",
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [{ "type": "text", "text": "done" }],
                "usage": { "input_tokens": 10, "output_tokens": 12000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    drop(f);

    let snapshot_now = usage::parse_iso_epoch_ms("2026-10-30T12:00:00.000Z").unwrap() / 1000;
    let query = usage::logs::RequestLogsQuery {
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

    let snap = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    // 1) Multi-hop interleaved chain must anchor on u-start (10:00:00.000 -> 10:02:03.300 = 123,300ms), NOT 300ms!
    let mh = snap
        .items
        .iter()
        .find(|r| r.output_tokens == 12_000)
        .expect("multi-hop item present");
    assert_eq!(mh.duration_ms, Some(123_300));
    assert_eq!(mh.tps, Some(97.3));

    // 2) Pre-v5 SQL outlier row must actually have duration_ms cleared to NULL in SQLite itself!
    let conn = rusqlite::Connection::open(&ledger_path).unwrap();
    let repaired_duration: Option<i64> = conn
        .query_row(
            "SELECT duration_ms FROM events WHERE event_key='pre_v5_outlier'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(repaired_duration, None);
    let repaired_flag: String = conn
        .query_row(
            "SELECT value FROM meta WHERE key='duration_outlier_repaired_v5'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(repaired_flag, "1");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_synthetic_error_bridge_preserves_duration_across_full_and_incremental_scans() {
    let dir = temp_dir("request-logs-synthetic-bridge");
    let vault = dir.join("vault");
    let home = dir.join("home");
    let projects = home.join(".claude").join("projects").join("demo");
    super::private::directory(&vault).unwrap();
    super::private::directory(&projects).unwrap();

    // Case 1 (full-file scan): u-1 -> a-1 (partial) -> err-synth (<synthetic> Connection lost) -> a-2 (retry chained on err-synth)
    let jsonl_full = projects.join("sess-synth-full.jsonl");
    let mut f1 = fs::File::create(&jsonl_full).unwrap();
    writeln!(
        f1,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-1",
            "sessionId": "sess-synth-full",
            "timestamp": "2026-10-30T11:00:00.000Z",
            "message": { "role": "user", "content": "explain architecture" }
        })
    )
    .unwrap();
    writeln!(
        f1,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-1",
            "parentUuid": "u-1",
            "sessionId": "sess-synth-full",
            "requestId": "req-drop-1",
            "timestamp": "2026-10-30T11:00:05.000Z",
            "message": {
                "id": "msg-drop-1",
                "model": "claude-opus-5-5",
                "content": [{ "type": "text", "text": "Partial answer before drop" }],
                "usage": { "input_tokens": 100, "output_tokens": 50, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    writeln!(
        f1,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "err-synth-1",
            "parentUuid": "a-1",
            "sessionId": "sess-synth-full",
            "isApiErrorMessage": true,
            "timestamp": "2026-10-30T11:00:12.000Z",
            "message": {
                "id": "synth-1",
                "model": "<synthetic>",
                "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }],
                "usage": { "input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    writeln!(
        f1,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-2",
            "parentUuid": "err-synth-1",
            "sessionId": "sess-synth-full",
            "requestId": "req-retry-2",
            "timestamp": "2026-10-30T11:00:25.000Z",
            "message": {
                "id": "msg-retry-2",
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [{ "type": "text", "text": "Complete answer after retry" }],
                "usage": { "input_tokens": 100, "output_tokens": 400, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    drop(f1);

    // Case 2 (incremental cursor boundary): first write u-inc -> err-synth-inc (<synthetic>), scan, then append a-inc chained onto err-synth-inc.
    let jsonl_inc = projects.join("sess-synth-inc.jsonl");
    let mut f2 = fs::File::create(&jsonl_inc).unwrap();
    writeln!(
        f2,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-inc",
            "sessionId": "sess-synth-inc",
            "timestamp": "2026-10-30T11:05:00.000Z",
            "message": { "role": "user", "content": "second prompt" }
        })
    )
    .unwrap();
    writeln!(
        f2,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "err-synth-inc",
            "parentUuid": "u-inc",
            "sessionId": "sess-synth-inc",
            "isApiErrorMessage": true,
            "timestamp": "2026-10-30T11:05:04.000Z",
            "message": {
                "id": "synth-inc",
                "model": "<synthetic>",
                "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }],
                "usage": { "input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    drop(f2);

    let snapshot_now = usage::parse_iso_epoch_ms("2026-10-30T12:00:00.000Z").unwrap() / 1000;
    let query = usage::logs::RequestLogsQuery {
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

    let snap1 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    // Only the two real assistant messages from sess-synth-full should be recorded (zero <synthetic> rows).
    assert_eq!(snap1.total_count, 2);
    let a1 = snap1.items.iter().find(|r| r.output_tokens == 50).expect("a-1 present");
    let a2 = snap1.items.iter().find(|r| r.output_tokens == 400).expect("a-2 present");
    assert_eq!(a1.duration_ms, Some(5_000));
    // a-2 traces through err-synth-1 -> a-1 (11:00:05 -> 11:00:25 = 20_000ms), NOT None!
    assert_eq!(a2.duration_ms, Some(20_000));
    assert_eq!(a2.tps, Some(20.0));

    // Append real assistant response across the cursor boundary onto err-synth-inc (recover_prefix_context path)
    let mut f2_app = fs::OpenOptions::new().append(true).open(&jsonl_inc).unwrap();
    writeln!(
        f2_app,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-inc",
            "parentUuid": "err-synth-inc",
            "sessionId": "sess-synth-inc",
            "requestId": "req-inc-1",
            "timestamp": "2026-10-30T11:05:10.000Z",
            "message": {
                "id": "msg-inc-1",
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [{ "type": "text", "text": "Recovered response" }],
                "usage": { "input_tokens": 100, "output_tokens": 300, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    drop(f2_app);

    let snap2 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap2.total_count, 3);
    let a_inc = snap2
        .items
        .iter()
        .find(|r| r.output_tokens == 300)
        .expect("a-inc present");
    // Incremental prefix recovery skips <synthetic> event_key and bridges err-synth-inc -> u-inc (10_000ms),
    // matching full-file parsing semantics identically.
    assert_eq!(a_inc.duration_ms, Some(10_000));
    assert_eq!(a_inc.tps, Some(30.0));

    // Case 3 (post-offset <synthetic> bridge): cursor stops right after u-pre, then BOTH err-synth-post (<synthetic>)
    // AND a-post (parentUuid = err-synth-post) arrive in the same incremental batch. `parse_file_core` must still
    // load bounded prefix context even though immediate parent `err-synth-post` already exists in post-offset uuid_nodes.
    let jsonl_post_bridge = projects.join("sess-synth-post-bridge.jsonl");
    let mut f3 = fs::File::create(&jsonl_post_bridge).unwrap();
    writeln!(
        f3,
        "{}",
        json!({
            "type": "user",
            "uuid": "u-pre",
            "sessionId": "sess-synth-post-bridge",
            "timestamp": "2026-10-30T11:10:00.000Z",
            "message": { "role": "user", "content": "third prompt before cursor" }
        })
    )
    .unwrap();
    drop(f3);

    let snap_pre = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap_pre.total_count, 3);

    let mut f3_app = fs::OpenOptions::new()
        .append(true)
        .open(&jsonl_post_bridge)
        .unwrap();
    writeln!(
        f3_app,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "err-synth-post",
            "parentUuid": "u-pre",
            "sessionId": "sess-synth-post-bridge",
            "isApiErrorMessage": true,
            "timestamp": "2026-10-30T11:10:03.000Z",
            "message": {
                "id": "synth-post",
                "model": "<synthetic>",
                "content": [{ "type": "text", "text": "API Error: Connection lost mid-response. The response above may be incomplete." }],
                "usage": { "input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    writeln!(
        f3_app,
        "{}",
        json!({
            "type": "assistant",
            "uuid": "a-post",
            "parentUuid": "err-synth-post",
            "sessionId": "sess-synth-post-bridge",
            "requestId": "req-post-1",
            "timestamp": "2026-10-30T11:10:08.000Z",
            "message": {
                "id": "msg-post-1",
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [{ "type": "text", "text": "Recovered response after post-offset synthetic drop" }],
                "usage": { "input_tokens": 100, "output_tokens": 200, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
    )
    .unwrap();
    drop(f3_app);

    let snap3 = usage::logs::read_request_logs_at(&vault, &home, &query, snapshot_now).unwrap();
    assert_eq!(snap3.total_count, 4);
    let a_post = snap3
        .items
        .iter()
        .find(|r| r.output_tokens == 200)
        .expect("a-post present");
    assert_eq!(a_post.duration_ms, Some(8_000));
    assert_eq!(a_post.tps, Some(25.0));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn request_logs_pricing_covers_opus_5_6_and_sonnet_5_6_without_5_0_overcharge() {
    assert_eq!(
        usage::logs::resolve_model_pricing("claude-opus-5-6"),
        (4.00, 20.00, 5.00, 0.20)
    );
    assert_eq!(
        usage::logs::resolve_model_pricing("claude-sonnet-5-6"),
        (2.00, 10.00, 2.50, 0.10)
    );
    assert_eq!(
        usage::logs::speed_cost_multiplier("claude-opus-5-6", "fast"),
        2.0
    );
    assert_eq!(
        usage::logs::speed_cost_multiplier("claude-sonnet-5-6", "fast"),
        1.0
    );
}

#[test]
fn request_logs_haiku_5_5_applies_long_context_tier_above_100k_input() {
    let base = usage::logs::estimate_request_cost("claude-haiku-5-5", 100_000, 1_000, 0, 0, "");
    let expected_base = (100_000.0 * 0.10 + 1_000.0 * 0.50) / 1_000_000.0;
    assert!((base.0 - expected_base).abs() < 1e-12, "got {}", base.0);

    let long_ctx =
        usage::logs::estimate_request_cost("claude-haiku-5-5", 50_000, 1_000, 20_000, 30_001, "");
    let expected_long =
        (50_000.0 * 0.50 + 1_000.0 * 2.50 + 20_000.0 * 0.625 + 30_001.0 * 0.05) / 1_000_000.0;
    let expected_savings = (30_001.0 * (0.50 - 0.05)) / 1_000_000.0;
    assert!(
        (long_ctx.0 - expected_long).abs() < 1e-12,
        "got {}",
        long_ctx.0
    );
    assert!(
        (long_ctx.1 - expected_savings).abs() < 1e-12,
        "got {}",
        long_ctx.1
    );

    let dotted =
        usage::logs::estimate_request_cost("claude-haiku-5.5", 100_001, 0, 0, 0, "");
    assert!((dotted.0 - (100_001.0 * 0.50 / 1_000_000.0)).abs() < 1e-12);
}

#[test]
fn fork_ignore_registry_skips_registered_files_and_old_weak_rows_only() {
    let dir = temp_dir("fork-ignore");
    let vault = dir.join("identity-vault");
    let home = dir.join("home");
    let handoff = dir.join("handoff");
    let project = home.join(".claude/projects/proj");
    super::private::directory(&vault).unwrap();
    super::private::directory(&handoff).unwrap();
    super::private::directory(&project).unwrap();

    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cutoff = now_sec - 120;
    let fork_id = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    let reg_path = handoff.join("fork-ignore-sessions.json");
    let write_reg = |body: &[u8]| fs::write(&reg_path, body).unwrap();

    // Registered scrubbed fork transcript (entire file must be skipped).
    let fork_file = project.join(format!("{fork_id}.jsonl"));
    fs::write(
        &fork_file,
        format!(
            "{{\"type\":\"assistant\",\"timestamp\":{},\"requestId\":\"fork-req\",\"message\":{{\"id\":\"fork-msg\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":500}}}}}}\n",
            json!(chrono::DateTime::from_timestamp(cutoff as i64 - 10, 0).unwrap().to_rfc3339())
        ),
    )
    .unwrap();

    // Claude's new forked session file (not in registry): mixes old weak row, old id'd rows,
    // and a post-cutoff weak row.
    let ts_user = chrono::DateTime::from_timestamp(cutoff as i64 - 12, 0)
        .unwrap()
        .to_rfc3339();
    let ts_weak_old = chrono::DateTime::from_timestamp(cutoff as i64 - 11, 0)
        .unwrap()
        .to_rfc3339();
    let ts_old = chrono::DateTime::from_timestamp(cutoff as i64 - 10, 0)
        .unwrap()
        .to_rfc3339();
    let ts_new = chrono::DateTime::from_timestamp(cutoff as i64 + 10, 0)
        .unwrap()
        .to_rfc3339();
    let session_file = project.join("new-session.jsonl");
    let lines = [
        json!({"type":"user","uuid":"u-0","timestamp":ts_user,"message":{"role":"user","content":"go"}}),
        json!({"type":"assistant","uuid":"a-weak-old","parentUuid":"u-0","timestamp":ts_weak_old,"message":{"model":"sonnet","usage":{"input_tokens":100}}}),
        json!({"type":"assistant","uuid":"a-msg-old","parentUuid":"a-weak-old","timestamp":ts_old,"message":{"id":"msg-1","model":"sonnet","usage":{"input_tokens":11}}}),
        json!({"type":"assistant","uuid":"a-req-old","parentUuid":"a-msg-old","timestamp":ts_old,"requestId":"req-1","message":{"model":"sonnet","usage":{"input_tokens":13}}}),
        json!({"type":"assistant","uuid":"a-weak-new","parentUuid":"a-req-old","timestamp":ts_new,"message":{"model":"sonnet","usage":{"input_tokens":17}}}),
    ];
    let body = lines.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n") + "\n";
    fs::write(&session_file, &body).unwrap();

    // Empty / malformed / wrong-schema / stale / future registries keep legacy behavior.
    let bad_schema = json!({"schema":2,"entries":[{"session_id":fork_id,"created_at_sec":cutoff}]}).to_string();
    let bad_stale = json!({"schema":1,"entries":[{"session_id":fork_id,"created_at_sec":now_sec - 7 * 24 * 3600 - 5}]}).to_string();
    let bad_future = json!({"schema":1,"entries":[{"session_id":fork_id,"created_at_sec":now_sec + 305}]}).to_string();
    for bad in [
        b"{not json".as_slice(),
        bad_schema.as_bytes(),
        bad_stale.as_bytes(),
        bad_future.as_bytes(),
    ] {
        let parsed = usage::ForkIgnore::parse(bad, now_sec);
        assert_eq!(parsed.weak_cutoff_sec(), None);
        assert!(!parsed.skips(&fork_file));
    }

    // Direct parser check: with cutoff=None all 4 rows in new-session.jsonl count; with cutoff
    // set, only the old weak row (100) is suppressed while its uuid still links the duration chain.
    let mut legacy_events = HashMap::new();
    let mut warn = Vec::new();
    usage::parse_file_with_fork_cutoff(&session_file, "tag", &mut legacy_events, &mut warn, None)
        .unwrap();
    assert_eq!(
        legacy_events.values().map(|e| e.counts.input).sum::<u64>(),
        141
    );

    let mut cut_events = HashMap::new();
    usage::parse_file_with_fork_cutoff(
        &session_file,
        "tag",
        &mut cut_events,
        &mut warn,
        Some(cutoff),
    )
    .unwrap();
    assert_eq!(cut_events.values().map(|e| e.counts.input).sum::<u64>(), 41);
    let msg_ev = cut_events
        .values()
        .find(|e| e.counts.input == 11)
        .expect("msg-1 event");
    assert_eq!(
        msg_ev.duration_ms,
        Some(2000),
        "skipped weak row uuid must keep linking duration chain"
    );

    // End-to-end scan through read_at_with_timezone_now: both main projects and cli-slots
    // honor fork-ignore-sessions.json.
    write_reg(
        json!({
            "schema": 1,
            "entries": [
                {"session_id": fork_id, "created_at_sec": cutoff}
            ]
        })
        .to_string()
        .as_bytes(),
    );
    let snap = usage::read_at_with_timezone_now(&vault, &home, "all", None, 0, None, None, now_sec)
        .unwrap();
    assert_eq!(snap.totals.input_tokens, 41);
    assert_eq!(snap.totals.requests, 3);

    // Corrupt registry on a fresh vault behaves identically to having no registry.
    let dir2 = temp_dir("fork-ignore-corrupt");
    let vault2 = dir2.join("identity-vault");
    let home2 = dir2.join("home");
    super::private::directory(&vault2).unwrap();
    super::private::directory(&dir2.join("handoff")).unwrap();
    super::private::directory(&home2.join(".claude/projects/proj")).unwrap();
    fs::write(dir2.join("handoff/fork-ignore-sessions.json"), b"{broken").unwrap();
    fs::write(home2.join(".claude/projects/proj/new-session.jsonl"), &body).unwrap();
    let snap2 =
        usage::read_at_with_timezone_now(&vault2, &home2, "all", None, 0, None, None, now_sec)
            .unwrap();
    assert_eq!(snap2.totals.input_tokens, 141);
    assert_eq!(snap2.totals.requests, 4);

    // Slot directory skip check.
    let slot_id = "0123456789abcdef0123456789abcdef";
    let slot_proj = dir.join("cli-slots").join(slot_id).join("projects/proj");
    super::private::directory(&slot_proj).unwrap();
    fs::write(
        slot_proj.join(format!("{fork_id}.jsonl")),
        format!(
            "{{\"type\":\"assistant\",\"timestamp\":{},\"requestId\":\"slot-fork\",\"message\":{{\"id\":\"slot-msg\",\"model\":\"sonnet\",\"usage\":{{\"input_tokens\":777}}}}}}\n",
            json!(ts_old)
        ),
    )
    .unwrap();
    let collected = usage::collect_slot_usage(
        &vault,
        &dir.join("cli-slots").join(slot_id),
        "opaque-slot-account",
    );
    assert_eq!(collected, 0);

    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(dir2);
}

#[test]
fn snapshot_cache_key_changes_when_quota_and_slot_side_files_change() {
    let dir = temp_dir("cache-key-sides");
    let vault = dir.join("identity-vault");
    let home = dir.join("home");
    super::private::directory(&vault).unwrap();
    super::private::directory(&home).unwrap();
    let ledger = vault.join("usage.sqlite");
    fs::write(&ledger, b"ledger").unwrap();

    let key = || {
        usage::snapshot_cache_key(&vault, &home, &ledger, "all", None, 0, None, None, 1_700_000_000)
            .expect("cache key")
    };

    let k0 = key();
    fs::write(dir.join("quota_ledger.json"), b"{\"v\":1}").unwrap();
    let k1 = key();
    assert_ne!(k0, k1, "quota_ledger.json must invalidate cache key");

    fs::write(dir.join("quota_ledger.json"), b"{\"v\":100}").unwrap();
    let k2 = key();
    assert_ne!(k1, k2, "quota_ledger.json update must invalidate cache key");

    fs::write(vault.join("quota_web_metadata.json"), b"{}").unwrap();
    let k3 = key();
    assert_ne!(k2, k3, "quota_web_metadata.json must invalidate cache key");

    fs::write(vault.join(super::subscription::FILE_NAME), b"{}").unwrap();
    let k4 = key();
    assert_ne!(k3, k4, "manual_subscriptions.json must invalidate cache key");

    let slot_dir = dir
        .join("cli-slots")
        .join("0123456789abcdef0123456789abcdef");
    super::private::directory(&slot_dir).unwrap();
    fs::write(slot_dir.join(".slot-lease.json"), b"{}").unwrap();
    let k5 = key();
    assert_ne!(k4, k5, "slot lease file must invalidate cache key");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn oversized_3mib_assistant_line_streams_without_loss_or_damage() {
    let dir = temp_dir("oversized-stream");
    let path = dir.join("big.jsonl");
    let giant_b64 = "A".repeat(3 * 1024 * 1024 + 1024);
    let rec1 = format!(
        "{{\"type\":\"assistant\",\"uuid\":\"u-big-1\",\"timestamp\":\"2026-12-28T10:00:00.500Z\",\"sessionId\":\"sess-big\",\"requestId\":\"req_big_01\",\"isSidechain\":false,\"message\":{{\"id\":\"msg_big_01\",\"model\":\"claude-opus-5-6\",\"stop_reason\":\"tool_use\",\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}},{{\"type\":\"tool_use\",\"id\":\"toolu_big_1\",\"name\":\"Read\",\"input\":{{\"file_path\":\"x\"}}}}],\"usage\":{{\"input_tokens\":120,\"output_tokens\":45,\"cache_creation_input_tokens\":30,\"cache_read_input_tokens\":900,\"speed\":\"fast\"}}}}}}\n",
        giant_b64
    );
    let rec2 = "{\"type\":\"assistant\",\"uuid\":\"u-after\",\"parentUuid\":\"u-big-1\",\"timestamp\":\"2026-12-28T10:00:02.500Z\",\"sessionId\":\"sess-big\",\"requestId\":\"req_big_02\",\"message\":{\"id\":\"msg_big_02\",\"model\":\"claude-sonnet-5-6\",\"usage\":{\"input_tokens\":10,\"output_tokens\":20}}}\n";
    let mut payload = Vec::with_capacity(rec1.len() + rec2.len());
    payload.extend_from_slice(rec1.as_bytes());
    payload.extend_from_slice(rec2.as_bytes());
    fs::write(&path, &payload).unwrap();

    let mut events = HashMap::new();
    let mut warnings = Vec::new();
    let (size, _mtime, complete) =
        usage::parse_file(&path, "big-tag", &mut events, &mut warnings).expect("parse ok");
    assert!(complete, "oversized line must not set damaged=true");
    assert_eq!(size, payload.len() as u64);
    assert!(
        !warnings.iter().any(|w| w == "invalid_records"),
        "unexpected warnings: {warnings:?}"
    );
    assert_eq!(events.len(), 2, "both oversized and trailing records must be parsed");
    let big_ev = events
        .values()
        .find(|e| e.model == "claude-opus-5-6")
        .expect("oversized event missing");
    assert_eq!(big_ev.counts.input, 120);
    assert_eq!(big_ev.counts.output, 45);
    assert_eq!(big_ev.counts.creation, 30);
    assert_eq!(big_ev.counts.read, 900);
    assert_eq!(big_ev.tool_count, 1);
    assert_eq!(big_ev.stop_reason, "tool_use");
    assert_eq!(big_ev.speed, "fast");
    let after_ev = events
        .values()
        .find(|e| e.model == "claude-sonnet-5-6")
        .expect("trailing event missing");
    assert_eq!(after_ev.duration_ms, Some(2000));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn mark_external_gap_ignores_transient_missing_live_key() {
    let dir = temp_dir("gap-transient");
    let vault = dir.join("identity-vault");
    let home = dir.join("home");
    super::private::directory(&vault).unwrap();
    super::private::directory(&home).unwrap();
    let conn = usage::open_ledger(&vault.join("usage.sqlite")).unwrap();
    conn.execute(
        "INSERT INTO boundaries(ts, account_key) VALUES(?1, ?2)",
        rusqlite::params![1_700_000_000i64, "acct_prev_key"],
    )
    .unwrap();
    // Home has no `.claude.json` so `live_account_key` returns `None` (simulates transient read failure).
    usage::mark_external_gap(&conn, &vault, &home);
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM boundaries WHERE account_key IS NULL", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0, "transient missing live key must not insert NULL boundary");

    let _ = fs::remove_dir_all(dir);
}
