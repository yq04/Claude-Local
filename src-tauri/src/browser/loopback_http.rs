// [INPUT]: Local loopback TCP streams (`127.0.0.1:{port}`), strict RFC 9112 request budgets, cooperative cancellation callbacks, and HTTP response descriptors.
// [OUTPUT]: Unified strict RFC 9112 HTTP/1.1 request header parser & bounded body reader (`parse_request_headers`, `read_header_bytes`, `read_exact_before`, `read_request`, `is_json_content_type`), standardized security-header response writer (`write_response`), and event-driven self-connect shutdown handle (`LoopbackShutdown`) shared by `server.rs` and `quota_existing.rs`.
// [POS]: Single loopback HTTP protocol foundation for the companion browser subsystem; eliminates duplicated parsers/writers and busy-poll accept loops.
// [PROTOCOL]: Update this header and `src-tauri/src/browser/CLAUDE.md` whenever protocol rules change.
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub(crate) const MAX_HEADER_BYTES: usize = 8192;
pub(crate) const MAX_BODY_BYTES: usize = crate::generated_specs::MV3_MAX_BODY_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedHeaders {
    pub(crate) valid: bool,
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) content_type: Option<String>,
    pub(crate) content_length: Option<usize>,
    pub(crate) origin: Option<String>,
    pub(crate) requested_method: Option<String>,
    pub(crate) requested_headers: Option<String>,
}

/// Strictly validates an HTTP/1.1 loopback request header block per RFC 9112:
/// - Request line must contain exactly 3 whitespace-separated tokens ending in `HTTP/1.1`.
/// - Rejects any non-empty header line lacking `:`, empty header names, or ASCII whitespace/control
///   characters inside header names (including space before `:`).
/// - Rejects `Transfer-Encoding` unconditionally.
/// - Requires `port > 0` and exactly one `Host` header equal to `127.0.0.1:{port}`.
/// - Rejects duplicate `Host`, `Origin`, `Content-Type`, `Content-Length`,
///   `Access-Control-Request-Method`, and `Access-Control-Request-Headers` headers.
pub(crate) fn parse_request_headers(header: &str, port: u16) -> ParsedHeaders {
    let mut lines = header.lines();
    let request_line = lines.next().unwrap_or("");
    let mut words = request_line.split_whitespace();
    let method = words.next().unwrap_or("").to_string();
    let path = words.next().unwrap_or("").to_string();
    let version = words.next().unwrap_or("");
    let request_line_valid =
        !method.is_empty() && !path.is_empty() && version == "HTTP/1.1" && words.next().is_none();

    let mut host_count = 0usize;
    let mut host_valid = false;
    let mut content_length_count = 0usize;
    let mut content_length_valid = true;
    let mut content_length = None;
    let mut content_type_count = 0usize;
    let mut content_type = None;
    let mut origin_count = 0usize;
    let mut origin = None;
    let mut acrm_count = 0usize;
    let mut requested_method = None;
    let mut acrh_count = 0usize;
    let mut requested_headers = None;
    let mut has_transfer_encoding = false;
    let mut has_invalid_header = false;
    let expected_host = format!("127.0.0.1:{port}");

    for line in lines.filter(|line| !line.is_empty()) {
        let Some((raw_key, raw_value)) = line.split_once(':') else {
            has_invalid_header = true;
            continue;
        };
        if raw_key.is_empty()
            || raw_key
                .bytes()
                .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        {
            has_invalid_header = true;
            continue;
        }
        let key = raw_key.to_ascii_lowercase();
        let value = raw_value.trim();
        match key.as_str() {
            "host" => {
                host_count += 1;
                if port > 0 && value == expected_host {
                    host_valid = true;
                }
            }
            "content-length" => {
                content_length_count += 1;
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    content_length_valid = false;
                } else if let Ok(parsed) = value.parse::<usize>() {
                    if content_length.is_none() {
                        content_length = Some(parsed);
                    }
                } else {
                    content_length_valid = false;
                }
            }
            "content-type" => {
                content_type_count += 1;
                if content_type.is_none() {
                    content_type = Some(value.to_ascii_lowercase());
                }
            }
            "origin" => {
                origin_count += 1;
                if origin.is_none() {
                    origin = Some(value.to_string());
                }
            }
            "access-control-request-method" => {
                acrm_count += 1;
                if requested_method.is_none() {
                    requested_method = Some(value.to_string());
                }
            }
            "access-control-request-headers" => {
                acrh_count += 1;
                if requested_headers.is_none() {
                    requested_headers = Some(value.to_ascii_lowercase());
                }
            }
            "transfer-encoding" => has_transfer_encoding = true,
            _ => {}
        }
    }

    ParsedHeaders {
        valid: request_line_valid
            && !has_invalid_header
            && host_count == 1
            && host_valid
            && content_length_count <= 1
            && content_length_valid
            && content_type_count <= 1
            && origin_count <= 1
            && acrm_count <= 1
            && acrh_count <= 1
            && !has_transfer_encoding,
        method,
        path,
        content_type,
        content_length,
        origin,
        requested_method,
        requested_headers,
    }
}

/// Accepts `application/json` and parameter variants such as `application/json; charset=utf-8`,
/// while rejecting prefix spoofing such as `application/jsonx`.
pub(crate) fn is_json_content_type(ct: Option<&str>) -> bool {
    ct.is_some_and(|raw| {
        let media_type = raw.split(';').next().unwrap_or("").trim();
        media_type.eq_ignore_ascii_case("application/json")
    })
}

/// Reads exact bytes into `buffer` before `deadline`, checking `cancelled()` cooperatively.
pub(crate) fn read_exact_before(
    stream: &mut TcpStream,
    mut buffer: &mut [u8],
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> std::io::Result<()> {
    while !buffer.is_empty() {
        if cancelled() {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(std::io::ErrorKind::TimedOut)?;
        stream.set_read_timeout(Some(remaining.min(Duration::from_millis(250))))?;
        match stream.read(buffer) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => buffer = &mut buffer[n..],
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if Instant::now() >= deadline {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Reads raw HTTP/1.1 header bytes up to `\r\n\r\n` (max `MAX_HEADER_BYTES`), enforcing optional
/// `first_byte_timeout` (against slow/empty socket DoS) and `header_body_timeout`.
/// Returns `(header_bytes, remaining_request_deadline)`.
pub(crate) fn read_header_bytes(
    stream: &mut TcpStream,
    deadline: Instant,
    first_byte_timeout: Option<Duration>,
    header_body_timeout: Option<Duration>,
    cancelled: &dyn Fn() -> bool,
) -> Option<(Vec<u8>, Instant)> {
    let mut header = Vec::new();
    let mut byte = [0u8; 1];

    if let Some(first_timeout) = first_byte_timeout {
        let first_byte_deadline = deadline.min(Instant::now() + first_timeout);
        loop {
            if cancelled() {
                return None;
            }
            let wait = first_byte_deadline
                .checked_duration_since(Instant::now())
                .filter(|d| !d.is_zero())?
                .min(Duration::from_millis(50));
            stream.set_read_timeout(Some(wait)).ok()?;
            match stream.read(&mut byte) {
                Ok(0) => return None,
                Ok(_) => {
                    header.push(byte[0]);
                    break;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                            | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(_) => return None,
            }
        }
    }

    let request_deadline =
        header_body_timeout.map_or(deadline, |limit| deadline.min(Instant::now() + limit));
    while header.len() < MAX_HEADER_BYTES && !header.ends_with(b"\r\n\r\n") {
        if cancelled() {
            return None;
        }
        let wait = request_deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())?
            .min(Duration::from_millis(250));
        stream.set_read_timeout(Some(wait)).ok()?;
        match stream.read(&mut byte) {
            Ok(0) => return None,
            Ok(_) => header.push(byte[0]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(_) => return None,
        }
    }
    if !header.ends_with(b"\r\n\r\n") {
        return None;
    }
    Some((header, request_deadline))
}

pub(crate) struct HttpRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) origin: Option<String>,
    pub(crate) content_type: Option<String>,
    pub(crate) requested_method: Option<String>,
    pub(crate) requested_headers: Option<String>,
    pub(crate) body: Vec<u8>,
}

pub(crate) struct ReadRequestOptions<'a> {
    pub(crate) port: u16,
    pub(crate) deadline: Instant,
    pub(crate) first_byte_timeout: Option<Duration>,
    pub(crate) header_body_timeout: Option<Duration>,
    pub(crate) max_body: usize,
    pub(crate) require_post_body: bool,
    pub(crate) cancelled: &'a dyn Fn() -> bool,
}

/// Reads and strictly validates a bounded loopback HTTP/1.1 request (headers + optional body).
pub(crate) fn read_request(
    stream: &mut TcpStream,
    opts: &ReadRequestOptions<'_>,
) -> Option<HttpRequest> {
    let (raw_header, request_deadline) = read_header_bytes(
        stream,
        opts.deadline,
        opts.first_byte_timeout,
        opts.header_body_timeout,
        opts.cancelled,
    )?;
    let text = std::str::from_utf8(&raw_header).ok()?;
    let parsed = parse_request_headers(text, opts.port);
    if !parsed.valid {
        return None;
    }
    if parsed.content_length.is_some_and(|n| n > opts.max_body) {
        return None;
    }
    let size = parsed.content_length.unwrap_or(0);
    if opts.require_post_body && parsed.method == "POST" && size == 0 {
        return None;
    }
    let mut body = vec![0u8; size];
    if size > 0
        && read_exact_before(stream, &mut body, request_deadline, opts.cancelled).is_err()
    {
        return None;
    }
    Some(HttpRequest {
        method: parsed.method,
        path: parsed.path,
        origin: parsed.origin,
        content_type: parsed.content_type,
        requested_method: parsed.requested_method,
        requested_headers: parsed.requested_headers,
        body,
    })
}

pub(crate) struct Response<'a> {
    pub(crate) status: &'a str,
    pub(crate) content_type: &'a str,
    pub(crate) csp: &'a str,
    pub(crate) extra_headers: &'a str,
    pub(crate) body: &'a [u8],
    pub(crate) write_timeout: Duration,
}

/// Writes an HTTP/1.1 response with consistent loopback hardening headers and bounded write timeout.
pub(crate) fn write_response(stream: &mut TcpStream, resp: &Response<'_>) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {len}\r\nCache-Control: no-store\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {csp}\r\n{extra}\r\n",
        status = resp.status,
        ct = resp.content_type,
        len = resp.body.len(),
        csp = resp.csp,
        extra = resp.extra_headers,
    );
    let _ = stream.set_write_timeout(Some(resp.write_timeout));
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(resp.body);
}

/// Event-driven shutdown signal for a blocking loopback `TcpListener::accept()` loop.
/// Calling `trigger()` flips the atomic stop flag and issues a short loopback self-connect poke
/// so the listener exits immediately without periodic busy polling or mutex acquisitions.
#[derive(Clone, Debug)]
pub(crate) struct LoopbackShutdown {
    port: u16,
    stopped: Arc<AtomicBool>,
}

impl LoopbackShutdown {
    pub(crate) fn new(port: u16) -> Self {
        Self {
            port,
            stopped: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub(crate) fn trigger(&self) {
        if !self.stopped.swap(true, Ordering::AcqRel) && self.port > 0 {
            let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
            let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, sync::Mutex};

    #[test]
    fn rfc9112_parser_enforces_strict_host_whitespace_duplicates_and_framing() {
        let port = 45678;
        let ok = parse_request_headers(
            &format!(
                "POST /tok/report HTTP/1.1\r\nhOsT: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: APPLICATION/JSON; charset=utf-8\r\nContent-Length: 16\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: Content-Type\r\n\r\n"
            ),
            port,
        );
        assert!(ok.valid);
        assert_eq!(ok.method, "POST");
        assert_eq!(ok.path, "/tok/report");
        assert_eq!(ok.content_length, Some(16));
        assert_eq!(
            ok.content_type.as_deref(),
            Some("application/json; charset=utf-8")
        );
        assert_eq!(ok.requested_method.as_deref(), Some("POST"));
        assert_eq!(ok.requested_headers.as_deref(), Some("content-type"));

        for bad in [
            // Non-HTTP/1.1
            format!("GET /t/context HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
            // Malformed line without colon
            format!("GET /t/context HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nGarbageLine\r\n\r\n"),
            // Whitespace before colon
            format!("GET /t/context HTTP/1.1\r\nHost : 127.0.0.1:{port}\r\n\r\n"),
            format!("GET /t/context HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Test\t: 1\r\n\r\n"),
            // Transfer-Encoding
            format!("POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding: chunked\r\n\r\n"),
            // Duplicate single-value headers
            format!("GET /t/context HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
            format!("GET /t/context HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: a\r\norigin: b\r\n\r\n"),
            format!("POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/plain\r\ncontent-type: application/json\r\n\r\n"),
            format!("POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\n"),
            format!("OPTIONS /t/q HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Method: GET\r\n\r\n"),
            format!("OPTIONS /t/q HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccess-Control-Request-Headers: a\r\nAccess-Control-Request-Headers: b\r\n\r\n"),
            // Signed Content-Length
            format!("POST /t/report HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: +2\r\n\r\n"),
            // Wrong host / localhost
            format!("GET /t/context HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
        ] {
            assert!(
                !parse_request_headers(&bad, port).valid,
                "malformed or ambiguous request must be rejected: {bad}"
            );
        }

        // port == 0 must always be rejected
        assert!(
            !parse_request_headers(
                "GET /t/context HTTP/1.1\r\nHost: 127.0.0.1:45678\r\n\r\n",
                0
            )
            .valid
        );

        assert!(is_json_content_type(Some("application/json")));
        assert!(is_json_content_type(Some("application/json; charset=utf-8")));
        assert!(is_json_content_type(Some("APPLICATION/JSON ; charset=UTF-8")));
        assert!(!is_json_content_type(Some("application/jsonx")));
        assert!(!is_json_content_type(Some("text/plain")));
        assert!(!is_json_content_type(None));
    }

    #[test]
    fn loopback_shutdown_wakes_blocking_accept_immediately_without_polling() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(false).unwrap();
        let shutdown = LoopbackShutdown::new(port);
        let shutdown_bg = shutdown.clone();
        let started_flag = Arc::new(AtomicBool::new(false));
        let started_bg = Arc::clone(&started_flag);

        let handle = std::thread::spawn(move || {
            started_bg.store(true, Ordering::Release);
            loop {
                if shutdown_bg.is_stopped() {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        if shutdown_bg.is_stopped() {
                            drop(stream);
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });

        while !started_flag.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(20));
        let t0 = Instant::now();
        shutdown.trigger();
        handle.join().unwrap();
        assert!(
            t0.elapsed() < Duration::from_millis(500),
            "blocking accept must wake immediately on shutdown poke, took {:?}",
            t0.elapsed()
        );
        // Triggering again is a safe no-op.
        shutdown.trigger();
        assert!(shutdown.is_stopped());
    }

    #[test]
    fn snapshot_under_lock_then_write_does_not_hold_mutex_across_slow_socket() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let shared = Arc::new(Mutex::new(vec![b'x'; 512 * 1024]));
        let shared_server = Arc::clone(&shared);
        let write_started = Arc::new(AtomicBool::new(false));
        let write_started_s = Arc::clone(&write_started);

        // Hold client open without reading for 200ms to force socket write buffering/backpressure.
        let client = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(addr).unwrap();
            std::thread::sleep(Duration::from_millis(200));
            let mut resp = Vec::new();
            let _ = stream.read_to_end(&mut resp);
            resp
        });

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // Copy response bytes under lock, drop guard immediately, then write outside the lock.
            let payload = {
                let guard = shared_server.lock().unwrap();
                guard.clone()
            };
            write_started_s.store(true, Ordering::Release);
            write_response(
                &mut stream,
                &Response {
                    status: "200 OK",
                    content_type: "application/octet-stream",
                    csp: "default-src 'none'; frame-ancestors 'none'",
                    extra_headers: "",
                    body: &payload,
                    write_timeout: Duration::from_secs(2),
                },
            );
        });

        while !write_started.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        let lock_t0 = Instant::now();
        let _guard = shared.lock().unwrap();
        assert!(
            lock_t0.elapsed() < Duration::from_millis(50),
            "mutex must be immediately acquirable while slow socket write is in progress"
        );
        drop(_guard);

        server.join().unwrap();
        let resp = client.join().unwrap();
        assert!(resp.starts_with(b"HTTP/1.1 200 OK\r\n"));
        assert!(resp.windows(b"X-Content-Type-Options: nosniff".len()).any(|w| w == b"X-Content-Type-Options: nosniff"));
    }

    #[test]
    fn write_response_emits_standard_security_headers_and_optional_cors() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            write_response(
                &mut stream,
                &Response {
                    status: "200 OK",
                    content_type: "application/json",
                    csp: "default-src 'none'; frame-ancestors 'none'",
                    extra_headers: "Access-Control-Allow-Origin: chrome-extension://test\r\nVary: Origin\r\n",
                    body: b"{\"ok\":true}",
                    write_timeout: Duration::from_secs(1),
                },
            );
        });
        let mut client = TcpStream::connect(addr).unwrap();
        let mut raw = String::new();
        client.read_to_string(&mut raw).unwrap();
        server.join().unwrap();
        assert!(raw.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(raw.contains("Content-Type: application/json\r\n"));
        assert!(raw.contains("Content-Length: 11\r\n"));
        assert!(raw.contains("Cache-Control: no-store\r\n"));
        assert!(raw.contains("X-Frame-Options: DENY\r\n"));
        assert!(raw.contains("Referrer-Policy: no-referrer\r\n"));
        assert!(raw.contains("Content-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\n"));
        assert!(raw.contains("Access-Control-Allow-Origin: chrome-extension://test\r\n"));
        assert!(raw.ends_with("\r\n\r\n{\"ok\":true}"));
    }
}
