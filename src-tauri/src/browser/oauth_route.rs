// [INPUT]: Windows external links, exact Claude OAuth+PKCE URL shape (loopback `/callback` or exact official manual-code `https://platform.claude.com/oauth/code/callback`) and proven local CLI identity/profile binding.
// [OUTPUT]: An authorization page in the existing CLI-bound profile (`LaunchPurpose::OAuth` with `enable_quota_bridge: false` and strict zero-extension drift isolation via `forbid_quota_bridge`, ensured non-zero seed, `LaunchRuntimeSnapshot` drift restart & persistence, Kill-Switch launch-route guard, `SingletonLock` safety check, readiness wait, and `notify_browser_activity`) while the selected warming profile/session stays untouched.
// [POS]: Private external-link guard; no general URL IPC, authorization request, credential refresh, URL logging or fallback to warming.
// [PROTOCOL]: Update header on change and check CLAUDE.md.
use super::*;
use crate::identities::{catalog, database::Database};

const FAILED: &str = "浏览器授权分流无法安全完成，请选择目标 CLI 身份及其浏览器后重试。";

pub(super) struct IdentityGuard(tauri::AppHandle);
impl IdentityGuard {
    pub(super) fn acquire(app: &tauri::AppHandle) -> Result<Self, String> {
        app.state::<crate::cleaner::Cleaner>()
            .enter_quota()
            .map_err(|_| FAILED)?;
        Ok(Self(app.clone()))
    }
}
impl Drop for IdentityGuard {
    fn drop(&mut self) {
        self.0.state::<crate::cleaner::Cleaner>().leave();
    }
}

// Deliberately no Debug: OAuth query values must never enter diagnostics.
struct ValidatedClaudeOAuthUrl(String);

fn authorization_endpoint(value: &str) -> bool {
    reqwest::Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && matches!(
                (url.host_str(), url.path()),
                (Some("claude.ai"), "/oauth/authorize")
                    | (Some("claude.com"), "/cai/oauth/authorize")
            )
    })
}
pub(super) fn needs_identity_guard(urls: &[String]) -> bool {
    urls.iter().any(|url| authorization_endpoint(url))
}

/// This is an intentionally narrow policy, not a claim to recognize every CLI
/// OAuth endpoint/version. Console/API OAuth (`platform.claude.com/oauth/authorize`)
/// is deliberately excluded: it authorizes developer Console / API-key billing
/// accounts rather than `claude.ai` / `claude.com` subscription CLI sessions, so
/// routing it through the CLI identity guard could misbind Console credentials
/// into an isolated subscription profile instead of the user's normal browser.
/// Other hosts and ordinary login/payment pages retain their normal behavior. A
/// malformed request at this exact endpoint fails safe.
fn validate_authorization(value: &str) -> Result<ValidatedClaudeOAuthUrl, String> {
    if value.len() > 16 * 1024 || !authorization_endpoint(value) {
        return Err(FAILED.into());
    }
    let url = reqwest::Url::parse(value).map_err(|_| FAILED)?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(FAILED.into());
    }
    let one = |key: &str| -> Result<String, String> {
        let mut pairs = url.query_pairs().filter(|(name, _)| name == key);
        let value = pairs
            .next()
            .map(|(_, value)| value.into_owned())
            .ok_or(FAILED)?;
        if pairs.next().is_some() {
            return Err(FAILED.into());
        }
        Ok(value)
    };
    let unreserved = |value: &str| {
        value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
    };
    let client = one("client_id")?;
    let state = one("state")?;
    let challenge = one("code_challenge")?;
    let raw_redirect = one("redirect_uri")?;
    let redirect = reqwest::Url::parse(&raw_redirect).map_err(|_| FAILED)?;
    let is_loopback_callback = redirect.scheme() == "http"
        && matches!(
            redirect.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]")
        )
        && redirect.port().is_some_and(|port| port != 0)
        && redirect.path() == "/callback";
    let is_official_manual_callback = raw_redirect == "https://platform.claude.com/oauth/code/callback"
        && redirect.scheme() == "https"
        && redirect.host_str() == Some("platform.claude.com")
        && redirect.port().is_none()
        && redirect.path() == "/oauth/code/callback";
    if one("response_type")? != "code"
        || one("code_challenge_method")? != "S256"
        || client.is_empty()
        || client.len() > 128
        || !unreserved(&client)
        || state.len() < 8
        || state.len() > 512
        || !unreserved(&state)
        || challenge.len() != 43
        || !challenge
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        || !(is_loopback_callback || is_official_manual_callback)
        || !redirect.username().is_empty()
        || redirect.password().is_some()
        || redirect.query().is_some()
        || redirect.fragment().is_some()
    {
        return Err(FAILED.into());
    }
    Ok(ValidatedClaudeOAuthUrl(value.to_string()))
}

#[derive(Debug, PartialEq, Eq)]
struct CliProfileTarget {
    identity: String,
    slot: String,
    scope: PathBuf,
    profile: PathBuf,
}
fn should_isolate_authorization(db: &Database) -> Result<bool, String> {
    Ok(db.get("browser.promotion")?.is_none() && db.current_browser_is_warming()?)
}
pub(super) fn should_isolate_for_app(app: &tauri::AppHandle) -> Result<bool, String> {
    let db = workspaces::database(&root(app)?)?;
    should_isolate_authorization(&db)
}
pub(super) fn current_target_slot(app: &tauri::AppHandle) -> Result<String, String> {
    current_target(app).map(|t| t.slot)
}
fn resolve_target(
    root: &Path,
    db: &Database,
    proven_current: Option<&str>,
) -> Result<CliProfileTarget, String> {
    if db.get("recovery")?.is_some() || !should_isolate_authorization(db)? {
        return Err(FAILED.into());
    }
    let id = proven_current
        .filter(|id| crate::identities::valid_id(id))
        .ok_or(FAILED)?;
    if !db
        .records()?
        .iter()
        .any(|record| record.id == id && !record.empty)
    {
        return Err(FAILED.into());
    }
    let slot = db.browser_for(id)?.ok_or(FAILED)?;
    if slot == db.browser_slot()? {
        return Err(FAILED.into());
    }
    let scope = workspaces::slot_path(root, &slot)?;
    let profile = scope.join("profile");
    profile::check_path(root, &profile)?;
    profile::check_path(root, &scope.join("config.json"))?;
    if !profile.is_dir() || !scope.join("config.json").is_file() {
        return Err(FAILED.into());
    }
    Ok(CliProfileTarget {
        identity: id.to_string(),
        slot,
        scope,
        profile,
    })
}
fn current_target(app: &tauri::AppHandle) -> Result<CliProfileTarget, String> {
    let root = root(app)?;
    let db = workspaces::database(&root)?;
    let vault = root.parent().ok_or(FAILED)?.join("identity-vault");
    // The live account HMAC must match a saved identity. db.active by itself is
    // not evidence after an external CLI login; never fall back to that pointer.
    let current = catalog::current_id(&vault, &crate::cleaner::identity::root()?, &db)?;
    resolve_target(&root, &db, current.as_deref())
}

fn launch_authorization_locked(
    app: &tauri::AppHandle,
    url: &ValidatedClaudeOAuthUrl,
) -> Result<(), String> {
    let root_dir = root(app)?;
    let target = current_target(app)?;
    let config = load_config_ensured_seed(&root_dir, &target.scope, Some(&target.slot))?;
    let machine = config::machine()?;
    config.validate(&machine)?;
    let options = config::LaunchOptions::for_purpose(config::LaunchPurpose::OAuth);
    let state = app.state::<Browser>();
    let desired = LaunchRuntimeSnapshot::from_config_with_options(&config, &machine, options);
    let mut running = profile::running(&target.profile)?;
    let prev_snapshot = state.read_launched_config(&target.scope, &target.slot);
    let drifted = running
        && (quota_connection::launch_config_drifted(prev_snapshot.as_ref(), &desired)
            || prev_snapshot.is_none());
    super::kill_switch::ensure_launch_route_healthy_when_triggered(app, Some(&target.slot), &config, &machine)?;
    config::preflight_browser_launch_policy(&config, &machine, !running || drifted)?;
    let engine = prepare_engine(app)?;
    let mut args = config::arguments_with_options(
        &config,
        &machine,
        &target.profile,
        "",
        &version(&engine),
        options,
    );
    args.pop();
    args.push(url.0.clone());
    // Revalidate immediately before spawn; do not write global launch.args
    // or create missing profiles. The active warming session is never replaced.
    if current_target(app)? != target
        || serde_json::to_value(config::load(&target.scope)?).ok()
            != serde_json::to_value(&config).ok()
    {
        return Err(FAILED.into());
    }
    if drifted {
        profile::quit(&target.profile)?;
        state.clear_launched_config(&target.scope, &target.slot);
        running = false;
    }
    if !running {
        super::launch::prepare_slot_singleton_for_launch(&root_dir, &target.profile)?;
        profile::preferences(&target.profile, &config, &machine)?;
    }
    profile::invalidate_running_memo(&target.profile);
    let mut child = Command::new(binary(&engine))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| FAILED)?;
    if !running {
        if let Err(err) = super::launch::wait_scope_launch_ready(&target.profile, &mut child) {
            super::launch::cleanup_unverified_pending(
                &state,
                &target.scope,
                &target.slot,
                child,
                true,
            );
            return Err(err);
        }
        state.record_launched_config(&target.scope, &target.slot, &desired);
    }
    super::kill_switch::on_managed_browser_spawned(app, &target.slot, true);
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Caller owns Cleaner -> Browser for protected endpoints. No arbitrary URL can
/// reach the isolated launcher; its argument type is privately validated above.
pub(super) fn route_external_urls_locked(
    app: &tauri::AppHandle,
    urls: &[String],
) -> Result<Vec<String>, String> {
    if !needs_identity_guard(urls) {
        return Ok(urls.to_vec());
    }
    let db = workspaces::database(&root(app)?)?;
    if !should_isolate_authorization(&db)? {
        return Ok(urls.to_vec());
    }
    let mut ordinary = Vec::new();
    for value in urls {
        if authorization_endpoint(value) {
            let url = validate_authorization(value)?;
            launch_authorization_locked(app, &url).map_err(|_| FAILED)?;
        } else {
            ordinary.push(value.clone());
        }
    }
    Ok(ordinary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identities::{database::Record, private, Policy};

    fn authorization() -> String {
        let mut url = reqwest::Url::parse("https://claude.ai/oauth/authorize").unwrap();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", "synthetic-client")
            .append_pair("state", "synthetic-state")
            .append_pair("code_challenge", &"a".repeat(43))
            .append_pair("code_challenge_method", "S256")
            .append_pair("redirect_uri", "http://localhost:58123/callback");
        url.to_string()
    }
    #[test]
    fn strict_claude_oauth_shape_rejects_malformed_query_and_preserves_ordinary_urls() {
        let valid = authorization();
        assert!(validate_authorization(&valid).is_ok());
        assert!(needs_identity_guard(&[valid.clone()]));
        let valid_v2_cai = valid.replace(
            "https://claude.ai/oauth/authorize",
            "https://claude.com/cai/oauth/authorize",
        );
        assert!(validate_authorization(&valid_v2_cai).is_ok());
        assert!(needs_identity_guard(&[valid_v2_cai]));
        for value in [
            "https://claude.ai/login",
            "https://claude.ai/settings/billing",
            "https://claude.ai/new",
            "https://claude.com/oauth/authorize",
            "https://payments.example.invalid/oauth/authorize",
            "https://claude.ai.example.invalid/oauth/authorize",
            "https://platform.claude.com/oauth/authorize",
        ] {
            assert!(!needs_identity_guard(&[value.to_string()]));
        }
        let mut duplicate = reqwest::Url::parse(&valid).unwrap();
        duplicate
            .query_pairs_mut()
            .append_pair("state", "another-synthetic-state");
        assert!(validate_authorization(duplicate.as_str()).is_err());
        assert!(
            validate_authorization("https://claude.ai/oauth/authorize?response_type=code").is_err()
        );
        assert!(validate_authorization(&valid.replace("S256", "plain")).is_err());
        assert!(
            validate_authorization(&valid.replace("localhost", "localhost.example.invalid"))
                .is_err()
        );
        assert!(
            validate_authorization(&valid.replace("claude.ai/", "claude.ai.example.invalid/"))
                .is_err()
        );
    }

    #[test]
    fn official_manual_code_callback_is_strictly_allowlisted() {
        let build = |endpoint: &str, redirect_uri: &str| {
            let mut url = reqwest::Url::parse(endpoint).unwrap();
            url.query_pairs_mut()
                .append_pair("response_type", "code")
                .append_pair("client_id", "synthetic-client")
                .append_pair("state", "synthetic-state")
                .append_pair("code_challenge", &"a".repeat(43))
                .append_pair("code_challenge_method", "S256")
                .append_pair("redirect_uri", redirect_uri);
            url.to_string()
        };
        let exact = "https://platform.claude.com/oauth/code/callback";
        assert!(validate_authorization(&build("https://claude.ai/oauth/authorize", exact)).is_ok());
        assert!(
            validate_authorization(&build("https://claude.com/cai/oauth/authorize", exact)).is_ok()
        );
        // Reject port overrides (including explicit :443), non-HTTPS, credentials, query, fragment, trailing path, and lookalikes.
        for bad_redirect in [
            "https://platform.claude.com:443/oauth/code/callback",
            "https://platform.claude.com:8443/oauth/code/callback",
            "http://platform.claude.com/oauth/code/callback",
            "https://user@platform.claude.com/oauth/code/callback",
            "https://user:pass@platform.claude.com/oauth/code/callback",
            "https://platform.claude.com/oauth/code/callback?next=evil",
            "https://platform.claude.com/oauth/code/callback#frag",
            "https://platform.claude.com/oauth/code/callback/",
            "https://platform.claude.com/oauth/code/callback/extra",
            "https://platform.claude.com/oauth/callback",
            "https://platform.claude.com.evil.invalid/oauth/code/callback",
            "https://evil-platform.claude.com/oauth/code/callback",
            "https://PLATFORM.CLAUDE.COM/oauth/code/callback",
        ] {
            assert!(
                validate_authorization(&build("https://claude.ai/oauth/authorize", bad_redirect))
                    .is_err(),
                "must reject malformed/spoofed redirect_uri: {bad_redirect}"
            );
        }
        // Console/API OAuth authorization endpoint itself remains excluded.
        assert!(!needs_identity_guard(&[build(
            "https://platform.claude.com/oauth/authorize",
            exact
        )]));
    }
    #[test]
    fn oauth_target_requires_proven_current_cli_binding_and_preserves_warming_or_promotion() {
        let fixture = super::super::tests::sample();
        let root = fixture.join("browser");
        let vault = fixture.join("identity-vault");
        let mut db = workspaces::database(&root).unwrap();
        let record = |name: &str| Record {
            id: crate::identities::new_id().unwrap(),
            name: name.into(),
            archive: "synthetic.baga".into(),
            saved_at: 1,
            bytes: 1,
            policy: Policy::default(),
            empty: false,
            account_key: Some(name.into()),
        };
        let a = record("CLI A");
        let b = record("Stale CLI pointer");
        db.remember(&a).unwrap();
        db.remember(&b).unwrap();
        db.configure_browser(true, false, Some(&a.id)).unwrap();
        db.complete(&b.id).unwrap();
        let cli_pointer = db.get("active").unwrap();
        let w = crate::identities::new_id().unwrap();
        private::write(&vault.join("warming_cards.json"), &serde_json::to_vec(&serde_json::json!({
            "version": 1, "cards": [{ "id": w, "name": "Synthetic warming", "email": null, "note": null,
            "stage": "pro_ready", "created_ymd": "2026-10-01", "last_warmed_ymd": null, "created_at": 1, "updated_at": 1 }]
        })).unwrap()).unwrap();
        let (warming_slot, seed) = db.bind_warming(&w).unwrap();
        db.switch_browser_slot_only(&warming_slot).unwrap();
        let warming_scope = workspaces::ensure(&root).unwrap();
        private::write(
            &warming_scope.join("profile/Cookies"),
            b"synthetic warming login",
        )
        .unwrap();
        assert!(should_isolate_authorization(&db).unwrap());
        assert!(
            resolve_target(&root, &db, None).is_err(),
            "db.active alone never proves a CLI identity"
        );
        assert!(
            resolve_target(&root, &db, Some(&a.id)).is_err(),
            "a missing profile is never created"
        );
        let cli_slot = db.browser_for(&a.id).unwrap().unwrap();
        let cli_scope = workspaces::slot_path(&root, &cli_slot).unwrap();
        private::directory(&cli_scope.join("profile")).unwrap();
        config::save(&cli_scope, &Config::default()).unwrap();
        let target = resolve_target(&root, &db, Some(&a.id)).unwrap();
        assert_eq!(target.identity, a.id);
        assert_eq!(target.slot, cli_slot);
        assert_ne!(target.slot, warming_slot);
        assert_eq!(db.get("active").unwrap(), cli_pointer);
        assert_eq!(db.browser_slot().unwrap(), warming_slot);
        assert_eq!(db.browser_seed(&warming_slot).unwrap(), Some(seed));
        assert_eq!(
            fs::read(warming_scope.join("profile/Cookies")).unwrap(),
            b"synthetic warming login"
        );
        db.prepare_warming_promotion(&w, &warming_slot).unwrap();
        assert!(
            !should_isolate_authorization(&db).unwrap(),
            "explicit promotion keeps its intentional login workflow"
        );
        assert!(resolve_target(&root, &db, Some(&a.id)).is_err());
        db.rollback_warming_promotion(&w).unwrap();
        db.pending(&a, &b.id).unwrap();
        assert!(
            resolve_target(&root, &db, Some(&a.id)).is_err(),
            "recovery refuses auth routing"
        );
        db.complete(&a.id).unwrap();
        assert_eq!(db.browser_slot().unwrap(), warming_slot);
        drop(db);
        fs::remove_dir_all(fixture).unwrap();
    }
}
