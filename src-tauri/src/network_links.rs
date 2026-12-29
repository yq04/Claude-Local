// [INPUT]: 四个固定 Claude 服务目标、按「活跃 CLI 代理 -> 当前浏览器槽位代理 -> 系统代理 -> 直连」优先级解析的只读路由（SOCKS 自动升级 socks5h/socks4a 远程 DNS、非空无效代理 fail-closed、回环端口异步预检）和用户手动诊断命令。
// [OUTPUT]: 四域名只读连通性诊断（适配双跳住宅代理握手预算、错峰建连与受限单次瞬态重试，并附带脱敏 `proxy_source`/`proxy_endpoint` 通道元数据）；重定向仅认可服务 HTTPS 目标且不跟随，下载探针验证有界版本正文，不输出正文或冒充出口核验。
// [POS]: 独立网络诊断接口；没有外部资源导航或供应商配置依赖，不读取密钥，诊断不上传凭据。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const RELEASE_VERSION_LIMIT: usize = 64;
// 双跳静态住宅代理（如中转 -> 住宅 SOCKS5）并发冷建连（代理隧道 + 远端 TLS 1.3 握手）实测可达 3.5–6.5s，
// 需留足单次握手预算与受限瞬态重试余量，避免 CLI 正常可用却因 5s 悬崖误报超时。
const PROBE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PROBE_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const PROBE_RETRY_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const PROBE_RETRY_BACKOFF: Duration = Duration::from_millis(250);
const PROBE_RETRY_ELAPSED_CAP: Duration = Duration::from_secs(11);
const PROBE_PROXY_STAGGER: Duration = Duration::from_millis(120);
const LOOPBACK_PREFLIGHT_TIMEOUT: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiagnosticProxySource {
    Cli,
    Browser,
    System,
    Direct,
}

impl DiagnosticProxySource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Cli => "cli",
            Self::Browser => "browser",
            Self::System => "system",
            Self::Direct => "direct",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiagnosticProxyRoute {
    pub proxy: String,
    pub source: DiagnosticProxySource,
    pub endpoint_display: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainCheckResult {
    pub domain: String,
    pub ok: bool,
    pub status_code: Option<u16>,
    pub latency_ms: Option<u64>,
    pub ip: Option<String>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_endpoint: Option<String>,
}

pub(crate) fn format_safe_proxy_endpoint(raw: &str) -> Option<String> {
    let normalized = crate::browser::config::normalize_reqwest_proxy(raw);
    if normalized.is_empty() {
        return None;
    }
    let url = reqwest::Url::parse(&normalized).ok()?;
    let host = url.host_str()?.trim_matches(['[', ']']);
    let port = url.port_or_known_default()?;
    if host.is_empty() || port == 0 {
        return None;
    }
    if host.contains(':') {
        Some(format!("[{host}]:{port}"))
    } else {
        Some(format!("{host}:{port}"))
    }
}

pub(crate) fn select_diagnostic_proxy_route(
    cli_proxy: Option<String>,
    browser_proxy: Option<String>,
    system_proxy: Option<String>,
) -> DiagnosticProxyRoute {
    let clean = |value: Option<String>| {
        value
            .map(|raw| raw.trim().to_string())
            .filter(|raw| !raw.is_empty())
    };
    if let Some(proxy) = clean(cli_proxy) {
        let endpoint_display = format_safe_proxy_endpoint(&proxy);
        return DiagnosticProxyRoute {
            proxy,
            source: DiagnosticProxySource::Cli,
            endpoint_display,
        };
    }
    if let Some(proxy) = clean(browser_proxy) {
        let endpoint_display = format_safe_proxy_endpoint(&proxy);
        return DiagnosticProxyRoute {
            proxy,
            source: DiagnosticProxySource::Browser,
            endpoint_display,
        };
    }
    if let Some(proxy) = clean(system_proxy) {
        let endpoint_display = format_safe_proxy_endpoint(&proxy);
        return DiagnosticProxyRoute {
            proxy,
            source: DiagnosticProxySource::System,
            endpoint_display,
        };
    }
    DiagnosticProxyRoute {
        proxy: String::new(),
        source: DiagnosticProxySource::Direct,
        endpoint_display: None,
    }
}

fn resolve_diagnostic_proxy_route(app: &tauri::AppHandle) -> DiagnosticProxyRoute {
    let cli_proxy = crate::identities::resolve_active_cli_http_proxy(app);
    if cli_proxy.as_deref().is_some_and(|p| !p.trim().is_empty()) {
        return select_diagnostic_proxy_route(cli_proxy, None, None);
    }
    let browser_proxy = crate::browser::configured_proxy(app);
    if browser_proxy
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty())
    {
        return select_diagnostic_proxy_route(None, browser_proxy, None);
    }
    let system_proxy = crate::browser::system_proxy();
    select_diagnostic_proxy_route(None, None, system_proxy)
}

async fn preflight_loopback_proxy_reachable(normalized_proxy: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(normalized_proxy) else {
        return false;
    };
    let Some(host) = url.host_str().map(|h| h.trim_matches(['[', ']'])) else {
        return false;
    };
    let Some(port) = url.port_or_known_default().filter(|&p| p > 0) else {
        return false;
    };
    if host == "127.0.0.1" {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        tokio::time::timeout(
            LOOPBACK_PREFLIGHT_TIMEOUT,
            tokio::net::TcpStream::connect(addr),
        )
        .await
        .is_ok_and(|res| res.is_ok())
    } else if host == "::1" {
        let addr = std::net::SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port));
        tokio::time::timeout(
            LOOPBACK_PREFLIGHT_TIMEOUT,
            tokio::net::TcpStream::connect(addr),
        )
        .await
        .is_ok_and(|res| res.is_ok())
    } else if host.eq_ignore_ascii_case("localhost") {
        let v4 = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        if tokio::time::timeout(
            Duration::from_millis(200),
            tokio::net::TcpStream::connect(v4),
        )
        .await
        .is_ok_and(|res| res.is_ok())
        {
            return true;
        }
        let v6 = std::net::SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port));
        tokio::time::timeout(
            Duration::from_millis(150),
            tokio::net::TcpStream::connect(v6),
        )
        .await
        .is_ok_and(|res| res.is_ok())
    } else {
        true
    }
}

fn valid_release_version(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).ok().is_some_and(|text| {
        let mut parts = text.trim_ascii().split('.');
        (0..3).all(|_| {
            parts.next().is_some_and(|part| {
                !part.is_empty()
                    && part.bytes().all(|byte| byte.is_ascii_digit())
                    && (part == "0" || !part.starts_with('0'))
            })
        }) && parts.next().is_none()
    })
}

fn valid_redirect_location(request_url: &str, location: Option<&str>) -> bool {
    let Some(target) = location
        .filter(|value| !value.trim().is_empty())
        .and_then(|value| reqwest::Url::parse(request_url).ok()?.join(value).ok())
    else {
        return false;
    };
    target.scheme() == "https"
        && target.port_or_known_default() == Some(443)
        && target.username().is_empty()
        && target.password().is_none()
        && target.host_str().is_some_and(|host| {
            ["claude.ai", "claude.com", "anthropic.com"]
                .iter()
                .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
        })
}

async fn validate_release_metadata(mut response: reqwest::Response) -> Result<(), &'static str> {
    if response.status() != reqwest::StatusCode::OK {
        return Err("下载版本信息响应异常");
    }
    if response
        .content_length()
        .is_some_and(|size| size > RELEASE_VERSION_LIMIT as u64)
    {
        return Err("下载版本信息过大");
    }
    let mut bytes = Vec::with_capacity(RELEASE_VERSION_LIMIT);
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        if error.is_timeout() {
            "请求超时"
        } else {
            "下载版本信息读取失败"
        }
    })? {
        if chunk.len() > RELEASE_VERSION_LIMIT - bytes.len() {
            return Err("下载版本信息过大");
        }
        bytes.extend_from_slice(&chunk);
    }
    if !valid_release_version(&bytes) {
        return Err("下载版本信息无效");
    }
    Ok(())
}

async fn diagnose_once(
    client: &reqwest::Client,
    domain: &str,
    url: &str,
    request_timeout: Duration,
    proxy_source: Option<&str>,
    proxy_endpoint: Option<&str>,
) -> (DomainCheckResult, bool) {
    let started = Instant::now();
    let release_metadata = domain == "downloads.claude.ai";
    let mut result = DomainCheckResult {
        domain: domain.to_string(),
        ok: false,
        status_code: None,
        latency_ms: None,
        ip: None,
        message: String::new(),
        proxy_source: proxy_source.map(str::to_string),
        proxy_endpoint: proxy_endpoint.map(str::to_string),
    };
    let mut retryable_transport = false;
    match client.get(url).timeout(request_timeout).send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            // 展示真实连接对端，不把独立 DNS 查询误称为这次连接的路由。
            result.ip = response
                .remote_addr()
                .map(|address| address.ip().to_string());
            result.status_code = Some(status);
            // 下载源必须交付有效版本正文，不能把对象不存在、重定向或质询当成下载可用。
            if release_metadata {
                match validate_release_metadata(response).await {
                    Ok(()) => {
                        result.ok = true;
                        result.message = "下载版本信息已验证".into();
                    }
                    Err(message) => result.message = message.into(),
                }
                result.latency_ms = Some(started.elapsed().as_millis() as u64);
                return (result, false);
            }
            // Cloudflare 对无脚本客户端返回可由浏览器完成的质询，说明已到达站点边缘；拦截规则不带此标记。
            let challenge = status == 403
                && response
                    .headers()
                    .get("cf-mitigated")
                    .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"challenge"));
            let redirect_ok = valid_redirect_location(
                url,
                response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok()),
            );
            result.ok = (200..300).contains(&status)
                || ((300..400).contains(&status) && redirect_ok)
                || status == 401
                || status == 404
                || challenge;
            result.message = match status {
                200..=299 => "连接正常",
                401 | 404 => "服务响应正常",
                300..=399 if redirect_ok => "服务要求重定向",
                300..=399 => "受到安全拦截或限制",
                403 if challenge => "服务可达，需浏览器验证",
                403 => "受到安全拦截或限制",
                _ => "服务响应异常",
            }
            .into();
        }
        Err(error) => {
            // send() 返回 Err 表示尚未收到任何 HTTP 响应头（连接超时、代理建连中断或对端建连前重置 EOF），
            // 仅对这类响应前传输层瞬态故障启用受限单次重试。
            retryable_transport = error.is_timeout() || error.is_connect() || error.is_request();
            result.message = if error.is_timeout() {
                "请求超时"
            } else if error.is_connect() {
                "连接失败或代理阻断"
            } else {
                "网络连接失败"
            }
            .into();
        }
    }
    result.latency_ms = Some(started.elapsed().as_millis() as u64);
    (result, retryable_transport)
}

async fn diagnose(
    client: reqwest::Client,
    domain: String,
    url: String,
    stagger: Duration,
    proxy_source: Option<String>,
    proxy_endpoint: Option<String>,
) -> DomainCheckResult {
    if !stagger.is_zero() {
        tokio::time::sleep(stagger).await;
    }
    let overall_started = Instant::now();
    let (first, retryable) = diagnose_once(
        &client,
        &domain,
        &url,
        PROBE_REQUEST_TIMEOUT,
        proxy_source.as_deref(),
        proxy_endpoint.as_deref(),
    )
    .await;
    if first.ok || !retryable || overall_started.elapsed() > PROBE_RETRY_ELAPSED_CAP {
        return first;
    }
    tokio::time::sleep(PROBE_RETRY_BACKOFF).await;
    let (second, _) = diagnose_once(
        &client,
        &domain,
        &url,
        PROBE_RETRY_REQUEST_TIMEOUT,
        proxy_source.as_deref(),
        proxy_endpoint.as_deref(),
    )
    .await;
    second
}

fn build_failed_results(
    targets: &[(&str, &str)],
    latency_ms: Option<u64>,
    message: &str,
    route: &DiagnosticProxyRoute,
) -> Vec<DomainCheckResult> {
    let source = Some(route.source.as_str().to_string());
    targets
        .iter()
        .map(|(domain, _)| DomainCheckResult {
            domain: domain.to_string(),
            ok: false,
            status_code: None,
            latency_ms,
            ip: None,
            message: message.into(),
            proxy_source: source.clone(),
            proxy_endpoint: route.endpoint_display.clone(),
        })
        .collect()
}

#[cfg(test)]
pub(crate) async fn diagnose_urls(targets: &[(&str, &str)]) -> Vec<DomainCheckResult> {
    diagnose_urls_with_proxy(targets, "").await
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) async fn diagnose_urls_with_proxy(
    targets: &[(&str, &str)],
    proxy: &str,
) -> Vec<DomainCheckResult> {
    let trimmed = proxy.trim();
    let route = if trimmed.is_empty() {
        DiagnosticProxyRoute {
            proxy: String::new(),
            source: DiagnosticProxySource::Direct,
            endpoint_display: None,
        }
    } else {
        DiagnosticProxyRoute {
            proxy: trimmed.to_string(),
            source: DiagnosticProxySource::Browser,
            endpoint_display: format_safe_proxy_endpoint(trimmed),
        }
    };
    diagnose_urls_with_route(targets, &route).await
}

pub(crate) async fn diagnose_urls_with_route(
    targets: &[(&str, &str)],
    route: &DiagnosticProxyRoute,
) -> Vec<DomainCheckResult> {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .retry(reqwest::retry::never())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(PROBE_CONNECT_TIMEOUT)
        .timeout(PROBE_REQUEST_TIMEOUT);
    let trimmed = crate::browser::config::normalize_reqwest_proxy(&route.proxy);
    let using_proxy = !trimmed.is_empty();
    if using_proxy {
        // 非空代理必须 fail-closed：非法代理串绝不静默退回直连。
        let Ok(p) = reqwest::Proxy::all(&trimmed) else {
            return build_failed_results(targets, Some(0), "连接失败或代理阻断", route);
        };
        let preflight_started = Instant::now();
        if !preflight_loopback_proxy_reachable(&trimmed).await {
            return build_failed_results(
                targets,
                Some(preflight_started.elapsed().as_millis() as u64),
                "连接失败或代理阻断",
                route,
            );
        }
        builder = builder.proxy(p);
    }
    let client = match builder.build() {
        Ok(client) => client,
        Err(_) => return build_failed_results(targets, None, "无法创建网络客户端", route),
    };
    // 固定探针并发执行；通过显式代理时做轻量错峰（120ms/槽），减轻双跳住宅节点瞬间并发建连排队。
    let source = Some(route.source.as_str().to_string());
    let endpoint = route.endpoint_display.clone();
    let stagger_unit = if using_proxy && targets.len() > 1 {
        PROBE_PROXY_STAGGER
    } else {
        Duration::ZERO
    };
    let tasks: Vec<_> = targets
        .iter()
        .enumerate()
        .map(|(index, (domain, url))| {
            tauri::async_runtime::spawn(diagnose(
                client.clone(),
                domain.to_string(),
                url.to_string(),
                stagger_unit.saturating_mul(index as u32),
                source.clone(),
                endpoint.clone(),
            ))
        })
        .collect();
    let mut results = Vec::new();
    for ((domain, _), task) in targets.iter().zip(tasks) {
        results.push(task.await.unwrap_or_else(|_| DomainCheckResult {
            domain: domain.to_string(),
            ok: false,
            status_code: None,
            latency_ms: None,
            ip: None,
            message: "网络连接失败".into(),
            proxy_source: source.clone(),
            proxy_endpoint: endpoint.clone(),
        }));
    }
    results
}

#[tauri::command]
pub async fn network_diagnose_domains(
    app: tauri::AppHandle,
) -> Result<Vec<DomainCheckResult>, String> {
    let route = tauri::async_runtime::spawn_blocking(move || resolve_diagnostic_proxy_route(&app))
        .await
        .unwrap_or(DiagnosticProxyRoute {
            proxy: String::new(),
            source: DiagnosticProxySource::Direct,
            endpoint_display: None,
        });
    Ok(diagnose_urls_with_route(&CLAUDE_TARGETS, &route).await)
}

// downloads.claude.ai 是不允许列目录的对象存储，根路径恒为 403；探测官方安装器实际读取的公开版本号。
const CLAUDE_TARGETS: [(&str, &str); 4] = [
    ("claude.ai", "https://claude.ai/"),
    ("api.anthropic.com", "https://api.anthropic.com/"),
    ("platform.claude.com", "https://platform.claude.com/"),
    (
        "downloads.claude.ai",
        "https://downloads.claude.ai/claude-code-releases/latest",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    #[test]
    fn network_page_only_registers_read_only_diagnostics() {
        let main = include_str!("main.rs");
        assert!(main.contains("network_links::network_diagnose_domains"));
        assert!(!main.contains("network_links::network_open_resource"));
    }

    #[test]
    fn fixed_claude_targets_avoid_unlisted_bucket_root() {
        let domains: Vec<_> = CLAUDE_TARGETS.iter().map(|(domain, _)| *domain).collect();
        assert_eq!(
            domains,
            [
                "claude.ai",
                "api.anthropic.com",
                "platform.claude.com",
                "downloads.claude.ai"
            ]
        );
        for (domain, url) in CLAUDE_TARGETS {
            let parsed = reqwest::Url::parse(url).unwrap();
            assert_eq!(parsed.scheme(), "https");
            assert_eq!(parsed.host_str(), Some(domain));
        }
        assert_eq!(
            CLAUDE_TARGETS[3].1,
            "https://downloads.claude.ai/claude-code-releases/latest"
        );
    }

    #[test]
    fn release_version_requires_three_numeric_components() {
        for version in [b"2.1.300".as_slice(), b"0.0.1\n", b" 2.1.300\r\n"] {
            assert!(valid_release_version(version));
        }
        for version in [
            b"".as_slice(),
            b" \r\n",
            b"2.1",
            b"2.1.300.1",
            b"v2.1.300",
            b"2.01.300",
            b"2.1.-1",
            b"2.1.300-beta",
            b"<html>2.1.300</html>",
            b"2.1.300\0",
            b"2.1.\xff",
        ] {
            assert!(!valid_release_version(version));
        }
    }

    #[test]
    fn redirects_only_accept_official_https_without_credentials() {
        for location in [
            "/login",
            "login?next=home",
            "https://platform.claude.com/",
            "//claude.ai/login",
            "https://api.anthropic.com/",
        ] {
            assert!(
                valid_redirect_location("https://claude.ai/", Some(location)),
                "{location}"
            );
        }
        for location in [
            "",
            " ",
            "http://claude.ai/",
            "https://claude.ai:444/",
            "https://user:password@claude.ai/",
            "https://captive.example.invalid/",
            "https://claude.ai.example.invalid/",
            "https://notclaude.ai/",
            "javascript:alert(1)",
        ] {
            assert!(
                !valid_redirect_location("https://claude.ai/", Some(location)),
                "{location}"
            );
        }
        assert!(!valid_redirect_location("https://claude.ai/", None));
    }

    #[test]
    fn downloads_require_complete_bounded_http_200_version_metadata() {
        let response = |status: &str, body: &[u8]| {
            let mut bytes = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            bytes.extend_from_slice(body);
            bytes
        };
        let cases = [
            (response("200 OK", b"2.1.300\n"), true, "下载版本信息已验证"),
            (response("200 OK", b""), false, "下载版本信息无效"),
            (
                response("200 OK", b"<html>OK</html>"),
                false,
                "下载版本信息无效",
            ),
            (
                response("200 OK", b"2.1.300\xff"),
                false,
                "下载版本信息无效",
            ),
            (
                response("200 OK", &[b'1'; RELEASE_VERSION_LIMIT + 1]),
                false,
                "下载版本信息过大",
            ),
            (
                response(
                    "302 Found\r\nLocation: http://127.0.0.1:1/never-follow",
                    b"2.1.300",
                ),
                false,
                "下载版本信息响应异常",
            ),
            (
                response("401 Unauthorized", b"2.1.300"),
                false,
                "下载版本信息响应异常",
            ),
            (
                response("403 Forbidden\r\ncf-mitigated: challenge", b"2.1.300"),
                false,
                "下载版本信息响应异常",
            ),
            (
                response("404 Not Found", b"2.1.300"),
                false,
                "下载版本信息响应异常",
            ),
            (
                response("206 Partial Content", b"2.1.300"),
                false,
                "下载版本信息响应异常",
            ),
            (
                response("500 Internal Server Error", b"2.1.300"),
                false,
                "下载版本信息响应异常",
            ),
            // 没有 Content-Length 时仍按实际收到的块限制；正文截断不能只凭已到达的数字报告成功。
            (
                [
                    b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".as_slice(),
                    &[b'1'; RELEASE_VERSION_LIMIT + 1],
                ]
                .concat(),
                false,
                "下载版本信息过大",
            ),
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nConnection: close\r\n\r\n2.1.300"
                    .to_vec(),
                false,
                "下载版本信息读取失败",
            ),
        ];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected: Vec<_> = cases
            .iter()
            .map(|(_, ok, message)| (*ok, *message))
            .collect();
        let server = std::thread::spawn(move || {
            for (response, _, _) in cases {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    request.push_str(&line);
                    if line == "\r\n" {
                        break;
                    }
                }
                let lower = request.to_ascii_lowercase();
                assert!(!lower.contains("authorization:") && !lower.contains("cookie:"));
                stream.write_all(&response).unwrap();
            }
        });
        let url = format!("http://{address}/claude-code-releases/latest");
        // 顺序请求让每个畸形响应对应固定断言；全部流量限制在临时回环服务。
        for (ok, message) in expected {
            let results =
                tauri::async_runtime::block_on(diagnose_urls(&[("downloads.claude.ai", &url)]));
            assert_eq!(results[0].ok, ok);
            assert_eq!(results[0].message, message);
            assert_eq!(results[0].ip.as_deref(), Some("127.0.0.1"));
        }
        server.join().unwrap();
    }

    #[test]
    fn domain_diagnostics_handles_mock_endpoints() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0
                        || line == "\r\n"
                        || line == "\n"
                    {
                        break;
                    }
                }
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                );
            }
        });
        let target = format!("http://{address}/");
        let results = tauri::async_runtime::block_on(diagnose_urls(&[("127.0.0.1", &target)]));
        assert_eq!(results.len(), 1);
        assert!(results[0].ok);
        assert_eq!(results[0].status_code, Some(200));
        assert_eq!(results[0].message, "连接正常");
    }

    #[test]
    fn probes_never_send_credentials_or_follow_redirects() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..5 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    request.push_str(&line);
                    if line == "\r\n" {
                        break;
                    }
                }
                let lower = request.to_lowercase();
                assert!(!lower.contains("authorization:"));
                assert!(!lower.contains("cookie:"));
                let status = if request.starts_with("GET /blocked ") {
                    "403 Forbidden"
                } else if request.starts_with("GET /challenge ") {
                    "403 Forbidden\r\ncf-mitigated: challenge"
                } else if request.starts_with("GET /redirect ") {
                    "302 Found"
                } else if request.starts_with("GET /portal ") {
                    "302 Found\r\nLocation: https://captive.example.invalid/"
                } else {
                    "401 Unauthorized"
                };
                let location = if request.starts_with("GET /portal ") {
                    ""
                } else {
                    "Location: https://claude.ai/login\r\n"
                };
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{location}Content-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
        });
        let urls = [
            format!("http://{address}/auth"),
            format!("http://{address}/blocked"),
            format!("http://{address}/redirect"),
            format!("http://{address}/challenge"),
            format!("http://{address}/portal"),
        ];
        let results = tauri::async_runtime::block_on(diagnose_urls(&[
            ("auth", &urls[0]),
            ("blocked", &urls[1]),
            ("redirect", &urls[2]),
            ("challenge", &urls[3]),
            ("portal", &urls[4]),
        ]));
        server.join().unwrap();
        assert!(results[0].ok);
        assert!(!results[1].ok);
        assert_eq!(results[2].status_code, Some(302));
        assert_eq!(results[2].message, "服务要求重定向");
        assert!(results[3].ok);
        assert_eq!(results[3].status_code, Some(403));
        assert_eq!(results[3].message, "服务可达，需浏览器验证");
        assert_eq!(results[1].message, "受到安全拦截或限制");
        assert!(!results[4].ok);
        assert_eq!(results[4].message, "受到安全拦截或限制");
        assert!(results
            .iter()
            .all(|result| result.ip.as_deref() == Some("127.0.0.1")));
    }

    #[test]
    fn proxy_route_prioritizes_active_cli_over_browser_and_system() {
        let cli_wins = select_diagnostic_proxy_route(
            Some("http://127.0.0.1:7899".into()),
            Some("socks5://127.0.0.1:7901".into()),
            Some("http://127.0.0.1:7890".into()),
        );
        assert_eq!(cli_wins.source, DiagnosticProxySource::Cli);
        assert_eq!(cli_wins.proxy, "http://127.0.0.1:7899");
        assert_eq!(cli_wins.endpoint_display.as_deref(), Some("127.0.0.1:7899"));

        let browser_fallback = select_diagnostic_proxy_route(
            Some("   ".into()),
            Some("socks5://127.0.0.1:7901".into()),
            Some("http://127.0.0.1:7890".into()),
        );
        assert_eq!(browser_fallback.source, DiagnosticProxySource::Browser);
        assert_eq!(browser_fallback.proxy, "socks5://127.0.0.1:7901");
        assert_eq!(
            browser_fallback.endpoint_display.as_deref(),
            Some("127.0.0.1:7901")
        );

        let system_fallback = select_diagnostic_proxy_route(
            None,
            None,
            Some("http://user:secret@127.0.0.1:7890/".into()),
        );
        assert_eq!(system_fallback.source, DiagnosticProxySource::System);
        assert_eq!(
            system_fallback.endpoint_display.as_deref(),
            Some("127.0.0.1:7890")
        );

        let direct = select_diagnostic_proxy_route(None, Some("".into()), None);
        assert_eq!(direct.source, DiagnosticProxySource::Direct);
        assert!(direct.proxy.is_empty());
        assert_eq!(direct.endpoint_display, None);
    }

    #[test]
    fn safe_proxy_endpoint_strips_credentials_and_formats_ipv6() {
        assert_eq!(
            format_safe_proxy_endpoint("http://alice:hunter2@127.0.0.1:7899/?token=abc"),
            Some("127.0.0.1:7899".into())
        );
        assert_eq!(
            format_safe_proxy_endpoint("socks5://[::1]:7901"),
            Some("[::1]:7901".into())
        );
        assert_eq!(format_safe_proxy_endpoint("not-a-proxy"), None);
        assert_eq!(format_safe_proxy_endpoint(""), None);
    }

    #[test]
    fn timeout_budgets_accommodate_two_hop_residential_handshakes() {
        assert!(PROBE_CONNECT_TIMEOUT >= Duration::from_secs(10));
        assert!(PROBE_REQUEST_TIMEOUT > PROBE_CONNECT_TIMEOUT);
        assert!(PROBE_RETRY_REQUEST_TIMEOUT >= Duration::from_secs(8));
    }

    #[test]
    fn invalid_non_empty_proxy_fails_closed_without_direct_leak() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let target = format!("http://{address}/");
        let route = DiagnosticProxyRoute {
            proxy: "not a valid proxy://url".into(),
            source: DiagnosticProxySource::Cli,
            endpoint_display: None,
        };
        let results = tauri::async_runtime::block_on(diagnose_urls_with_route(
            &[("claude.ai", &target)],
            &route,
        ));
        assert_eq!(results.len(), 1);
        assert!(!results[0].ok);
        assert_eq!(results[0].message, "连接失败或代理阻断");
        assert_eq!(results[0].proxy_source.as_deref(), Some("cli"));
        assert_eq!(results[0].ip, None);
    }

    #[test]
    fn unreachable_loopback_proxy_fails_fast_with_route_metadata() {
        let probe_port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let route = select_diagnostic_proxy_route(
            Some(format!("http://127.0.0.1:{probe_port}")),
            None,
            None,
        );
        let started = Instant::now();
        let results = tauri::async_runtime::block_on(diagnose_urls_with_route(
            &[("claude.ai", "https://claude.ai/")],
            &route,
        ));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "unreachable loopback proxy should fail fast, took {:?}",
            started.elapsed()
        );
        assert_eq!(results.len(), 1);
        assert!(!results[0].ok);
        assert_eq!(results[0].message, "连接失败或代理阻断");
        assert_eq!(results[0].proxy_source.as_deref(), Some("cli"));
        assert_eq!(
            results[0].proxy_endpoint.as_deref(),
            Some(format!("127.0.0.1:{probe_port}").as_str())
        );
    }

    #[test]
    fn transient_pre_response_drop_retries_once_and_recovers() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let attempts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let attempts_server = std::sync::Arc::clone(&attempts);
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut handled = 0usize;
            while handled < 2 && Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let idx = handled;
                        handled += 1;
                        attempts_server.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        if idx == 0 {
                            // Simulate proxy/upstream abort before any HTTP response headers arrive.
                            drop(stream);
                            continue;
                        }
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        loop {
                            line.clear();
                            if reader.read_line(&mut line).unwrap_or(0) == 0
                                || line == "\r\n"
                                || line == "\n"
                            {
                                break;
                            }
                        }
                        stream
                            .write_all(
                                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                            )
                            .unwrap();
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        let target = format!("http://{address}/");
        let results =
            tauri::async_runtime::block_on(diagnose_urls(&[("api.anthropic.com", &target)]));
        server.join().unwrap();
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(results[0].ok);
        assert_eq!(results[0].status_code, Some(200));
        assert_eq!(results[0].message, "连接正常");
        assert_eq!(results[0].proxy_source.as_deref(), Some("direct"));
    }

    #[test]
    fn http_error_response_does_not_retry() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let attempts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let attempts_server = std::sync::Arc::clone(&attempts);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done_server = std::sync::Arc::clone(&done);
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !done_server.load(std::sync::atomic::Ordering::SeqCst)
                && Instant::now() < deadline
            {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        attempts_server.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        loop {
                            line.clear();
                            if reader.read_line(&mut line).unwrap_or(0) == 0
                                || line == "\r\n"
                                || line == "\n"
                            {
                                break;
                            }
                        }
                        let _ = stream.write_all(
                            b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        let target = format!("http://{address}/");
        let results =
            tauri::async_runtime::block_on(diagnose_urls(&[("api.anthropic.com", &target)]));
        done.store(true, std::sync::atomic::Ordering::SeqCst);
        server.join().unwrap();
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(!results[0].ok);
        assert_eq!(results[0].status_code, Some(503));
        assert_eq!(results[0].message, "服务响应异常");
    }
}
