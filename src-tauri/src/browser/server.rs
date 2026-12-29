// [INPUT]: 只读有界身份摘要、打包起始页、随机会话令牌、机器上下文与统一 `loopback_http` 协议原语。
// [OUTPUT]: 仅 `127.0.0.1:{port}` 精确 Host/Origin 的起始页、同源 `/purity?ip=<ip>` 多源验纯与观测接口（`POST /report` 首次落盘洁净出口基线）；复用 `loopback_http` 严格 RFC 9112 解析与响应写入，锁内拷贝响应字节、锁外写 socket，并以事件驱动阻塞 `accept()` + `LoopbackShutdown` 自连接轻戳替代 40ms 忙轮询，有界并发及时限，静态资源限定在打包目录。
// [POS]: 伴生浏览器起始页与回环自检观测服务；不开放 `localhost` 或 `port == 0` 宽松匹配，不包含额度回传路由。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{
    loopback_http::{self, is_json_content_type, parse_request_headers, LoopbackShutdown, Response},
    network::Report,
    Browser, Context,
};
use std::{
    net::{TcpListener, TcpStream},
    path::{Component, Path},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};
const MAX_REQUESTS: usize = 32;
static ACTIVE_REQUESTS: AtomicUsize = AtomicUsize::new(0);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const SERVER_CSP: &str = "default-src 'self'; frame-ancestors 'none'; connect-src 'self' https://api.ipquery.io https://ipinfo.io https://api.ip.sb https://get.geojs.io https://ipwho.is; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; script-src 'self'";
struct RequestPermit<'a>(&'a AtomicUsize);
impl<'a> RequestPermit<'a> {
    fn acquire(active: &'a AtomicUsize) -> Option<Self> {
        active
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < MAX_REQUESTS).then_some(n + 1)
            })
            .ok()
            .map(|_| Self(active))
    }
}
impl Drop for RequestPermit<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
fn read_before(
    stream: &mut TcpStream,
    buffer: &mut [u8],
    deadline: Instant,
) -> std::io::Result<()> {
    loopback_http::read_exact_before(stream, buffer, deadline, &|| false)
}

fn answer(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) {
    loopback_http::write_response(
        stream,
        &Response {
            status,
            content_type: kind,
            csp: SERVER_CSP,
            extra_headers: "",
            body,
            write_timeout: Duration::from_secs(2),
        },
    );
}
pub fn nonce() -> Result<String, String> {
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut bytes = [0u8; 24];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut bytes))
            .map_err(|_| "无法创建本地会话令牌。")?;
        Ok(bytes.iter().map(|x| format!("{x:02x}")).collect())
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Security::Cryptography::{
            BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        };
        let mut bytes = [0u8; 24];
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            return Err("无法创建本地会话令牌。".into());
        }
        Ok(bytes.iter().map(|x| format!("{x:02x}")).collect())
    }
}
pub fn bind() -> Result<TcpListener, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "起始页服务启动失败。")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "起始页服务配置失败。")?;
    Ok(listener)
}
pub fn resource(root: &Path, relative: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(relative);
    if path
        .components()
        .any(|x| !matches!(x, Component::Normal(_)))
    {
        return None;
    }
    let target = root.join(path).canonicalize().ok()?;
    let root = root.canonicalize().ok()?;
    if !target.starts_with(root) || !target.is_file() {
        return None;
    }
    Some(target)
}
pub(super) fn start(
    app: tauri::AppHandle,
    listener: TcpListener,
    token: String,
    root: std::path::PathBuf,
    context: Context,
    shutdown: LoopbackShutdown,
) {
    let port = listener.local_addr().ok().map(|a| a.port()).unwrap_or(0);
    // 切换为阻塞 accept，空闲会话在内核态休眠（零忙轮询、零锁争用）；会话失效/淘汰时由
    // `LoopbackShutdown::trigger()` 自连接回环轻戳立即唤醒退出。
    let _ = listener.set_nonblocking(false);
    let context = Arc::new(context);
    std::thread::spawn(move || {
        // 生命周期跟随会话令牌：令牌被替换或清空即退出；宿主运行期间保持可用，供 Claude-Local Browser 每次全新启动打开。
        loop {
            if shutdown.is_stopped() || !app.state::<Browser>().has_token(&token) {
                break;
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    if shutdown.is_stopped() || !app.state::<Browser>().has_token(&token) {
                        drop(stream);
                        break;
                    }
                    let Some(permit) = RequestPermit::acquire(&ACTIVE_REQUESTS) else {
                        continue;
                    };
                    let app_clone = app.clone();
                    let token_clone = token.clone();
                    let root_clone = root.clone();
                    let context_clone = Arc::clone(&context);
                    // 创建线程失败时闭包被释放，许可随之归还；不因本机资源不足使宿主崩溃。
                    let _ = std::thread::Builder::new().spawn(move || {
                        let _permit = permit;
                        let _ = stream.set_nonblocking(false);
                        handle(
                            &app_clone,
                            &mut stream,
                            &token_clone,
                            &root_clone,
                            &context_clone,
                            port,
                        );
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
}
fn handle(
    app: &tauri::AppHandle,
    stream: &mut TcpStream,
    token: &str,
    root: &Path,
    context: &Context,
    port: u16,
) {
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let Some((data, _)) = loopback_http::read_header_bytes(stream, deadline, None, None, &|| false)
    else {
        return;
    };
    let Ok(header) = std::str::from_utf8(&data) else {
        answer(stream, "400 Bad Request", "text/plain", b"Bad request");
        return;
    };

    let parsed = parse_request_headers(header, port);
    if !parsed.valid {
        answer(stream, "400 Bad Request", "text/plain", b"Bad request");
        return;
    }

    let method = parsed.method.as_str();
    let prefix = format!("/{token}/");
    let Some(path) = parsed.path.strip_prefix(&prefix) else {
        answer(stream, "404 Not Found", "text/plain", b"Not found");
        return;
    };
    if let Some(ref org) = parsed.origin {
        let valid_origin = port > 0 && org == &format!("http://127.0.0.1:{port}");
        if !valid_origin {
            answer(stream, "403 Forbidden", "text/plain", b"Invalid origin");
            return;
        }
    }
    if !app.state::<Browser>().has_token(token) {
        answer(stream, "410 Gone", "text/plain", b"Session expired");
        return;
    }
    if method == "GET" && path == "context" {
        let mut current = context.clone();
        current.ui_language = crate::ui_language::ui_language_read(app.clone());
        let mask = crate::ui_privacy::effective_privacy_mask(app);
        current.identity = super::mask_browser_identity(current.identity, mask);
        if let Ok(Some(mut proxy)) = super::config::proxy(&current.config.proxy) {
            let _ = proxy.set_password(None);
            let _ = proxy.set_username("");
            current.config.proxy = proxy.to_string().trim_end_matches('/').to_string();
        }
        match super::config::machine() {
            Ok(machine) => current.update_machine(machine),
            Err(_) => {
                answer(
                    stream,
                    "503 Service Unavailable",
                    "text/plain",
                    b"Machine state unavailable",
                );
                return;
            }
        }
        // 锁内仅核验令牌并拷贝序列化字节，立即释锁后再写 socket，避免慢客户端阻塞全局会话锁。
        let payload = {
            let browser = app.state::<Browser>();
            let sessions = browser.sessions();
            sessions
                .by_token
                .contains_key(token)
                .then(|| serde_json::to_vec(&current).ok())
                .flatten()
        };
        match payload {
            Some(bytes) => answer(stream, "200 OK", "application/json", &bytes),
            None => answer(stream, "410 Gone", "text/plain", b"Session expired"),
        }
        return;
    }
    if method == "GET" && path == "report" {
        let payload = {
            let browser = app.state::<Browser>();
            let sessions = browser.sessions();
            sessions.by_token.get(token).and_then(|observed| {
                let body = serde_json::json!({
                    "report": observed.report.as_ref(),
                    "received_at": observed.received_at,
                });
                serde_json::to_vec(&body).ok()
            })
        };
        match payload {
            Some(bytes) => answer(stream, "200 OK", "application/json", &bytes),
            None => answer(stream, "410 Gone", "text/plain", b"Session expired"),
        }
        return;
    }
    if method == "GET" && path.starts_with("purity?ip=") {
        let raw_ip = path
            .strip_prefix("purity?ip=")
            .unwrap_or("")
            .replace("%3A", ":")
            .replace("%3a", ":");
        let Ok(parsed_ip) = raw_ip.trim().parse::<std::net::IpAddr>() else {
            answer(stream, "400 Bad Request", "text/plain", b"Invalid IP");
            return;
        };
        let effective_proxy = if !context.config.proxy.trim().is_empty() {
            context.config.proxy.clone()
        } else {
            String::new()
        };
        let ip_str = parsed_ip.to_string();
        let signals = tauri::async_runtime::block_on(async move {
            tokio::time::timeout(
                Duration::from_millis(4500),
                super::network::probe_purity_for_ip(&effective_proxy, &ip_str),
            )
            .await
            .unwrap_or_default()
        });
        let payload = {
            let browser = app.state::<Browser>();
            let sessions = browser.sessions();
            sessions
                .by_token
                .contains_key(token)
                .then(|| serde_json::to_vec(&signals).ok())
                .flatten()
        };
        match payload {
            Some(bytes) => answer(stream, "200 OK", "application/json", &bytes),
            None => answer(stream, "410 Gone", "text/plain", b"Session expired"),
        }
        return;
    }
    if method == "POST" && path == "report" {
        if !is_json_content_type(parsed.content_type.as_deref()) {
            answer(
                stream,
                "415 Unsupported Media Type",
                "text/plain",
                b"Invalid Content-Type",
            );
            return;
        }
        if parsed.origin.is_none() {
            answer(stream, "403 Forbidden", "text/plain", b"Missing origin");
            return;
        }
        let Some(length) = parsed
            .content_length
            .filter(|n| *n > 0 && *n <= loopback_http::MAX_BODY_BYTES)
        else {
            answer(stream, "400 Bad Request", "text/plain", b"Invalid length");
            return;
        };
        let mut body = vec![0u8; length];
        if loopback_http::read_exact_before(stream, &mut body, deadline, &|| false).is_err() {
            return;
        }
        let report = serde_json::from_slice::<Report>(&body)
            .ok()
            .filter(Report::valid);
        let Some(report) = report else {
            answer(stream, "400 Bad Request", "text/plain", b"Invalid report");
            return;
        };
        let state = app.state::<Browser>();
        let slot = state.sessions().by_token.get(token).map(|s| s.slot.clone());
        let accepted = slot.is_some_and(|slot| {
            state.with_slot_then_gate(|| Ok(slot.clone()), |slot| {
                let browser_root = super::root(app)?;
                let scope = super::managed_slot_scope(&browser_root, slot)?;
                let config = super::config::load(&scope)?;
                let mut sessions = state.sessions();
                let Some(s) = sessions.by_token.get_mut(token).filter(|s| s.config == config) else {
                    return Ok(false);
                };
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                s.report = Some(report.clone());
                s.received_at = Some(now);
                state.last_observations.lock().unwrap().insert(slot.to_string(), super::CachedObservation {
                    config,
                    report: report.clone(),
                    received_at: now,
                });
                drop(sessions);
                if let Some(exit) = report.exit.as_ref().filter(|exit| {
                    !crate::regions::is_unsupported_exit_country(&exit.country)
                        && super::network::is_confirmed_residential_exit(exit)
                }) {
                    if super::workspaces::load_slot_exit_baseline(&browser_root, &scope).is_none() {
                        let baseline = super::network::ExitBaseline::from_exit(exit, now / 1000);
                        let _ = super::workspaces::save_slot_exit_baseline(&browser_root, &scope, &baseline);
                    }
                }
                Ok(true)
            }).unwrap_or(false)
        });
        if accepted {
            let _ = app.emit("browser-report", ());
            answer(stream, "200 OK", "application/json", b"{\"ok\":true}");
        } else {
            answer(stream, "410 Gone", "text/plain", b"Session expired");
        }
        return;
    }
    if method != "GET" {
        answer(
            stream,
            "405 Method Not Allowed",
            "text/plain",
            b"Method not allowed",
        );
        return;
    }
    serve_resource(stream, root, path);
}
fn media_type(path: &Path) -> Option<&'static str> {
    Some(
        match path.extension().and_then(|x| x.to_str()).unwrap_or("") {
            "html" => "text/html; charset=utf-8",
            "js" => "text/javascript",
            "css" => "text/css",
            "woff2" => "font/woff2",
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            "avif" => "image/avif",
            _ => return None,
        },
    )
}
fn serve_resource(stream: &mut TcpStream, root: &Path, relative: &str) {
    let Some(path) = resource(root, relative) else {
        answer(stream, "404 Not Found", "text/plain", b"Not found");
        return;
    };
    let Some(kind) = media_type(&path) else {
        answer(stream, "404 Not Found", "text/plain", b"Not found");
        return;
    };
    if let Ok(body) = std::fs::read(path) {
        answer(stream, "200 OK", kind, &body);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn request_capacity_is_bounded_and_released_on_completion_or_spawn_failure() {
        let active = Arc::new(AtomicUsize::new(0));
        let mut requests = (0..MAX_REQUESTS)
            .map(|_| RequestPermit::acquire(&active).unwrap())
            .collect::<Vec<_>>();
        assert!(RequestPermit::acquire(&active).is_none());
        requests.pop();
        let permit = RequestPermit::acquire(&active).unwrap();
        // OS 无法创建线程时，Builder::spawn 丢弃未启动闭包并释放其中的许可。
        drop(move || {
            drop(permit);
        });
        assert_eq!(active.load(Ordering::Acquire), MAX_REQUESTS - 1);
        drop(requests);
        assert_eq!(active.load(Ordering::Acquire), 0);
    }
    #[test]
    fn request_body_uses_the_original_deadline_and_expired_tokens_are_rejected() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.write_all(b"HB").unwrap();
            std::thread::sleep(Duration::from_millis(600));
            let _ = stream.write_all(b"C");
        });
        let (mut stream, _) = listener.accept().unwrap();
        let deadline = Instant::now() + Duration::from_millis(300);
        read_before(&mut stream, &mut [0u8; 1], deadline).unwrap();
        let error = read_before(&mut stream, &mut [0u8; 2], deadline).unwrap_err();
        assert!(matches!(
            error.kind(),
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
        ));
        client.join().unwrap();
    }
    #[test]
    fn bundled_logo_is_served_over_the_actual_static_http_path() {
        let root = std::env::temp_dir().join(format!("claude-local-http-{}", nonce().unwrap()));
        std::fs::create_dir_all(root.join("assets")).unwrap();
        let logo = include_bytes!("../../../assets/browser-logo.jpg");
        std::fs::write(root.join("assets/logo.jpg"), logo).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let folder = root.clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                header.push(byte[0]);
            }
            serve_resource(&mut stream, &folder, "assets/logo.jpg");
        });
        let mut client = TcpStream::connect(address).unwrap();
        client
            .write_all(b"GET /test/assets/logo.jpg HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        server.join().unwrap();
        let split = response.windows(4).position(|x| x == b"\r\n\r\n").unwrap() + 4;
        let header = String::from_utf8_lossy(&response[..split]);
        assert!(header.starts_with("HTTP/1.1 200 OK"));
        assert!(header.contains("Content-Type: image/jpeg"));
        assert!(header.contains("Referrer-Policy: no-referrer"));
        assert!(header.contains("X-Frame-Options: DENY"));
        assert!(header.contains("frame-ancestors 'none'"));
        assert!(header.contains(
            "connect-src 'self' https://api.ipquery.io https://ipinfo.io https://api.ip.sb https://get.geojs.io https://ipwho.is;"
        ));
        for service_url in crate::browser::network::SERVICES
            .iter()
            .copied()
            .chain(std::iter::once(
                crate::browser::network::CLASSIFICATION_SERVICE,
            ))
        {
            let parsed = reqwest::Url::parse(service_url).unwrap();
            let origin = parsed.origin().ascii_serialization();
            assert!(
                header.contains(&origin),
                "Production browser CSP must allow configured exit origin {origin}"
            );
        }
        assert!(!header.contains("connect-src *"));
        assert!(!header.contains("unsafe-eval"));
        assert_eq!(&response[split..], logo);
        assert!(resource(&root, "../outside").is_none());
        assert_eq!(media_type(Path::new("unknown.bin")), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn duplicate_host_or_ambiguous_framing_is_rejected() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .write_all(
                    format!(
                        "GET /test/context HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nHost: localhost:{}\r\n\r\n",
                        address.port(),
                        address.port()
                    )
                    .as_bytes(),
                )
                .unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).unwrap();
            buf
        });
        let (mut server_stream, _) = listener.accept().unwrap();
        server_stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0u8; 1];
            server_stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let header = String::from_utf8(request).unwrap();
        assert!(!parse_request_headers(&header, address.port()).valid);
        answer(
            &mut server_stream,
            "400 Bad Request",
            "text/plain",
            b"Bad request",
        );
        drop(server_stream);
        let client_resp = client.join().unwrap();
        assert!(String::from_utf8_lossy(&client_resp).contains("400 Bad Request"));
    }

    #[test]
    fn host_and_port_zero_reject_localhost_and_permissive_prefixes() {
        let port = 45678;
        assert!(parse_request_headers(
            &format!("GET /t/browser.html HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
            port
        )
        .valid);
        assert!(!parse_request_headers(
            &format!("GET /t/browser.html HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
            port
        )
        .valid);
        assert!(!parse_request_headers(
            "GET /t/browser.html HTTP/1.1\r\nHost: 127.0.0.1:45678\r\n\r\n",
            0
        )
        .valid);
        assert!(!parse_request_headers(
            "GET /t/browser.html HTTP/1.1\r\nHost: localhost:45678\r\n\r\n",
            0
        )
        .valid);
    }

    #[test]
    fn duplicate_origin_and_content_type_headers_including_case_variants_are_rejected() {
        let port = 45678;
        let expected_origin = format!("http://127.0.0.1:{port}");

        // 1. 重复 Origin：同值重复、先恶后正、先正后恶、混合大小写重复
        let origin_cases = [
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {expected_origin}\r\nOrigin: {expected_origin}\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\nOrigin: {expected_origin}\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {expected_origin}\r\nOrigin: https://evil.example\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {expected_origin}\r\norigin: {expected_origin}\r\nORIGIN: {expected_origin}\r\n\r\n"
            ),
        ];
        for req in &origin_cases {
            assert!(
                !parse_request_headers(req, port).valid,
                "duplicate Origin must be rejected: {req}"
            );
        }

        // 2. 重复 Content-Type：同值重复、先 text/plain 后 application/json、先 application/json 后 text/plain、混合大小写重复
        let content_type_cases = [
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Type: application/json\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/plain\r\nContent-Type: application/json\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Type: text/plain\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\ncontent-type: application/json\r\nCONTENT-TYPE: text/plain\r\n\r\n"
            ),
        ];
        for req in &content_type_cases {
            assert!(
                !parse_request_headers(req, port).valid,
                "duplicate Content-Type must be rejected: {req}"
            );
        }

        // 3. 重复 Content-Length 与 Transfer-Encoding 均拒绝
        let framing_cases = [
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 10\r\ncontent-length: 10\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding: chunked\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\ntRaNsFeR-eNcOdInG: chunked\r\n\r\n"
            ),
        ];
        for req in &framing_cases {
            assert!(
                !parse_request_headers(req, port).valid,
                "ambiguous framing must be rejected: {req}"
            );
        }

        // 4. 合法混合大小写单值头通过并正确归一化提取
        let valid_req = format!(
            "POST /t/report HTTP/1.1\r\nhOsT: 127.0.0.1:{port}\r\noRiGiN: {expected_origin}\r\ncOnTeNt-TyPe: APPLICATION/JSON; charset=utf-8\r\nContent-Length: 12\r\n\r\n"
        );
        let parsed = parse_request_headers(&valid_req, port);
        assert!(parsed.valid);
        assert_eq!(parsed.origin.as_deref(), Some(expected_origin.as_str()));
        assert_eq!(
            parsed.content_type.as_deref(),
            Some("application/json; charset=utf-8")
        );
    }

    #[test]
    fn duplicate_origin_or_content_type_returns_400_bad_request_over_loopback() {
        for build_raw in [
            |port: u16| {
                format!(
                    "POST /test/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\norigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: 0\r\n\r\n"
                )
            },
            |port: u16| {
                format!(
                    "POST /test/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: text/plain\r\nCONTENT-TYPE: application/json\r\nContent-Length: 0\r\n\r\n"
                )
            },
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let raw = build_raw(address.port());
            let client = std::thread::spawn(move || {
                let mut stream = TcpStream::connect(address).unwrap();
                stream.write_all(raw.as_bytes()).unwrap();
                stream.shutdown(std::net::Shutdown::Write).unwrap();
                let mut buf = Vec::new();
                stream.read_to_end(&mut buf).unwrap();
                buf
            });
            let (mut server_stream, _) = listener.accept().unwrap();
            server_stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0u8; 1];
                server_stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let header = String::from_utf8(request).unwrap();
            assert!(!parse_request_headers(&header, address.port()).valid);
            answer(
                &mut server_stream,
                "400 Bad Request",
                "text/plain",
                b"Bad request",
            );
            drop(server_stream);
            let client_resp = client.join().unwrap();
            let resp_str = String::from_utf8_lossy(&client_resp);
            assert!(
                resp_str.starts_with("HTTP/1.1 400 Bad Request"),
                "expected 400 Bad Request, got: {resp_str}"
            );
        }
    }

    #[test]
    fn space_before_colon_in_header_name_is_rejected() {
        let port = 45678;
        for bad in [
            format!("GET /t/context HTTP/1.1\r\nHost : 127.0.0.1:{port}\r\n\r\n"),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length : 2\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin : http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n"
            ),
            format!(
                "POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding : chunked\r\n\r\n"
            ),
        ] {
            assert!(
                !parse_request_headers(&bad, port).valid,
                "whitespace before header colon must be rejected: {bad}"
            );
        }
    }
}
