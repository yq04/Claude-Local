// [INPUT]: An explicit batch query or subscription sync, frozen account fingerprint, unified `loopback_http` protocol helpers, and an isolated managed browser profile.
// [OUTPUT]: One bounded, extension-origin, account-bound live usage/subscription snapshot or specific bridge failure on an independent ephemeral loopback listener (reusing `loopback_http` strict RFC 9112 parsing & security-header responses, 250ms first-byte timeout & invalid/concurrent budget isolation against local 32-request DoS; narrow zero-write `POST /{token}/bridge-diagnostic` fast-fail for stale extension protocol mismatch; immediate `quotaOnline.invalidResponse` convergence on valid-ORIGIN `/quota-sync` JSON deserialization errors); acquires per-slot `SlotGate` with binding revalidation, preserves active non-bridge user browsing/OAuth windows (`BrowseClaudeAi`/`Verification`/`OAuth`/untracked) non-destructively instead of force-closing them during batch fallback, and performs controlled reopen only for stale/drifted existing `QuotaSync` windows; `cfg(test)` exposes the receiver for synthetic native-chain tests; no cookies or browser data are read.
// [POS]: Independent per-request loopback bridge for unified quota reads and web subscription sync; never changes selected identity, global Browser.session, seed, profile or credentials.
// [PROTOCOL]: Only manual batches may use this bridge; update browser/CLAUDE.md with changes.
use super::loopback_http::{
    self, is_json_content_type, HttpRequest as Request, ReadRequestOptions, Response,
    MAX_BODY_BYTES as MAX_BODY,
};
use serde_json::Value;
use std::{
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::Manager;

const ORIGIN: &str = crate::generated_specs::MV3_EXTENSION_ORIGIN;
const WAIT: Duration = Duration::from_secs(crate::generated_specs::MV3_EXISTING_WAIT_SEC);
const FIRST_BYTE_TIMEOUT: Duration =
    Duration::from_millis(crate::generated_specs::MV3_FIRST_BYTE_TIMEOUT_MS);
const HEADER_BODY_TIMEOUT: Duration =
    Duration::from_millis(crate::generated_specs::MV3_HEADER_BODY_TIMEOUT_MS);
const MAX_ACTIVE_CONNS: usize = 8;
const MAX_VALID_REQUESTS: usize = 32;
const MAX_INVALID_CONNS: usize = 256;

struct ActiveConnGuard(Arc<AtomicUsize>);
impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn read_request(
    stream: &mut TcpStream,
    port: u16,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Option<Request> {
    loopback_http::read_request(
        stream,
        &ReadRequestOptions {
            port,
            deadline,
            first_byte_timeout: Some(FIRST_BYTE_TIMEOUT),
            header_body_timeout: Some(HEADER_BODY_TIMEOUT),
            max_body: MAX_BODY,
            require_post_body: true,
            cancelled,
        },
    )
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BridgeDiagnostic {
    nonce: String,
    reason: String,
}

fn reply(stream: &mut TcpStream, code: &str, body: &[u8], html: bool, cors: bool) {
    let cors_headers = format!(
        "Access-Control-Allow-Origin: {ORIGIN}\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type\r\nVary: Origin\r\n"
    );
    loopback_http::write_response(
        stream,
        &Response {
            status: code,
            content_type: if html {
                "text/html; charset=utf-8"
            } else {
                "application/json"
            },
            csp: if html {
                "default-src 'none'; connect-src 'self'; frame-ancestors 'none'"
            } else {
                "default-src 'none'; frame-ancestors 'none'"
            },
            extra_headers: if cors { &cors_headers } else { "" },
            body,
            write_timeout: Duration::from_secs(1),
        },
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExistingWindowAction {
    HotForward,
    ControlledReopen,
    PreserveActiveNonBridgeWindow,
}

/// Non-destructive policy for batch fallback against an already-running browser profile:
/// - Active non-bridge user windows (`BrowseClaudeAi`, `Verification`, `OAuth`, or untracked
///   shortcut launches with no snapshot) MUST NOT be force-closed during a batch quota check.
/// - Matching `QuotaSync` windows reuse the live window via hot tab forwarding.
/// - Drifted `QuotaSync` windows (stale MV3 extension revision or config change) undergo
///   controlled reopen.
fn decide_existing_window_action(
    prev: Option<&super::LaunchRuntimeSnapshot>,
    desired: &super::LaunchRuntimeSnapshot,
) -> ExistingWindowAction {
    match prev {
        Some(p) if !p.enable_quota_bridge => ExistingWindowAction::PreserveActiveNonBridgeWindow,
        None => ExistingWindowAction::PreserveActiveNonBridgeWindow,
        Some(p) if !desired.drifted_from(p) => ExistingWindowAction::HotForward,
        Some(_) => ExistingWindowAction::ControlledReopen,
    }
}

fn receive_with<T>(
    listener: TcpListener,
    token: &str,
    nonce: &str,
    deadline: Instant,
    max_wait: Duration,
    cancelled: &dyn Fn() -> bool,
    commit: impl FnOnce(super::quota_bridge::Snapshot) -> Result<T, String>,
) -> Result<T, String> {
    let _ = listener.set_nonblocking(true);
    let port = listener
        .local_addr()
        .map_err(|_| "quotaOnline.unavailable")?
        .port();
    let page = format!("/{token}/browser.html");
    let callback = format!("/{token}/quota-sync");
    let diagnostic = format!("/{token}/bridge-diagnostic");
    let loopback_origin = format!("http://127.0.0.1:{port}");
    let deadline = deadline.min(Instant::now() + max_wait);
    let active_conns = Arc::new(AtomicUsize::new(0));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let (tx, rx) =
        std::sync::mpsc::sync_channel::<Option<(Request, TcpStream)>>(MAX_ACTIVE_CONNS);
    let mut valid_requests = 0usize;
    let mut invalid_conns = 0usize;
    let mut commit_opt = Some(commit);

    macro_rules! handle_ready_request {
        ($item:expr) => {
            match $item {
                None => {
                    invalid_conns += 1;
                }
                Some((request, mut stream)) => {
                    valid_requests += 1;
                    if request.method == "GET" && request.path == page && request.origin.is_none() {
                        reply(
                            &mut stream,
                            "200 OK",
                            b"<!doctype html><title>Claude-Local quota sync</title>",
                            true,
                            false,
                        );
                    } else if request.path == diagnostic {
                        // Narrow zero-write diagnostic channel: strictly exact loopback Origin +
                        // ephemeral token + matching nonce + fixed reason. Never invokes commit_opt
                        // and never relaxes /quota-sync's chrome-extension:// Origin guard.
                        if request.origin.as_deref() != Some(loopback_origin.as_str()) {
                            reply(&mut stream, "403 Forbidden", b"{}", false, false);
                        } else if request.method != "POST"
                            || !is_json_content_type(request.content_type.as_deref())
                        {
                            reply(&mut stream, "400 Bad Request", b"{}", false, false);
                        } else {
                            match serde_json::from_slice::<BridgeDiagnostic>(&request.body) {
                                Ok(diag) if diag.nonce != nonce => {
                                    reply(&mut stream, "403 Forbidden", b"{}", false, false);
                                }
                                Ok(diag) if diag.reason == "bridge_version_mismatch" => {
                                    eprintln!("[claude-local][quota-bridge] diagnostic fast-fail: bridge_version_mismatch");
                                    stop_flag.store(true, Ordering::Release);
                                    reply(&mut stream, "200 OK", b"{\"ok\":true}", false, false);
                                    return Err("quotaOnline.bridgeVersionMismatch".into());
                                }
                                Ok(_) | Err(_) => {
                                    reply(&mut stream, "400 Bad Request", b"{}", false, false);
                                }
                            }
                        }
                    } else if request.path != callback || request.origin.as_deref() != Some(ORIGIN)
                    {
                        reply(&mut stream, "403 Forbidden", b"{}", false, false);
                    } else if request.method == "OPTIONS"
                        && request.requested_method.as_deref() == Some("POST")
                        && request.requested_headers.as_deref() == Some("content-type")
                    {
                        reply(&mut stream, "204 No Content", b"", false, true);
                    } else if request.method != "POST"
                        || !is_json_content_type(request.content_type.as_deref())
                    {
                        reply(&mut stream, "400 Bad Request", b"{}", false, true);
                    } else {
                        match serde_json::from_slice::<super::quota_bridge::Incoming>(&request.body)
                        {
                            Err(err) => {
                                eprintln!(
                                    "[claude-local][quota-bridge] invalid /quota-sync JSON payload (bytes={}, kind={:?})",
                                    request.body.len(),
                                    err.classify()
                                );
                                stop_flag.store(true, Ordering::Release);
                                reply(&mut stream, "400 Bad Request", b"{}", false, true);
                                return Err("quotaOnline.invalidResponse".into());
                            }
                            Ok(incoming) if incoming.nonce != nonce => {
                                reply(&mut stream, "403 Forbidden", b"{}", false, true);
                            }
                            Ok(incoming) => {
                                let observed = match std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                {
                                    Ok(d) => d.as_millis() as u64,
                                    Err(_) => {
                                        stop_flag.store(true, Ordering::Release);
                                        return Err("quotaOnline.unavailable".into());
                                    }
                                };
                                let snapshot = super::quota_bridge::snapshot(incoming, observed);
                                let Some(commit_fn) = commit_opt.take() else {
                                    stop_flag.store(true, Ordering::Release);
                                    return Err("quotaOnline.unavailable".into());
                                };
                                stop_flag.store(true, Ordering::Release);
                                match snapshot.and_then(commit_fn) {
                                    Ok(value) => {
                                        reply(&mut stream, "200 OK", b"{\"ok\":true}", false, true);
                                        return Ok(value);
                                    }
                                    Err(error) => {
                                        reply(
                                            &mut stream,
                                            "409 Conflict",
                                            b"{\"ok\":false}",
                                            false,
                                            true,
                                        );
                                        return Err(error);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };
    }

    while Instant::now() < deadline
        && valid_requests < MAX_VALID_REQUESTS
        && invalid_conns < MAX_INVALID_CONNS
    {
        if cancelled() {
            stop_flag.store(true, Ordering::Release);
            return Err("quotaOnline.cancelled".into());
        }
        while let Ok(item) = rx.try_recv() {
            handle_ready_request!(item);
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                if active_conns
                    .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                        (n < MAX_ACTIVE_CONNS).then_some(n + 1)
                    })
                    .is_err()
                {
                    drop(stream);
                    invalid_conns += 1;
                    continue;
                }
                let active_clone = Arc::clone(&active_conns);
                let stop_clone = Arc::clone(&stop_flag);
                let tx_clone = tx.clone();
                if std::thread::Builder::new()
                    .spawn(move || {
                        let _guard = ActiveConnGuard(active_clone);
                        let _ = stream.set_nonblocking(false);
                        let parsed = read_request(
                            &mut stream,
                            port,
                            deadline,
                            &|| stop_clone.load(Ordering::Acquire),
                        );
                        let _ = tx_clone.send(parsed.map(|req| (req, stream)));
                    })
                    .is_err()
                {
                    active_conns.fetch_sub(1, Ordering::AcqRel);
                    invalid_conns += 1;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(item) => {
                        handle_ready_request!(item);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            Err(_) => break,
        }
    }
    stop_flag.store(true, Ordering::Release);
    if cancelled() {
        Err("quotaOnline.cancelled".into())
    } else if Instant::now() >= deadline {
        Err("quotaOnline.deadlineExceeded".into())
    } else {
        Err("quotaOnline.unavailable".into())
    }
}

fn receive(
    listener: TcpListener,
    token: &str,
    nonce: &str,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<Value, String> {
    receive_with(listener, token, nonce, deadline, WAIT, cancelled, |snapshot| {
        if snapshot.usage.is_some() {
            serde_json::to_value(snapshot).map_err(|_| "quotaOnline.unavailable".to_string())
        } else {
            Err("quotaOnline.browserNoQuotaUpdate".into())
        }
    })
}

pub(super) fn receive_subscription_sync(
    listener: TcpListener,
    token: &str,
    nonce: &str,
    max_wait: Duration,
    commit: impl FnOnce(super::quota_bridge::Snapshot) -> Result<(), String>,
) -> Result<(), String> {
    receive_with(
        listener,
        token,
        nonce,
        Instant::now() + max_wait,
        max_wait,
        &|| false,
        commit,
    )
}

#[cfg(test)]
pub(crate) fn receive_for_test(
    listener: TcpListener,
    token: &str,
    nonce: &str,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<Value, String> {
    receive(listener, token, nonce, deadline, cancelled)
}

/// The caller holds the identity transaction lock for the whole batch. Each
/// query gets an independent loopback endpoint rather than changing Browser's
/// global session or the selected profile. Python revalidates account and org.
pub(crate) fn query_existing_profile(
    app: &tauri::AppHandle,
    account_id: &str,
    expected_identity: &str,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<Value, String> {
    if expected_identity.len() != 64 || !expected_identity.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("quotaOnline.accountMismatch".into());
    }
    let root = super::root(app)?;
    super::workspaces::ready(&root)?;
    let db = super::workspaces::database(&root)?;
    if !db.browser_link()?.enabled {
        return Err("quotaOnline.unavailable".into());
    }
    let id = if account_id == "current" {
        let (id, fingerprint) = crate::identities::online::current_browser_binding(app)?;
        if fingerprint != expected_identity {
            return Err("quotaOnline.accountMismatch".into());
        }
        id
    } else {
        account_id.to_owned()
    };
    let slot = db.browser_for(&id)?.ok_or("quotaOnline.unavailable")?;
    let listener = super::server::bind()?;
    let port = listener
        .local_addr()
        .map_err(|_| "quotaOnline.unavailable")?
        .port();
    let token = super::server::nonce()?;
    let nonce = super::server::nonce()?;
    let url = format!(
        "http://127.0.0.1:{port}/{token}/browser.html#quota-sync={nonce}&quota_identity={expected_identity}"
    );
    {
        let browser = app.state::<super::Browser>();
        let slot_gate = browser.slot_gate(&slot);
        let _slot_guard = slot_gate.lock();

        // Re-verify account -> slot binding after acquiring SlotGate to close TOCTOU window.
        let current_slot = super::workspaces::database(&root)?
            .browser_for(&id)?
            .ok_or("quotaOnline.unavailable")?;
        if current_slot != slot {
            return Err("quotaOnline.unavailable".into());
        }

        let scope = super::workspaces::slot_path(&root, &slot)?;
        let profile = scope.join("profile");
        super::profile::check_path(&root, &profile)?;
        if !super::profile::running_uncached(&profile)? {
            return Err("quotaOnline.browserProfileNotRunning".into());
        }
        let config =
            super::load_config_ensured_seed(&root, &scope, Some(&slot)).map_err(|_| "quotaOnline.unavailable")?;
        let machine = super::config::machine().map_err(|_| "quotaOnline.unavailable")?;
        config
            .validate(&machine)
            .map_err(|_| "quotaOnline.unavailable")?;

        let options =
            super::config::LaunchOptions::for_purpose(super::config::LaunchPurpose::QuotaSync);
        let desired =
            super::LaunchRuntimeSnapshot::from_config_with_options(&config, &machine, options);
        let prev = browser.read_launched_config(&scope, &slot);
        let needs_reopen = match decide_existing_window_action(prev.as_ref(), &desired) {
            ExistingWindowAction::PreserveActiveNonBridgeWindow => {
                eprintln!(
                    "[claude-local][quota-existing] preserving active non-bridge window on slot={slot}; skipping destructive batch reopen"
                );
                return Err("quotaOnline.unavailable".into());
            }
            ExistingWindowAction::HotForward => false,
            ExistingWindowAction::ControlledReopen => true,
        };
        super::launcher::BrowserLauncher::preflight(
            app,
            Some(&slot),
            &config,
            &machine,
            needs_reopen,
            options,
        )?;

        let engine = super::engine(app)?;
        let binary = super::binary(&engine);
        if !binary.is_file() {
            return Err("quotaOnline.unavailable".into());
        }

        let launch_args = if needs_reopen {
            super::profile::quit(&profile)?;
            browser.clear_launched_config(&scope, &slot);
            super::launch::prepare_slot_singleton_for_launch(&root, &profile)?;
            super::profile::preferences(&profile, &config, &machine)?;
            super::config::arguments_with_options(
                &config,
                &machine,
                &profile,
                &url,
                &super::version(&engine),
                options,
            )
        } else {
            super::quota_connection::build_hot_forward_args(&profile, &url)
        };

        super::profile::invalidate_running_memo(&profile);
        let mut command = Command::new(binary);
        command
            .args(&launch_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|_| "quotaOnline.unavailable")?;
        if needs_reopen {
            let guard = super::launcher::PendingLaunchGuard::new(&browser, &scope, &slot, child);
            child = guard.wait_ready_and_commit(&profile, &desired, true)?;
        }
        super::kill_switch::on_managed_browser_spawned(app, &slot, true);
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    receive(listener, &token, &nonce, deadline, cancelled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn bounded_loopback_parser_rejects_wrong_host_origin_duplicates_and_transfer_encoding() {
        fn parse(raw: &str) -> Option<Request> {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let bytes = raw.replace("{port}", &port.to_string()).into_bytes();
            let writer = std::thread::spawn(move || {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                stream.write_all(&bytes).unwrap();
            });
            let (mut stream, _) = listener.accept().unwrap();
            let result = read_request(
                &mut stream,
                port,
                Instant::now() + Duration::from_secs(2),
                &|| false,
            );
            writer.join().unwrap();
            result
        }
        assert!(parse("GET /a/browser.html HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").is_some());
        assert!(parse(
            "POST /a/quota-sync HTTP/1.1\r\nHost: attacker.invalid\r\nContent-Length: 2\r\n\r\n{}"
        )
        .is_none());
        assert!(parse("POST /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\n{}").is_none());
        assert!(parse(&format!(
            "POST /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{{port}}\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY + 1
        ))
        .is_none());
        assert!(parse("POST /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding: chunked\r\n\r\n").is_none());
        assert!(parse("POST /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: a\r\nOrigin: b\r\nContent-Length: 2\r\n\r\n{}").is_none());
    }

    #[test]
    fn receiver_observes_cooperative_cancellation_and_deadline() {
        let listener = super::super::server::bind().unwrap();
        let cancelled_at = Instant::now() + Duration::from_millis(40);
        let result = receive(
            listener,
            &"a".repeat(48),
            &"b".repeat(48),
            Instant::now() + Duration::from_secs(1),
            &|| Instant::now() >= cancelled_at,
        );
        assert_eq!(result.unwrap_err(), "quotaOnline.cancelled");

        let listener = super::super::server::bind().unwrap();
        let result = receive(
            listener,
            &"a".repeat(48),
            &"b".repeat(48),
            Instant::now() + Duration::from_millis(20),
            &|| false,
        );
        assert_eq!(result.unwrap_err(), "quotaOnline.deadlineExceeded");
    }

    #[test]
    fn receiver_preserves_allowlisted_extension_failure_for_the_retry_queue() {
        let listener = super::super::server::bind().unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "a".repeat(48);
        let nonce = "b".repeat(48);
        let body = serde_json::json!({"nonce":nonce,"failure":"request_timeout"}).to_string();
        let sender = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(stream, "POST /{token}/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {ORIGIN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 409 Conflict"));
        });
        let result = receive(listener, &"a".repeat(48), &"b".repeat(48), Instant::now() + Duration::from_secs(2), &|| false);
        sender.join().unwrap();
        assert_eq!(result.unwrap_err(), "quotaOnline.browserRequestTimeout");
    }

    #[test]
    fn loopback_receiver_survives_40_slow_or_empty_connections_without_32_request_dos() {
        let listener = super::super::server::bind().unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "a".repeat(48);
        let nonce = "b".repeat(48);

        let token_c = token.clone();
        let nonce_c = nonce.clone();
        let attacker_and_ext = std::thread::spawn(move || {
            // 1. Flood 40 empty/slow TCP connections (more than old 32-request limit) without sending HTTP data.
            let mut held_sockets = Vec::new();
            for i in 0..40 {
                if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
                    if i % 2 == 0 {
                        // Immediate close
                        drop(stream);
                    } else {
                        // Slowloris: hold silent connection open
                        held_sockets.push(stream);
                    }
                }
            }
            // Wait slightly past 250ms first-byte timeout so silent sockets drain cleanly.
            std::thread::sleep(Duration::from_millis(320));
            drop(held_sockets);

            // 2. Now send legitimate extension POST /{token}/quota-sync; it MUST succeed!
            let body = serde_json::json!({"nonce": nonce_c, "failure": "usage_unavailable"}).to_string();
            let mut valid = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                valid,
                "POST /{token_c}/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {ORIGIN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            let mut resp = String::new();
            let _ = valid.read_to_string(&mut resp);
            assert!(resp.starts_with("HTTP/1.1 409 Conflict"));
        });

        let started = Instant::now();
        let result = receive(
            listener,
            &token,
            &nonce,
            Instant::now() + Duration::from_secs(3),
            &|| false,
        );
        attacker_and_ext.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(result.unwrap_err(), "quotaOnline.browserUsageUnavailable");
    }

    #[test]
    fn bridge_diagnostic_fast_fails_only_on_exact_loopback_origin_nonce_and_reason() {
        let listener = super::super::server::bind().unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "a".repeat(48);
        let nonce = "b".repeat(48);
        let token_c = token.clone();
        let nonce_c = nonce.clone();

        let sender = std::thread::spawn(move || {
            let send = |raw: String| -> String {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                stream.write_all(raw.as_bytes()).unwrap();
                let mut resp = String::new();
                let _ = stream.read_to_string(&mut resp);
                resp
            };
            let ok_body = serde_json::json!({"nonce": nonce_c, "reason": "bridge_version_mismatch"}).to_string();

            // 1. Extension origin must be rejected on /bridge-diagnostic (403)
            let r1 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {ORIGIN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ok_body}",
                ok_body.len()
            ));
            assert!(r1.starts_with("HTTP/1.1 403 Forbidden"), "got {r1}");

            // 2. Wrong port origin must be rejected (403)
            let r2 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ok_body}",
                ok_body.len()
            ));
            assert!(r2.starts_with("HTTP/1.1 403 Forbidden"), "got {r2}");

            // 3. Loopback origin must STILL be rejected on /quota-sync (never relaxes /quota-sync)
            let r3 = send(format!(
                "POST /{token_c}/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ok_body}",
                ok_body.len()
            ));
            assert!(r3.starts_with("HTTP/1.1 403 Forbidden"), "got {r3}");

            // 4. Wrong nonce must be rejected (403) and keep listening
            let bad_nonce = serde_json::json!({"nonce": "c".repeat(48), "reason": "bridge_version_mismatch"}).to_string();
            let r4 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{bad_nonce}",
                bad_nonce.len()
            ));
            assert!(r4.starts_with("HTTP/1.1 403 Forbidden"), "got {r4}");

            // 5. Unknown reason or extra field must be rejected (400) and keep listening
            let bad_reason = serde_json::json!({"nonce": nonce_c, "reason": "other"}).to_string();
            let r5 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{bad_reason}",
                bad_reason.len()
            ));
            assert!(r5.starts_with("HTTP/1.1 400 Bad Request"), "got {r5}");

            let extra_field = serde_json::json!({"nonce": nonce_c, "reason": "bridge_version_mismatch", "usage": {}}).to_string();
            let r6 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{extra_field}",
                extra_field.len()
            ));
            assert!(r6.starts_with("HTTP/1.1 400 Bad Request"), "got {r6}");

            // 6. Exact loopback origin + token + nonce + reason fast-fails cleanly
            let r7 = send(format!(
                "POST /{token_c}/bridge-diagnostic HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ok_body}",
                ok_body.len()
            ));
            assert!(r7.starts_with("HTTP/1.1 200 OK"), "got {r7}");
        });

        let started = Instant::now();
        let committed = Arc::new(AtomicBool::new(false));
        let committed_c = Arc::clone(&committed);
        let result = receive_with(
            listener,
            &token,
            &nonce,
            Instant::now() + Duration::from_secs(5),
            Duration::from_secs(5),
            &|| false,
            move |_| {
                committed_c.store(true, Ordering::Release);
                Ok(())
            },
        );
        sender.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(!committed.load(Ordering::Acquire), "diagnostic channel must never commit");
        assert_eq!(result.unwrap_err(), "quotaOnline.bridgeVersionMismatch");
    }

    #[test]
    fn quota_sync_invalid_json_from_valid_origin_fast_fails_instead_of_waiting_until_deadline() {
        let listener = super::super::server::bind().unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "a".repeat(48);
        let nonce = "b".repeat(48);
        let token_c = token.clone();
        let body = serde_json::json!({"nonce": nonce, "unexpected_future_field": true}).to_string();

        let sender = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                stream,
                "POST /{token_c}/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {ORIGIN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            assert!(resp.starts_with("HTTP/1.1 400 Bad Request"), "got {resp}");
        });

        let started = Instant::now();
        let result = receive(
            listener,
            &token,
            &nonce,
            Instant::now() + Duration::from_secs(10),
            &|| false,
        );
        sender.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(2), "must fast-fail without waiting for deadline");
        assert_eq!(result.unwrap_err(), "quotaOnline.invalidResponse");
    }

    #[test]
    fn phase0_http_parser_rejects_whitespace_header_names_and_accepts_json_charset() {
        fn parse(raw: &str) -> Option<Request> {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let bytes = raw.replace("{port}", &port.to_string()).into_bytes();
            let writer = std::thread::spawn(move || {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                stream.write_all(&bytes).unwrap();
            });
            let (mut stream, _) = listener.accept().unwrap();
            let result = read_request(
                &mut stream,
                port,
                Instant::now() + Duration::from_secs(2),
                &|| false,
            );
            writer.join().unwrap();
            result
        }
        assert!(parse("POST /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length : 2\r\n\r\n{}").is_none());
        assert!(parse("OPTIONS /a/quota-sync HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Method: GET\r\n\r\n").is_none());
        assert!(is_json_content_type(Some("application/json")));
        assert!(is_json_content_type(Some("application/json; charset=utf-8")));
        assert!(!is_json_content_type(Some("application/jsonx")));
        assert!(!is_json_content_type(Some("text/plain")));
    }

    #[test]
    fn batch_query_preserves_active_non_bridge_windows_and_only_reopens_drifted_quota_sync() {
        let cfg = super::super::config::Config {
            proxy: "socks5h://127.0.0.1:7899".into(),
            seed: 24681357,
            ..Default::default()
        };
        let m = super::super::config::Machine {
            platform: "Win32".into(),
            version: "10.0.22631".into(),
            cores: 8,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en_US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into()],
            system_proxy: String::new(),
        };
        let desired = super::super::LaunchRuntimeSnapshot::from_config_with_options(
            &cfg,
            &m,
            super::super::config::LaunchOptions::for_purpose(
                super::super::config::LaunchPurpose::QuotaSync,
            ),
        );
        let browse = super::super::LaunchRuntimeSnapshot::from_config_with_options(
            &cfg,
            &m,
            super::super::config::LaunchOptions::for_purpose(
                super::super::config::LaunchPurpose::BrowseClaudeAi,
            ),
        );
        let oauth = super::super::LaunchRuntimeSnapshot::from_config_with_options(
            &cfg,
            &m,
            super::super::config::LaunchOptions::for_purpose(
                super::super::config::LaunchPurpose::OAuth,
            ),
        );
        let mut stale_qsync = desired.clone();
        stale_qsync.quota_bridge_revision = "0000000000000000".into();

        assert_eq!(
            decide_existing_window_action(Some(&browse), &desired),
            ExistingWindowAction::PreserveActiveNonBridgeWindow,
            "active BrowseClaudeAi window must not be killed during batch quota refresh"
        );
        assert_eq!(
            decide_existing_window_action(Some(&oauth), &desired),
            ExistingWindowAction::PreserveActiveNonBridgeWindow,
            "active OAuth window must not be killed during batch quota refresh"
        );
        assert_eq!(
            decide_existing_window_action(None, &desired),
            ExistingWindowAction::PreserveActiveNonBridgeWindow,
            "untracked shortcut window must not be killed during batch quota refresh"
        );
        assert_eq!(
            decide_existing_window_action(Some(&desired), &desired),
            ExistingWindowAction::HotForward
        );
        assert_eq!(
            decide_existing_window_action(Some(&stale_qsync), &desired),
            ExistingWindowAction::ControlledReopen
        );
    }
}
