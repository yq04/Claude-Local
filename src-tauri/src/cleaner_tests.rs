// [INPUT]: 隔离临时目录/Windows 子进程 AppData、脱敏配置、清理事务与当前用户官方原生 CLI 版本路径。
// [OUTPUT]: 白名单、设备/客户端/实验/诊断状态保留、配置与组织范围、直接删除、大目录统计、快照保护、真实日志次序与原生版本/可丢弃进程验证；S13仅跑临时与纯值过滤。
// [POS]: 仅操作测试数据，进程样本由本机编译并握手确认启动，避免重用 Apple 平台二进制，不访问现有 Claude 数据。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::*;
#[cfg(windows)]
fn junction(source: &Path, target: &Path) {
    assert!(std::process::Command::new("cmd.exe")
        .args(["/D", "/C", "mklink", "/J"])
        .arg(target.to_string_lossy().replace('/', "\\"))
        .arg(source.to_string_lossy().replace('/', "\\"))
        .output()
        .unwrap()
        .status
        .success());
}

#[test]
fn folder_scope_preserves_project_assets_and_refuses_outside_targets() {
    let f = Fixture::new();
    let outside = Fixture::new();
    f.file("repo/.claude/projects/session.jsonl", "history");
    f.file("repo/.claude/cache/data", "cache");
    f.file("repo/.claude/settings.local.json", "permissions");
    f.file("repo/.claude/.credentials.json", "credential");
    f.file("repo/.claude/skills/SKILL.md", "skill");
    f.file("repo/CLAUDE.md", "instructions");
    f.file("repo/.claude.json.backup.1", "old configuration");
    f.file(
        "node_modules/ignored/.claude/projects/session.jsonl",
        "dependency",
    );
    outside.file(".claude/projects/session.jsonl", "outside");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside.0, f.0.join("linked")).unwrap();
    #[cfg(windows)]
    junction(&outside.0, &f.0.join("linked"));
    let plan = folder::collect(&f.0, &Reporter::channel(None)).unwrap();
    assert_eq!(plan.items.len(), 3);
    assert_eq!(plan.folder, f.0.to_string_lossy());
    assert!(plan.items.iter().all(|i| identity(i, &f.0).is_ok()));
    assert!(plan.items.iter().all(|i| identity(i, &outside.0).is_err()));
    let ids = plan.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    assert!(
        perform_items(
            &f.0,
            &selected(&plan, &ids).unwrap(),
            &Cleaner::default(),
            || Ok(false),
            &Reporter::channel(None)
        )
        .unwrap()
        .completed
    );
    for name in [
        "repo/.claude/settings.local.json",
        "repo/.claude/.credentials.json",
        "repo/.claude/skills/SKILL.md",
        "repo/CLAUDE.md",
        "node_modules/ignored/.claude/projects/session.jsonl",
    ] {
        assert!(f.0.join(name).exists());
    }
    assert!(outside.0.join(".claude/projects/session.jsonl").exists());
    assert!(folder::validate(&f.0.join("linked")).is_err());
    assert!(folder::validate(&f.0.join("repo/CLAUDE.md")).is_err());
}
#[test]
fn dropped_session_subfolder_keeps_sibling_sessions() {
    let f = Fixture::new();
    f.file(".claude/projects/a/session.jsonl", "a");
    f.file(".claude/projects/b/session.jsonl", "b");
    let root = f.0.join(".claude/projects/a");
    let plan = folder::collect(&root, &Reporter::channel(None)).unwrap();
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].path, root.to_string_lossy());
    perform_items(
        &root,
        &plan.items,
        &Cleaner::default(),
        || Ok(false),
        &Reporter::channel(None),
    )
    .unwrap();
    assert!(f.0.join(".claude/projects/b/session.jsonl").exists());
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let pid = std::process::id();
        let p = std::env::temp_dir().join(format!("rf-cleaner-test-{pid}-{id}-{unique}"));
        fs::create_dir(&p).unwrap();
        Self(canonicalize(p).unwrap())
    }
    fn file(&self, name: &str, value: &str) {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, value).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn discovers_supported_data_and_preserves_personal_assets() {
    let f = Fixture::new();
    f.file(".claude/cache/data", "cache");
    f.file(".claude/projects/project/session.jsonl", "history");
    f.file(".claude/skills/skill/SKILL.md", "keep");
    f.file(".claude/plugins/plugin", "keep");
    f.file(
        ".claude/settings.json",
        r#"{"permissions":{"allow":["Read"]}}"#,
    );
    f.file(
        ".claude.json",
        r#"{"oauthAccount":{"accountUuid":"fictional"},"userID":"old","projects":{"/my-project":{}}}"#,
    );
    f.file("unrelated/.claude.json", r#"{"userID":"unrelated"}"#);
    let plan = collect(&f.0, None).unwrap();
    assert!(plan.items.iter().any(|i| i.group == "cache"));
    assert!(plan.items.iter().any(|i| i.group == "history"));
    assert!(plan.items.iter().any(|i| i.group == "account"));
    assert!(!plan
        .items
        .iter()
        .any(|i| ["skills", "plugins", "settings.json", "unrelated"]
            .iter()
            .any(|name| i.path.contains(name))));
    assert_eq!(
        fs::read_to_string(f.0.join(".claude/skills/skill/SKILL.md")).unwrap(),
        "keep"
    );
}
#[test]
fn ignores_linked_targets() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("outside")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(f.0.join("outside"), f.0.join(".claude")).unwrap();
    #[cfg(windows)]
    junction(&f.0.join("outside"), &f.0.join(".claude"));
    assert!(collect(&f.0, None).unwrap().items.is_empty());
}
#[test]
fn rejects_stale_or_unknown_targets() {
    let f = Fixture::new();
    f.file(
        ".claude.json",
        r#"{"oauthAccount":{"accountUuid":"fictional"},"userID":"old"}"#,
    );
    let plan = collect(&f.0, None).unwrap();
    let i = &plan.items[0];
    assert!(identity(i, &f.0).is_ok());
    assert!(selected(&plan, &["unknown".into()]).is_err());
    assert_eq!(
        selected(&plan, &[i.id.clone(), i.id.clone()])
            .unwrap()
            .len(),
        1
    );
    fs::rename(f.0.join(".claude.json"), f.0.join("old")).unwrap();
    f.file(
        ".claude.json",
        r#"{"oauthAccount":{"accountUuid":"fictional"},"userID":"old"}"#,
    );
    assert!(identity(i, &f.0).is_err());
}
#[cfg(unix)]
#[test]
fn matches_only_current_user_and_exact_claude_processes() {
    let root = home().unwrap();
    let official = format!(
        "501 46 {}/.local/share/claude/versions/2.1.296",
        root.display()
    );
    assert_eq!(
        process_row(&official, &[], 501).unwrap().name,
        "Claude Code"
    );
    assert!(process_row("501 46 /tmp/.local/share/claude/versions/2.1.296", &[], 501).is_none());
    assert!(process_row(
        &format!(
            "501 46 {}/.local/share/claude/versions/custom",
            root.display()
        ),
        &[],
        501
    )
    .is_none());
    assert!(process_row("501 42 /tmp/claude", &[], 501).is_some());
    assert!(process_row("501 43 /tmp/claude.exe", &[], 501).is_some());
    assert!(process_row("502 42 /tmp/claude", &[], 501).is_none());
    assert!(process_row("501 42 /tmp/claude-code-vm", &[], 501).is_some());
    assert!(process_row("501 42 /tmp/.claude/worktrees/im-launch", &[], 501).is_none());
    assert!(process_row("501 42 /tmp/claude-code-vm-backup", &[], 501).is_none());
    assert!(process_row("501 1 /tmp/claude", &[], 501).is_none());
    let app = process_row(
        "501 42 /Applications/Claude.app/Contents/MacOS/Claude",
        &[42],
        501,
    )
    .unwrap();
    assert_eq!(app.name, "Claude Desktop");
    let helper = process_row("501 44 /Applications/Claude.app/Contents/Frameworks/Claude Helper (Renderer).app/Contents/MacOS/Claude Helper (Renderer)", &[44], 501).unwrap();
    assert_eq!(helper.name, "Claude Helper (Renderer)");
    assert!(process_row("501 45 /usr/bin/node", &[], 501).is_none());
    assert_eq!(
        process_row("501 45 /usr/bin/node", &[45], 501)
            .unwrap()
            .name,
        "Claude Code"
    );
}
#[cfg(unix)]
#[test]
fn ends_only_the_captured_disposable_process() {
    let f = Fixture::new();
    let executable = f.0.join("claude");
    f.file(
        "process.c",
        "#include <stdio.h>\n#include <unistd.h>\nint main(void) { puts(\"READY\"); fflush(stdout); sleep(30); return 0; }\n",
    );
    // ----- 自编译样本并等待启动握手；不复制带有平台身份的系统二进制 -----
    let compilation = std::process::Command::new("cc")
        .arg(f.0.join("process.c"))
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compilation.status.success(),
        "临时进程编译失败：{}",
        String::from_utf8_lossy(&compilation.stderr)
    );
    let mut child = std::process::Command::new(&executable)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut ready = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(child.stdout.take().unwrap()),
        &mut ready,
    )
    .unwrap();
    assert_eq!(ready, "READY\n", "测试样本必须完成启动后再验证进程边界");
    let target = ClaudeProcess {
        pid: child.id() as i32,
        name: "claude".into(),
        executable: executable.to_string_lossy().into_owned(),
    };
    let mismatched = ClaudeProcess {
        executable: "/wrong/claude".into(),
        ..target.clone()
    };
    signal_same_process(&mismatched, 9).unwrap();
    assert!(child.try_wait().unwrap().is_none());
    signal_same_process(&target, 9).unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success());
}

#[test]
fn nested_file_changes_invalidate_directory_snapshot() {
    let f = Fixture::new();
    f.file(".claude/cache/nested/file", "before");
    let scan = collect(&f.0, None).unwrap();
    let item = scan.items.iter().find(|i| i.group == "cache").unwrap();
    assert!(identity(item, &f.0).is_ok());
    f.file(".claude/cache/nested/file", "changed");
    assert!(identity(item, &f.0).is_err());
}
#[cfg(target_os = "macos")]
#[test]
fn desktop_cleaning_preserves_personal_configuration() {
    let f = Fixture::new();
    f.file("Library/Application Support/Claude/Cache/file", "cache");
    let scan = collect(&f.0, None).unwrap();
    let all = selected(
        &scan,
        &scan.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].path.ends_with("/Claude/Cache"));
    f.file(
        "Library/Application Support/Claude/claude_desktop_config.json",
        "personal MCP configuration",
    );
    f.file(
        "Library/Application Support/Claude/plugins/personal",
        "personal plugin",
    );
    perform_items(
        &f.0,
        &all,
        &Cleaner::default(),
        || Ok(false),
        &Reporter::channel(None),
    )
    .unwrap();
    assert!(f
        .0
        .join("Library/Application Support/Claude/claude_desktop_config.json")
        .exists());
    assert!(f
        .0
        .join("Library/Application Support/Claude/plugins/personal")
        .exists());
}
#[test]
fn s13_account_cleanup_preserves_device_and_client_state() {
    let before = serde_json::json!({"oauthAccount":{"accountUuid":"fictional-a"},
        "primaryApiKey":"fictional-key", "customApiKeyResponses":{"fixture":true},
        "userID":"device-user", "machineID":"device-machine", "anonymousId":"device-anonymous",
        "remoteControlMachineId":"device-remote", "numStartups":42, "firstStartTime":"old",
        "tipsHistory":{"keep":1}, "cachedExperimentData":{"keep":true},
        "cachedGrowthBookFeatures":{"flag":true}, "cachedGrowthBookFeaturesAt":1700000000123u64,
        "cachedGrowthBookFeaturesTimestamp":1700000000000u64, "cachedStatsigGates":{"gate":true},
        "cachedDynamicConfigs":{"cfg":1}, "groveConfigCache":{"foreign":{"keep":true}},
        "metricsStatusCacheByPrincipal":{"foreign":{"keep":true}}, "summonSidKey":"sid-1",
        "projects":{"keep":{}}, "mcpServers":{"keep":{}}, "theme":"dark"});
    let expected_removed = [
        "oauthAccount",
        "primaryApiKey",
        "customApiKeyResponses",
        "cachedGrowthBookFeatures",
        "cachedGrowthBookFeaturesAt",
        "cachedGrowthBookFeaturesTimestamp",
        "cachedStatsigGates",
        "cachedDynamicConfigs",
        "groveConfigCache",
        "metricsStatusCacheByPrincipal",
        "summonSidKey",
    ];
    let (after, removed) =
        config::transform(&before.to_string(), config::EditKind::Account).unwrap();
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    for key in expected_removed {
        assert!(after.get(key).is_none(), "expected {key} removed");
        assert!(removed.iter().any(|k| k == key), "missing {key} in removed");
    }
    for (key, value) in before.as_object().unwrap() {
        if !expected_removed.contains(&key.as_str()) {
            assert_eq!(after.get(key), Some(value), "preserve {key}");
        }
    }
}

#[test]
fn maintain_account_caches_report_unconditionally_clears_remote_settings() {
    let f = Fixture::new();
    f.file(
        ".claude.json",
        r#"{"oauthAccount":{"accountUuid":"acct-keep","organizationUuid":"org-keep"}}"#,
    );
    f.file(
        ".claude/remote-settings.json",
        r#"{"orgPolicy":"previous-org-policy"}"#,
    );
    f.file(".claude/statsig/cache.json", r#"{"gates":{}}"#);

    let report = super::identity::maintain_account_caches_report(&f.0).unwrap();
    assert!(report.caches_removed >= 2);
    assert!(
        !f.0.join(".claude/remote-settings.json").exists(),
        ".claude/remote-settings.json must be unconditionally removed by maintain_account_caches_report"
    );
    assert!(!f.0.join(".claude/statsig").exists());
}
#[test]
fn account_reset_preserves_projects_and_mcp_and_removes_only_known_account_keys() {
    let original = r#"{"oauthAccount":{"token":"test-only"},"userID":"old","machineID":"old","projects":{"/source":{}},"mcpServers":{"server":{}},"unknown":9}"#;
    let (updated, keys) = config::transform(original, config::EditKind::Account).unwrap();
    let value: serde_json::Value = serde_json::from_str(&updated).unwrap();
    assert!(value.get("oauthAccount").is_none());
    assert_eq!(value["userID"], "old");
    assert_eq!(value["machineID"], "old");
    assert!(value["projects"]["/source"].is_object());
    assert!(value["mcpServers"]["server"].is_object());
    assert_eq!(value["unknown"], 9);
    assert!(!keys.join(" ").contains("test-only"));
}
#[test]
fn settings_cleanup_preserves_telemetry_hooks_permissions_and_unrelated_secrets() {
    let original = r#"{"env":{"ANTHROPIC_API_KEY":"test-only","HTTPS_PROXY":"test-proxy","GRPC_PROXY":"http://127.0.0.1:7897","grpc_proxy":"http://127.0.0.1:7897","DISABLE_TELEMETRY":"1","CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC":"1","OTHER_SECRET":"keep"},"hooks":{"Stop":[]},"permissions":{"allow":["Read"]},"model":"keep"}"#;
    let (updated, removed) = config::transform(original, config::EditKind::Settings).unwrap();
    let value: serde_json::Value = serde_json::from_str(&updated).unwrap();
    assert!(value["env"].get("ANTHROPIC_API_KEY").is_none());
    assert!(value["env"].get("GRPC_PROXY").is_none());
    assert!(value["env"].get("grpc_proxy").is_none());
    assert!(removed.iter().any(|k| k == "env.GRPC_PROXY"));
    assert!(removed.iter().any(|k| k == "env.grpc_proxy"));
    assert_eq!(value["env"]["DISABLE_TELEMETRY"], "1");
    assert_eq!(value["env"]["OTHER_SECRET"], "keep");
    assert_eq!(value["hooks"]["Stop"], serde_json::json!([]));
    assert_eq!(value["model"], "keep");
    assert!(config::transform("{invalid", config::EditKind::Settings).is_err());
    assert!(config::transform(r#"{"env":[]}"#, config::EditKind::Settings).is_err());
}
#[test]
fn account_cleanup_removes_v2_1_322_org_picker_and_subscription_keys() {
    let before = serde_json::json!({
        "userID": "device-user",
        "fable52OrgPickMoveDone": true,
        "fable52OrgPickMoveWaitingSince": 1700000000000u64,
        "hasAvailableSubscription": true,
        "subscriptionNoticeCount": 3,
        "opusProMigrationComplete": true,
        "sonnet1m45MigrationComplete": true
    });
    let (after, removed) =
        config::transform(&before.to_string(), config::EditKind::Account).unwrap();
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["userID"], "device-user");
    for key in [
        "fable52OrgPickMoveDone",
        "fable52OrgPickMoveWaitingSince",
        "hasAvailableSubscription",
        "subscriptionNoticeCount",
        "opusProMigrationComplete",
        "sonnet1m45MigrationComplete",
    ] {
        assert!(after.get(key).is_none(), "expected {key} removed");
        assert!(removed.iter().any(|k| k == key));
    }
}
#[test]
fn account_cleanup_removes_v2_1_354_privacy_passes_and_window_keys() {
    let before = serde_json::json!({
        "userID": "device-user",
        "cachedExperimentData": {"keep": true},
        "passesLastSeenByOrg": {"org-foreign": {"limit": 3, "remaining": 2}},
        "privacyCheckupCache": {"acct-foreign": {"orgUuid": "org-foreign", "savedAt": 1}},
        "privacyCheckupShown": {"acct-foreign": {"eventId": "evt-1"}},
        "autoCompactOffer": {"acct-foreign": true},
        "lowerAutoWindowAskedOf": ["acct-foreign", "org-foreign"],
        "groveChoiceSeenAt": {"acct-foreign": 1700000000000u64},
        "autoDefaultNoticeOnAccount": true,
        "savedModelSuccessorShown": true,
        "apiCreditLinkStatusCache": {"org-foreign": {"linked": false}}
    });
    let (after, removed) =
        config::transform(&before.to_string(), config::EditKind::Account).unwrap();
    let after: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after["userID"], "device-user");
    assert_eq!(after["cachedExperimentData"], serde_json::json!({"keep": true}));
    for key in [
        "passesLastSeenByOrg",
        "privacyCheckupCache",
        "privacyCheckupShown",
        "autoCompactOffer",
        "lowerAutoWindowAskedOf",
        "groveChoiceSeenAt",
        "autoDefaultNoticeOnAccount",
        "savedModelSuccessorShown",
        "apiCreditLinkStatusCache",
    ] {
        assert!(after.get(key).is_none(), "expected {key} removed");
        assert!(removed.iter().any(|k| k == key));
    }
}
#[test]
fn shell_and_git_cleanups_do_not_remove_unrelated_commands() {
    let shell = "# HTTPS_PROXY=comment\nexport HTTPS_PROXY='test-only'\nexport ANTHROPIC_API_KEY='test-only'\nexport HTTPS_PROXY=foo; echo keep\nexport KEEP=1\necho proxy\n";
    let (updated, keys) = config::transform(shell, config::EditKind::Shell).unwrap();
    assert_eq!(keys, vec!["ANTHROPIC_API_KEY", "HTTPS_PROXY"]);
    assert!(updated.contains("HTTPS_PROXY=comment"));
    assert!(updated.contains("foo; echo keep"));
    assert!(updated.contains("export KEEP=1"));
    let git = "[http]\n proxy = test-only\n sslVerify = true\n[remote \"origin\"]\n proxy = keep\n";
    let (updated, _) = config::transform(git, config::EditKind::Git).unwrap();
    assert!(!updated.contains("test-only"));
    assert!(updated.contains("sslVerify = true"));
    assert!(updated.contains("proxy = keep"));
}
#[test]
fn organization_search_stays_in_claude_sessions_and_does_not_follow_links() {
    let f = Fixture::new();
    let org = "org-12345678";
    f.file(
        ".claude/projects/a/match.jsonl",
        r#"{"org_id":"org-12345678"}"#,
    );
    f.file(
        ".claude/projects/a/other.jsonl",
        r#"{"org_id":"org-123456789"}"#,
    );
    f.file("source/private.json", r#"{"org_id":"org-12345678"}"#);
    #[cfg(unix)]
    std::os::unix::fs::symlink(f.0.join("source"), f.0.join(".claude/projects/link")).unwrap();
    #[cfg(windows)]
    junction(&f.0.join("source"), &f.0.join(".claude/projects/link"));
    let (files, complete) = targets::org_files(&f.0, org).unwrap();
    assert!(complete);
    assert_eq!(files.len(), 1);
    assert!(files[0].ends_with("match.jsonl"));
    assert!(targets::org_files(&f.0, "../source").is_err());
}
#[test]
fn direct_cleanup_removes_selected_data_and_backups_without_copies() {
    let f = Fixture::new();
    f.file(".claude/cache/data", "cache");
    f.file(".claude/projects/a/history.jsonl", "conversation");
    f.file(".claude/skills/keep/SKILL.md", "skill");
    f.file(".claude/plugins/keep", "plugin");
    f.file("ClaudeBackups/requirement-french-old/data", "old backup");
    f.file(".claude/backups/.claude.json.backup.1", "old configuration");
    f.file(".claude.json.backup.2", "old configuration");
    f.file(
        ".claude.json",
        r#"{"userID":"old","mcpServers":{"keep":{}}}"#,
    );
    f.file(".npmrc", "proxy=test-only\nregistry=keep\n");
    f.file("outside-secret", "outside");
    #[cfg(unix)]
    std::os::unix::fs::symlink(f.0.join("outside-secret"), f.0.join(".claude/cache/link")).unwrap();
    let scan = collect(&f.0, None).unwrap();
    assert_eq!(
        scan.items.iter().filter(|i| i.group == "backups").count(),
        3
    );
    let items = selected(
        &scan,
        &scan.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
    )
    .unwrap();
    let reporter = Reporter::channel(None);
    let result = perform_items(&f.0, &items, &Cleaner::default(), || Ok(false), &reporter).unwrap();
    assert!(result.completed);
    assert_eq!(result.cleaned, items.len());
    for path in [
        ".claude/cache",
        ".claude/projects",
        "ClaudeBackups",
        ".claude/backups",
        ".claude.json.backup.2",
    ] {
        assert!(!f.0.join(path).exists());
    }
    assert_eq!(
        fs::read_to_string(f.0.join("outside-secret")).unwrap(),
        "outside"
    );
    assert_eq!(
        fs::read_to_string(f.0.join(".claude/skills/keep/SKILL.md")).unwrap(),
        "skill"
    );
    assert_eq!(
        fs::read_to_string(f.0.join(".claude/plugins/keep")).unwrap(),
        "plugin"
    );
    assert_eq!(
        fs::read_to_string(f.0.join(".npmrc")).unwrap(),
        "registry=keep\n"
    );
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.0.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(value["userID"], "old");
    assert!(value["mcpServers"]["keep"].is_object());
    let events = reporter.events();
    assert!(!events
        .iter()
        .any(|e| e.stage() == "backup" || e.stage() == "restore"));
    let success_counts: Vec<_> = events
        .iter()
        .filter(|e| e.message().starts_with("已清理："))
        .map(|e| e.current())
        .collect();
    assert_eq!(success_counts, (1..=items.len()).collect::<Vec<_>>());
    assert!(!events
        .iter()
        .any(|e| e.message().contains("test-only") || e.message().contains("conversation")));
    assert!(collect(&f.0, None).unwrap().items.is_empty());
}
#[test]
fn interrupted_cleanup_reports_partial_and_keeps_remaining_data() {
    let f = Fixture::new();
    f.file(".claude/cache/data", "cache");
    f.file(".claude/projects/a/history.jsonl", "history");
    let scan = collect(&f.0, None).unwrap();
    let calls = std::cell::Cell::new(0);
    let reporter = Reporter::channel(None);
    let result = perform_items(
        &f.0,
        &scan.items,
        &Cleaner::default(),
        || {
            let count = calls.get();
            calls.set(count + 1);
            Ok(count > 0)
        },
        &reporter,
    )
    .unwrap();
    let events = reporter.events();
    let failed = events
        .iter()
        .position(|e| e.stage() == "clean" && e.status() == "error")
        .unwrap();
    assert_eq!(events[failed].current(), 1);
    assert!(!events[failed + 1..]
        .iter()
        .any(|e| e.status() == "running" && e.stage() == "clean"));
    assert!(!result.completed);
    assert_eq!(result.cleaned, 1);
    assert_eq!(result.errors.len(), 1);
    assert!(f.0.join(".claude/projects/a/history.jsonl").exists());
    assert!(!f.0.join("ClaudeBackups").exists());
}
#[test]
fn stale_snapshot_stops_before_any_delete() {
    let f = Fixture::new();
    f.file(".claude/cache/data", "keep");
    let scan = collect(&f.0, None).unwrap();
    f.file(".claude/cache/data", "new");
    let reporter = Reporter::channel(None);
    let error = perform_items(
        &f.0,
        &scan.items,
        &Cleaner::default(),
        || Ok(false),
        &reporter,
    )
    .err()
    .unwrap();
    reporter.fail(&error);
    assert_eq!(reporter.events().last().unwrap().stage(), "validate");
    assert!(!reporter.events().iter().any(|e| e.stage() == "clean"));
    assert_eq!(
        fs::read_to_string(f.0.join(".claude/cache/data")).unwrap(),
        "new"
    );
}

#[test]
fn node_claude_entry_is_identified_and_unrelated_node_is_preserved() {
    struct Children(Vec<std::process::Child>);
    impl Drop for Children {
        fn drop(&mut self) {
            for child in &mut self.0 {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
    let f = Fixture::new();
    f.file(
        "node_modules/@anthropic-ai/claude-code/cli.js",
        "setInterval(()=>{},1000)",
    );
    f.file("other.js", "setInterval(()=>{},1000)");
    let mut children = Children(vec![
        std::process::Command::new("node")
            .arg(f.0.join("node_modules/@anthropic-ai/claude-code/cli.js"))
            .spawn()
            .unwrap(),
        std::process::Command::new("node")
            .arg(f.0.join("other.js"))
            .spawn()
            .unwrap(),
    ]);
    let pid = children.0[0].id() as i32;
    let other = children.0[1].id() as i32;
    let mut target = None;
    for _ in 0..20 {
        let current = processes().unwrap();
        assert!(!current.iter().any(|p| p.pid == other));
        target = current.into_iter().find(|p| p.pid == pid);
        if target.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let target = target.expect("必须识别 Node 启动的官方 CLI 入口");
    assert_eq!(target.name, "Claude Code");
    #[cfg(windows)]
    {
        let mut stale = target.clone();
        stale.created ^= 1;
        signal_same_process(&stale, 9).unwrap();
        assert!(children.0[0].try_wait().unwrap().is_none());
        let serialized = serde_json::to_string(&target).unwrap();
        assert!(!serialized.contains("created") && !serialized.contains("executable"));
    }
    signal_same_process(&target, 9).unwrap();
    assert!(!children.0[0].wait().unwrap().success());
    assert!(children.0[1].try_wait().unwrap().is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn linux_cleanup_uses_xdg_cache_paths_and_preserves_desktop_configuration() {
    let f = Fixture::new();
    f.file(".cache/claude-cli-nodejs/data", "cache");
    f.file(".config/Claude/Cache/data", "cache");
    f.file(".config/Claude/claude_desktop_config.json", "settings");
    f.file(
        "Library/Caches/claude-cli-nodejs/data",
        "not a Linux target",
    );
    let plan = collect(&f.0, None).unwrap();
    assert_eq!(plan.items.len(), 2);
    let state = Cleaner::default();
    let result = perform_items(
        &f.0,
        &plan.items,
        &state,
        || Ok(false),
        &Reporter::channel(None),
    )
    .unwrap();
    assert!(result.completed);
    assert!(f
        .0
        .join(".config/Claude/claude_desktop_config.json")
        .exists());
    assert!(f.0.join("Library/Caches/claude-cli-nodejs/data").exists());
}

#[cfg(windows)]
#[test]
fn windows_desktop_storage_preserves_mcp_plugins_and_programs() {
    let f = Fixture::new();
    for desktop in [
        "AppData/Roaming/Claude",
        "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude",
    ] {
        f.file(&format!("{desktop}/Cache/data"), "cache");
        f.file(
            &format!("{desktop}/Local Storage/token"),
            "local login state",
        );
        f.file(
            &format!("{desktop}/claude_desktop_config.json"),
            "personal MCP",
        );
        f.file(&format!("{desktop}/plugins/personal"), "personal plugin");
    }
    f.file(
        "AppData/Local/AnthropicClaude/Claude.exe",
        "installed program",
    );
    let plan = collect(&f.0, None).unwrap();
    perform_items(
        &f.0,
        &plan.items,
        &Cleaner::default(),
        || Ok(false),
        &Reporter::channel(None),
    )
    .unwrap();
    for desktop in [
        "AppData/Roaming/Claude",
        "AppData/Local/Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming/Claude",
    ] {
        assert!(!f.0.join(desktop).join("Cache").exists());
        assert!(!f.0.join(desktop).join("Local Storage").exists());
        assert!(f
            .0
            .join(desktop)
            .join("claude_desktop_config.json")
            .exists());
        assert!(f.0.join(desktop).join("plugins/personal").exists());
    }
    assert!(f
        .0
        .join("AppData/Local/AnthropicClaude/Claude.exe")
        .exists());
}

#[test]
fn large_directory_is_fully_measured_and_cleaned_with_snapshot_protection() {
    let f = Fixture::new();
    f.file(".claude/cache/nested/keep-counted", "data");
    f.file(".claude/skills/personal/SKILL.md", "keep");
    let cache = f.0.join(".claude/cache");
    for index in 0..30_005 {
        fs::write(cache.join(format!("entry-{index:05}")), b"x").unwrap();
    }
    let scan = collect(&f.0, None).unwrap();
    let item = scan
        .items
        .iter()
        .find(|item| item.path == cache.to_string_lossy())
        .unwrap();
    assert!(item.exact);
    assert_eq!((item.files, item.bytes), (30_006, 30_009));
    assert!(identity(item, &f.0).is_ok());
    fs::write(cache.join("entry-30004"), b"changed").unwrap();
    assert!(identity(item, &f.0).is_err());
    let scan = collect(&f.0, None).unwrap();
    let result = perform_items(
        &f.0,
        &scan.items,
        &Cleaner::default(),
        || Ok(false),
        &Reporter::channel(None),
    )
    .unwrap();
    assert!(result.completed && !cache.exists());
    assert!(f.0.join(".claude/skills/personal/SKILL.md").exists());
}

#[cfg(unix)]
#[test]
fn unreadable_directory_is_reported_and_never_offered_for_deletion() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { getuid() } == 0 {
        return;
    }
    let f = Fixture::new();
    f.file(".claude/cache/blocked/data", "keep");
    let blocked = f.0.join(".claude/cache/blocked");
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();
    let scan = collect(&f.0, None).unwrap();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!scan
        .items
        .iter()
        .any(|item| item.path == f.0.join(".claude/cache").to_string_lossy()));
    assert!(scan
        .warnings
        .iter()
        .any(|warning| warning.contains("目录无法完整读取") && warning.contains("blocked")));
    assert!(blocked.join("data").exists());
}

#[cfg(windows)]
#[test]
fn windows_redirected_appdata_remains_whitelisted() {
    // ----- 子进程隔离环境变量，避免并行回归改变真实用户目录 -----
    if std::env::var_os("CC_REDIRECTED_APPDATA_FIXTURE").is_none() {
        let home = Fixture::new();
        let outside = Fixture::new();
        outside.file("roaming/Claude/Cookies", "disposable cookie fixture");
        outside.file(
            "roaming/Claude/local_sessions/record.json",
            r#"{"org":"org-fixture-123"}"#,
        );
        outside.file("local/claude-cli-nodejs/cache", "disposable cache fixture");
        outside.file("unrelated/data", "keep");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "cleaner::tests::windows_redirected_appdata_remains_whitelisted",
                "--nocapture",
            ])
            .env("CC_REDIRECTED_APPDATA_FIXTURE", &outside.0)
            .env("USERPROFILE", &home.0)
            .env("HOME", &home.0)
            .env("APPDATA", outside.0.join("roaming"))
            .env("LOCALAPPDATA", outside.0.join("local"))
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(
            fs::read_to_string(outside.0.join("unrelated/data")).unwrap(),
            "keep"
        );
        return;
    }
    let root = home().unwrap();
    let outside = PathBuf::from(std::env::var_os("CC_REDIRECTED_APPDATA_FIXTURE").unwrap());
    let scan = current_scan(&root, None).unwrap();
    let cookie = scan
        .items
        .iter()
        .find(|item| Path::new(&item.path) == outside.join("roaming/Claude/Cookies"))
        .unwrap();
    assert!(identity(cookie, &root).is_ok());
    let mut unrelated = cookie.clone();
    unrelated.path = outside.join("unrelated/data").to_string_lossy().into();
    assert!(identity(&unrelated, &root).is_err());
    let (files, complete) = targets::org_files(&root, "org-fixture-123").unwrap();
    assert!(complete);
    assert_eq!(
        files,
        vec![outside.join("roaming/Claude/local_sessions/record.json")]
    );
    let sources = super::identity::sources(&root, &crate::identities::Policy::default()).unwrap();
    assert!(sources
        .iter()
        .any(|source| source.path == Path::new(&cookie.path)));
    assert!(sources
        .iter()
        .all(|source| super::identity::allowed(&root, source)));
}

#[test]
fn cleaner_lock_splits_quota_readers_and_per_account_browser_opens() {
    use std::sync::{Arc, Barrier};
    use std::time::{Duration, Instant};

    let cleaner = Arc::new(Cleaner::default());

    // 1. Writer enter() blocks both enter_quota() and enter_browser_account(), and leaves cleanly.
    cleaner.enter().unwrap();
    assert!(cleaner.is_busy());
    assert_eq!(cleaner.enter_quota().unwrap_err(), "quotaOnline.busy");
    assert!(cleaner.enter_browser_account("acct_a").is_err());
    cleaner.leave();
    assert!(!cleaner.is_busy());

    // 2. Long-held enter_quota() allows concurrent enter_quota() and multi-account enter_browser_account(),
    //    while blocking exclusive writer enter().
    cleaner.enter_quota().unwrap();
    assert!(cleaner.is_busy());
    cleaner.enter_quota().unwrap();
    assert!(cleaner.enter().is_err());

    let barrier = Arc::new(Barrier::new(2));
    let c1 = cleaner.clone();
    let b1 = barrier.clone();
    let h1 = std::thread::spawn(move || {
        let _g = c1.enter_browser_account("AAAA").unwrap();
        b1.wait();
        std::thread::sleep(Duration::from_millis(60));
    });
    let c2 = cleaner.clone();
    let b2 = barrier.clone();
    let h2 = std::thread::spawn(move || {
        let _g = c2.enter_browser_account("bbbb").unwrap();
        b2.wait();
        std::thread::sleep(Duration::from_millis(60));
    });
    h1.join().unwrap();
    h2.join().unwrap();

    // 3. Same normalized account key ("aaaa" vs "AAAA") serializes cleanly.
    let g_same = cleaner.enter_browser_account("aaaa").unwrap();
    let c3 = cleaner.clone();
    let started = Instant::now();
    let h3 = std::thread::spawn(move || {
        let _g2 = c3.enter_browser_account("AAAA").unwrap();
        started.elapsed()
    });
    std::thread::sleep(Duration::from_millis(80));
    drop(g_same);
    let waited = h3.join().unwrap();
    assert!(waited >= Duration::from_millis(60));

    // Release both quota readers -> enter() succeeds again.
    cleaner.leave();
    assert!(cleaner.is_busy());
    assert!(cleaner.enter().is_err());
    cleaner.leave();
    assert!(!cleaner.is_busy());
    cleaner.enter().unwrap();
    cleaner.leave();
    assert!(!cleaner.is_busy());
}

#[test]
fn sanitize_desktop_residue_handles_multibyte_utf8_account_uuid_without_panicking() {
    let fx = Fixture::new();
    let payload = serde_json::to_string(&serde_json::json!({
        "oauthAccount": {
            "accountUuid": "a中中文cdef-0000-4000-8000-000000000001",
            "organizationUuid": "b汉字组织uuid-0000-4000-8000-000000000002"
        }
    }))
    .unwrap();
    fx.file(".claude.json", &payload);
    let res = crate::cleaner::identity::sanitize_desktop_residue_for_switch(&fx.0);
    assert!(res.is_ok(), "unexpected error on multibyte UTF-8 UUID: {res:?}");
}

#[test]
fn cleaner_raii_guards_release_on_drop_and_panic_without_leaking_locks() {
    use std::sync::Arc;

    let cleaner = Arc::new(Cleaner::default());
    {
        let _w = cleaner.acquire_write().unwrap();
        assert!(cleaner.is_busy());
        assert!(cleaner.acquire_write().is_err());
        assert_eq!(cleaner.acquire_quota().err().as_deref(), Some("quotaOnline.busy"));
    }
    assert!(!cleaner.is_busy(), "CleanerWriteGuard must release WRITER_BIT on drop");

    // Unwinding panic inside write guard must release cleanly (no permanent deadlock).
    let c_panic = cleaner.clone();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _w = c_panic.acquire_write().unwrap();
        panic!("simulated task panic");
    }));
    assert!(res.is_err());
    assert!(!cleaner.is_busy(), "CleanerWriteGuard must release WRITER_BIT on unwind");

    // Multiple quota guards drop independently without underflow or clearing WRITER_BIT.
    let q1 = cleaner.acquire_quota().unwrap();
    let q2 = cleaner.acquire_quota().unwrap();
    assert!(cleaner.acquire_write().is_err());
    drop(q1);
    assert!(cleaner.is_busy());
    assert!(cleaner.acquire_write().is_err());
    drop(q2);
    assert!(!cleaner.is_busy());
    let _w2 = cleaner.acquire_write().unwrap();
}

#[test]
fn maintain_account_caches_prunes_auto_default_notice_and_saved_model_successor_when_active() {
    let fx = Fixture::new();
    let payload = serde_json::json!({
        "userID": "device-user",
        "oauthAccount": {
            "accountUuid": "acct-active",
            "organizationUuid": "org-active"
        },
        "autoDefaultNoticeOnAccount": {
            "acct-active": true,
            "acct-foreign": true
        },
        "savedModelSuccessorShown": true
    });
    fx.file(".claude.json", &payload.to_string());
    crate::cleaner::identity::maintain_account_caches(&fx.0).unwrap();
    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(fx.0.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(
        after["autoDefaultNoticeOnAccount"],
        serde_json::json!({ "acct-active": true })
    );
    assert!(
        after.get("savedModelSuccessorShown").is_none(),
        "non-scoped boolean savedModelSuccessorShown must be pruned on active account"
    );
}
