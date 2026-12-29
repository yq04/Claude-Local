// [INPUT]: 原生机器快照、独立浏览器配置、LaunchPurpose/LaunchOptions 与实际引擎版本。
// [OUTPUT]: 含有效国家的机器快照、Windows NT 版本至标准三段式 UA-CH `UniversalApiContract` 映射（`windows_ua_platform_version`）、Windows 官方 Chrome 148 Stable 构建号映射（`effective_brand_version`）、持久化非零种子补全、向后兼容保留的可选 `acknowledged_purity_ip` 反序列化字段（新流程不再依赖其放行纯净度熔断）、默认真实设备指纹兼容（`native_graphics: true`，`--disable-spoofing=font,audio,gpu,canvas,clientrects` 避免反爬测谎陷阱；显式关闭时保留 `GPU/Audio/Font` 兼容并按槽位种子隔离 `Canvas/ClientRects`）、移除无效 `--fingerprint-screen-*` 死开关与 `--test-type`、按显式代理/TUN 分域的 Chromium 148 启动参数与 `effective_network_flags` 快照源、磁盘 `quota-bridge` 确定性短 SHA-256 修订摘要（`current_quota_bridge_revision`）、适配双跳代理握手的出口国家门禁（连接 `3000ms` / 单源 `4000ms` / 总预算 `6500ms`，受限主机强绑定代理 fail-closed）及阻塞探针桥接。
// [POS]: 浏览器配置真相源；路径来自宿主，输入不能变成额外命令参数。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
#[cfg(target_os = "linux")]
use crate::linux::*;
use crate::native::decode;
#[cfg(target_os = "windows")]
use crate::windows::*;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::ffi::c_char;
use std::path::Path;
#[cfg(target_os = "macos")]
extern "C" {
    fn rf_browser_machine() -> *mut c_char;
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Machine {
    pub platform: String,
    pub version: String,
    pub cores: u32,
    pub timezone: String,
    pub languages: Vec<String>,
    pub locale: String,
    #[serde(default)]
    pub locale_country: String,
    pub location_enabled: Option<bool>,
    pub timezones: Vec<String>,
    #[serde(skip_serializing)]
    pub system_proxy: String,
}
pub fn machine() -> Result<Machine, String> {
    let mut machine: Machine = decode(unsafe { rf_browser_machine() })?;
    if machine.locale_country.is_empty() {
        machine.locale_country =
            crate::regions::locale_country(&machine.locale).unwrap_or_default();
    }
    Ok(machine)
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub seed: u32,
    pub proxy: String,
    pub follow_machine: bool,
    pub language: String,
    pub timezone: String,
    pub native_graphics: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acknowledged_purity_ip: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 0,
            proxy: String::new(),
            follow_machine: true,
            language: "en-US".into(),
            timezone: "America/New_York".into(),
            native_graphics: true,
            acknowledged_purity_ip: None,
        }
    }
}

pub fn normalize_acknowledged_purity_ip(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed = trimmed
        .parse::<std::net::IpAddr>()
        .map_err(|_| "已放行的出口 IP 格式无效。".to_string())?;
    Ok(Some(parsed.to_string()))
}

pub fn ip_matches_acknowledged(acknowledged: Option<&str>, observed_ip: &str) -> bool {
    let Some(ack) = acknowledged
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<std::net::IpAddr>().ok())
    else {
        return false;
    };
    observed_ip
        .trim()
        .parse::<std::net::IpAddr>()
        .is_ok_and(|obs| obs == ack)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchPurpose {
    BrowseClaudeAi,
    QuotaSync,
    OAuth,
    Verification,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchOptions {
    pub purpose: LaunchPurpose,
    pub enable_quota_bridge: bool,
}

impl LaunchOptions {
    pub const fn legacy_default() -> Self {
        Self {
            purpose: LaunchPurpose::QuotaSync,
            enable_quota_bridge: true,
        }
    }

    pub const fn for_purpose(purpose: LaunchPurpose) -> Self {
        Self {
            purpose,
            enable_quota_bridge: matches!(purpose, LaunchPurpose::QuotaSync),
        }
    }
}

pub(crate) fn random_seed() -> Result<u32, String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let rng = SystemRandom::new();
    for _ in 0..8 {
        let mut bytes = [0u8; 4];
        rng.fill(&mut bytes).map_err(|_| "无法生成指纹种子。")?;
        let value = u32::from_le_bytes(bytes);
        if value > 0 {
            return Ok(value);
        }
    }
    Ok(crate::identities::browser_link::seed("legacy", 0).max(1))
}

pub(crate) fn ensure_persisted_seed(
    scope: &Path,
    db_seed: Option<u32>,
    config: &mut Config,
) -> Result<(), String> {
    if config.seed > 0 {
        return Ok(());
    }
    config.seed = match db_seed.filter(|&s| s > 0) {
        Some(seed) => seed,
        None => random_seed()?,
    };
    save(scope, config)
}

/// Maps a Windows NT kernel version string (`10.0.<build>[.<rev>]` or `10.0`)
/// to Chromium's official 3-part `Windows.Foundation.UniversalApiContract`
/// `Sec-CH-UA-Platform-Version` string (`embedder_support/user_agent_utils.cc`).
pub(crate) fn windows_ua_platform_version(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if !(2..=4).contains(&parts.len()) {
        return None;
    }
    let major: u32 = parts[0].parse().ok()?;
    let minor: u32 = parts[1].parse().ok()?;
    if parts.len() == 2 {
        return (major >= 10 && minor == 0).then_some("10.0.0");
    }
    let build: u32 = parts[2].parse().ok()?;
    if parts.len() == 4 && parts[3].parse::<u32>().is_err() {
        return None;
    }
    if parts.len() == 3 && minor == 0 && build == 0 {
        return match major {
            19 => Some("19.0.0"),
            15 => Some("15.0.0"),
            14 => Some("14.0.0"),
            13 => Some("13.0.0"),
            10 => Some("10.0.0"),
            8 => Some("8.0.0"),
            7 => Some("7.0.0"),
            6 => Some("6.0.0"),
            5 => Some("5.0.0"),
            4 => Some("4.0.0"),
            3 => Some("3.0.0"),
            2 => Some("2.0.0"),
            1 => Some("1.0.0"),
            _ => None,
        };
    }
    if major < 10 || minor != 0 {
        return None;
    }
    Some(if build >= 26100 {
        "19.0.0"
    } else if build >= 22621 {
        "15.0.0"
    } else if build >= 22000 {
        "13.0.0"
    } else if build >= 19041 {
        "10.0.0"
    } else if build >= 18362 {
        "8.0.0"
    } else if build >= 17763 {
        "7.0.0"
    } else if build >= 17134 {
        "6.0.0"
    } else if build >= 16299 {
        "5.0.0"
    } else if build >= 15063 {
        "4.0.0"
    } else if build >= 14393 {
        "3.0.0"
    } else if build >= 10586 {
        "2.0.0"
    } else {
        "1.0.0"
    })
}

pub(crate) fn ua_platform_version_for_machine(machine: &Machine) -> String {
    if machine.platform.eq_ignore_ascii_case("windows") {
        if let Some(mapped) = windows_ua_platform_version(&machine.version) {
            return mapped.to_string();
        }
    }
    machine.version.trim().to_string()
}

pub(crate) fn effective_brand_version(
    config: &Config,
    machine: &Machine,
    engine_version: &str,
) -> String {
    let trimmed = engine_version.trim();
    if machine.platform.eq_ignore_ascii_case("windows") && trimmed == "148.0.7778.215" {
        const WIN_CHROME_148_STABLE: [&str; 4] = [
            "148.0.7778.97",
            "148.0.7778.168",
            "148.0.7778.179",
            "148.0.7778.218",
        ];
        if config.native_graphics || config.seed == 0 {
            return "148.0.7778.218".to_string();
        }
        return WIN_CHROME_148_STABLE[(config.seed as usize) % WIN_CHROME_148_STABLE.len()]
            .to_string();
    }
    trimmed.to_string()
}
impl Config {
    pub fn region(&self, machine: &Machine) -> Option<&'static crate::regions::Region> {
        if self.follow_machine {
            crate::regions::matching_country(&machine.locale_country, &machine.timezone)
        } else {
            crate::regions::matching(&self.language, &self.timezone)
        }
    }
    pub fn language(&self, machine: &Machine) -> String {
        if self.follow_machine {
            let first = machine
                .languages
                .first()
                .map(String::as_str)
                .unwrap_or("en-US");
            if first == "en" {
                "en-US".into()
            } else {
                first.to_string()
            }
        } else {
            self.language.clone()
        }
    }
    pub fn timezone(&self, machine: &Machine) -> String {
        if self.follow_machine {
            machine.timezone.clone()
        } else {
            self.timezone.clone()
        }
    }
    pub fn validate(&self, machine: &Machine) -> Result<(), String> {
        if self.seed == 0 {
            return Err("指纹种子必须是 1–4294967295 的整数。".into());
        }
        proxy(&self.proxy)?;
        normalize_acknowledged_purity_ip(self.acknowledged_purity_ip.as_deref())?;
        if ![
            "en-US", "en-CA", "en-GB", "en-SG", "en-AU", "en", "zh-Hans", "zh-Hant", "fr", "de",
            "es", "it", "ja", "ko",
        ]
        .contains(&self.language.as_str())
            || !machine.timezones.contains(&self.timezone)
        {
            return Err("语言或时区无效。".into());
        }
        Ok(())
    }
}
pub fn proxy(value: &str) -> Result<Option<reqwest::Url>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let url = reqwest::Url::parse(trimmed).map_err(|_| "代理地址格式无效。")?;
    if !["http", "https", "socks5", "socks5h"].contains(&url.scheme())
        || url.host_str().is_none()
        || url.port_or_known_default().unwrap_or(0) == 0
        || !url_has_explicit_port(trimmed)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !["", "/"].contains(&url.path())
    {
        return Err("填写 http、https 或 socks5 代理主机与端口；带密码代理请交给本机 Clash，不在本软件保存凭据。".into());
    }
    Ok(Some(url))
}
/// Mixed HTTP/SOCKS listeners share an endpoint only for the same credentials.
pub(crate) fn loopback_proxy_group_key(normalized: &str) -> Option<(String, bool)> {
    let url = reqwest::Url::parse(normalized).ok()?;
    let socks = matches!(url.scheme(), "socks5" | "socks5h");
    if !socks && url.scheme() != "http" {
        return None;
    }
    let host = url.host_str()?.trim_matches(['[', ']']);
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
    if !loopback {
        return None;
    }
    let port = url.port_or_known_default()?;
    let mut key = format!("loopback:{port}");
    if !url.username().is_empty() || url.password().is_some() {
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        digest.update(url.username().as_bytes());
        digest.update(&[0]);
        digest.update(url.password().unwrap_or("").as_bytes());
        key.push(':');
        for byte in &digest.finish().as_ref()[..12] {
            use std::fmt::Write as _;
            let _ = write!(&mut key, "{byte:02x}");
        }
    }
    Some((key, socks))
}

// URL 会将 http:80 / https:443 归一化为 port() == None；原始 authority 仍须显式携带数字端口。
fn url_has_explicit_port(value: &str) -> bool {
    let Some((_, rest)) = value.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    let after_host = if let Some(rest) = hostport.strip_prefix('[') {
        match rest.split_once(']') {
            Some((_, after)) => after,
            None => return false,
        }
    } else {
        match hostport.rfind(':') {
            Some(index) => &hostport[index..],
            None => return false,
        }
    };
    let Some(port) = after_host.strip_prefix(':') else {
        return false;
    };
    !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
}
pub fn load(root: &Path) -> Result<Config, String> {
    match std::fs::read(root.join("config.json")) {
        Ok(data) => {
            serde_json::from_slice(&data).map_err(|_| "浏览器配置损坏，未使用默认值覆盖。".into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(_) => Err("无法读取浏览器配置。".into()),
    }
}
pub fn save(root: &Path, config: &Config) -> Result<(), String> {
    super::profile::check_path(root, &root.join("config.json"))?;
    crate::identities::private::directory(root)?;
    crate::identities::private::write(
        &root.join("config.json"),
        &serde_json::to_vec_pretty(config).map_err(|_| "配置编码失败。")?,
    )
}
pub(super) fn accept_languages(language: &str) -> String {
    match language.split_once('-') {
        Some((primary, _)) if !primary.is_empty() && primary != language => {
            format!("{language},{primary}")
        }
        _ => language.to_string(),
    }
}
pub(crate) fn effective_network_flags(config: &Config) -> (&'static str, bool) {
    let allow_ipv6 = std::env::var("CLAUDE_LOCAL_ALLOW_IPV6").ok().as_deref() == Some("1");
    let valid_proxy = proxy(&config.proxy).ok().flatten();
    if valid_proxy.is_some() {
        ("UseDnsHttpsSvcb,DomainReliability", false)
    } else {
        ("UseDnsHttpsSvcb,AsyncDns,DomainReliability", !allow_ipv6)
    }
}

#[cfg(any(test, target_os = "linux"))]
pub fn arguments(
    config: &Config,
    machine: &Machine,
    profile: &Path,
    page: &str,
    version: &str,
) -> Vec<String> {
    arguments_with_options(
        config,
        machine,
        profile,
        page,
        version,
        LaunchOptions::legacy_default(),
    )
}

pub fn arguments_with_options(
    config: &Config,
    machine: &Machine,
    profile: &Path,
    page: &str,
    version: &str,
    options: LaunchOptions,
) -> Vec<String> {
    let language = config.language(machine);
    let valid_proxy = proxy(&config.proxy).ok().flatten();
    let (_, ipv6_probe_false) = effective_network_flags(config);
    let disable_features = if valid_proxy.is_some() {
        "--disable-features=UseDnsHttpsSvcb,DomainReliability"
    } else {
        "--disable-features=UseDnsHttpsSvcb,AsyncDns,DomainReliability"
    };
    let ua_platform_ver = ua_platform_version_for_machine(machine);
    let brand_ver = effective_brand_version(config, machine, version);
    let mut args = vec![
        format!("--user-data-dir={}", profile.display()),
        "--profile-directory=Default".into(),
        format!("--fingerprint={}", config.seed),
        format!("--fingerprint-platform={}", machine.platform),
        format!("--fingerprint-platform-version={ua_platform_ver}"),
        "--fingerprint-brand=Chrome".into(),
        format!("--fingerprint-brand-version={brand_ver}"),
        format!("--fingerprint-hardware-concurrency={}", machine.cores),
        format!("--lang={language}"),
        format!("--accept-lang={}", accept_languages(&language)),
        format!("--timezone={}", config.timezone(machine)),
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".into(),
        "--disable-non-proxied-udp".into(),
        "--enforce-webrtc-ip-permission-check".into(),
        "--disable-quic".into(),
        disable_features.into(),
        "--disable-background-networking".into(),
        "--disable-component-update".into(),
        "--no-pings".into(),
        "--disable-sync".into(),
        "--disable-default-apps".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
    ];
    if ipv6_probe_false {
        args.push("--set-ipv6-probe-false".into());
    }
    if config.native_graphics {
        args.push("--disable-spoofing=font,audio,gpu,canvas,clientrects".into());
    } else {
        // 显式关闭真实设备指纹时，仅按槽位种子差异化 Canvas 与 ClientRects，
        // 保留真实 GPU/Audio/Font 以降低隐式 hCaptcha/Turnstile 着色器与音频指纹冲突。
        // 注：已通过 chrome.dll PE 审计确认 --fingerprint-screen-* 在 Chromium 148 中为零引用死开关，不再传出。
        args.push("--disable-spoofing=gpu,audio,font".into());
    }
    if let Some(url) = valid_proxy {
        args.push(format!(
            "--proxy-server={}",
            normalize_chromium_proxy_arg(&config.proxy)
        ));
        // 不使用 <-loopback>：它会减去隐式回环豁免，不能把带令牌的本地页面交给代理。
        args.push("--proxy-bypass-list=127.0.0.1;localhost;[::1]".into());
        let host = url.host_str().unwrap().trim_matches(['[', ']']);
        let mut excludes = Vec::with_capacity(4);
        excludes.push(format!("EXCLUDE {host}"));
        for loopback in ["127.0.0.1", "localhost", "::1"] {
            if !host.eq_ignore_ascii_case(loopback) {
                excludes.push(format!("EXCLUDE {loopback}"));
            }
        }
        args.push(format!(
            "--host-resolver-rules=MAP * ~NOTFOUND, {}",
            excludes.join(", ")
        ));
    } else if !config.proxy.trim().is_empty() {
        // 非法非空代理：绝不把未验原串拼入命令行，亦不静默退回直连，fail-closed 锁定本地死端口与远程解析阻断。
        args.push("--proxy-server=socks5://127.0.0.1:1".into());
        args.push("--proxy-bypass-list=127.0.0.1;localhost;[::1]".into());
        args.push(
            "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost, EXCLUDE ::1"
                .into(),
        );
    } else {
        args.push("--no-proxy-server".into());
    }
    #[cfg(target_os = "windows")]
    if options.enable_quota_bridge {
        if let Some(extension) = quota_bridge_extension() {
            args.push(format!("--load-extension={}", extension.display()));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = options;
    args.push(page.into());
    args
}

pub(crate) fn strip_prefix_ascii_ci<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    value
        .get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &value[prefix.len()..])
}

pub(crate) fn normalize_chromium_proxy_arg(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        let lower_scheme = scheme.to_ascii_lowercase();
        let chromium_scheme = if lower_scheme == "socks5h" {
            "socks5"
        } else {
            lower_scheme.as_str()
        };
        let clean_rest = rest.trim().trim_end_matches('/');
        format!("{chromium_scheme}://{clean_rest}")
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn normalize_reqwest_proxy(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = strip_prefix_ascii_ci(trimmed, "socks5://") {
        format!("socks5h://{rest}")
    } else if let Some(rest) = strip_prefix_ascii_ci(trimmed, "socks4://") {
        format!("socks4a://{rest}")
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn preflight_loopback_proxy_with_flag(
    raw: &str,
    force_check: bool,
) -> Result<(), String> {
    if !force_check
        && (cfg!(test)
            || std::env::var("CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT")
                .ok()
                .as_deref()
                == Some("1"))
    {
        return Ok(());
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let Some(url) = proxy(trimmed)? else {
        return Ok(());
    };
    let host = url.host_str().unwrap_or("").trim_matches(['[', ']']);
    let Some(port) = url.port_or_known_default() else {
        return Ok(());
    };
    let timeout = std::time::Duration::from_millis(300);
    let reachable = if host == "127.0.0.1" {
        std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            timeout,
        )
        .is_ok()
    } else if host == "::1" {
        std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port)),
            timeout,
        )
        .is_ok()
    } else if host.eq_ignore_ascii_case("localhost") {
        std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            std::time::Duration::from_millis(200),
        )
        .is_ok()
            || std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port)),
                std::time::Duration::from_millis(150),
            )
            .is_ok()
    } else {
        return Ok(());
    };
    if reachable {
        Ok(())
    } else {
        Err(format!("本机代理端口不可达 ({host}:{port})，请确认 Clash / Mihomo 已启动。"))
    }
}

pub(crate) fn preflight_loopback_proxy(raw: &str) -> Result<(), String> {
    preflight_loopback_proxy_with_flag(raw, false)
}

const EXIT_TRACE_URLS: [&str; 2] = [
    "https://1.1.1.1/cdn-cgi/trace",
    "https://www.cloudflare.com/cdn-cgi/trace",
];
const EXIT_COUNTRY_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(60);
const EXIT_CLIENT_POOL_TTL: std::time::Duration = std::time::Duration::from_secs(600);
const EXIT_CLIENT_POOL_MAX: usize = 16;
// 双跳住宅代理冷建连（TCP + SOCKS5 + TLS）实测约 1.3–1.9s，需留足握手与首源/备援余量，
// 避免在受限宿主机上 100% 误拦截启动或在非受限宿主机每次冷启白耗双重超时。
const EXIT_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(3000);
const EXIT_URL_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(4000);
const EXIT_TOTAL_BUDGET: std::time::Duration = std::time::Duration::from_millis(6500);

static EXIT_COUNTRY_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, String)>>,
> = std::sync::OnceLock::new();

static EXIT_CLIENT_POOL: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, reqwest::Client)>>,
> = std::sync::OnceLock::new();

static EXIT_PROBE_RUNTIME: std::sync::OnceLock<Option<tokio::runtime::Runtime>> =
    std::sync::OnceLock::new();

fn shared_exit_runtime() -> Option<&'static tokio::runtime::Runtime> {
    EXIT_PROBE_RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .max_blocking_threads(2)
                .thread_name("exit-probe-rt")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
}

pub(crate) fn invalidate_exit_country_cache(proxy_raw: Option<&str>) {
    let Some(cache) = EXIT_COUNTRY_CACHE.get() else {
        return;
    };
    let Ok(mut guard) = cache.lock() else {
        return;
    };
    match proxy_raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let normalized = normalize_reqwest_proxy(raw);
            let prefix = format!("{normalized}|");
            guard.retain(|key, _| key != &normalized && !key.starts_with(&prefix));
        }
        None => guard.clear(),
    }
}

fn pooled_exit_client(normalized_proxy: &str) -> Option<reqwest::Client> {
    let pool = EXIT_CLIENT_POOL
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(mut guard) = pool.lock() {
        if let Some((created_at, client)) = guard.get(normalized_proxy) {
            if created_at.elapsed() < EXIT_CLIENT_POOL_TTL {
                return Some(client.clone());
            }
            guard.remove(normalized_proxy);
        }
    }
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(EXIT_CONNECT_TIMEOUT)
        .timeout(EXIT_URL_TIMEOUT)
        .user_agent("Claude-Local-ExitGuard/1.0");
    if !normalized_proxy.is_empty() {
        let req_proxy = reqwest::Proxy::all(normalized_proxy).ok()?;
        builder = builder.proxy(req_proxy);
    }
    let client = builder.build().ok()?;
    if let Ok(mut guard) = pool.lock() {
        guard.retain(|_, (at, _)| at.elapsed() < EXIT_CLIENT_POOL_TTL);
        if guard.len() >= EXIT_CLIENT_POOL_MAX {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(
            normalized_proxy.to_string(),
            (std::time::Instant::now(), client.clone()),
        );
    }
    Some(client)
}

pub(crate) fn machine_is_restricted_region(machine: &Machine) -> bool {
    if crate::regions::is_unsupported_exit_country(&machine.locale_country) {
        return true;
    }
    if crate::regions::locale_country(&machine.locale)
        .is_some_and(|cc| crate::regions::is_unsupported_exit_country(&cc))
    {
        return true;
    }
    if crate::regions::timezone_country(&machine.timezone)
        .is_some_and(crate::regions::is_unsupported_exit_country)
    {
        return true;
    }
    machine.languages.iter().take(2).any(|lang| {
        let low = lang.trim().to_ascii_lowercase();
        low.starts_with("zh-cn")
            || low.starts_with("zh_cn")
            || low.starts_with("zh-hk")
            || low.starts_with("zh_hk")
            || low.starts_with("zh-mo")
            || low.starts_with("zh_mo")
            || low.starts_with("ru-ru")
            || low.starts_with("ru_ru")
    })
}

pub(super) fn parse_trace_loc(body: &str) -> Option<String> {
    for line in body.lines().take(64) {
        if let Some((k, v)) = line.trim().split_once('=') {
            if k == "loc" {
                let cc = v.trim();
                if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_alphabetic()) {
                    return Some(cc.to_ascii_uppercase());
                }
            }
        }
    }
    None
}

async fn probe_proxy_exit_country_async(
    client: reqwest::Client,
    urls_owned: Vec<String>,
) -> Option<String> {
    let total_deadline = tokio::time::Instant::now() + EXIT_TOTAL_BUDGET;
    for url in &urls_owned {
        let remaining_total = total_deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining_total.is_zero() {
            break;
        }
        let url_budget = remaining_total.min(EXIT_URL_TIMEOUT);
        let url_deadline = tokio::time::Instant::now() + url_budget;
        let Ok(Ok(resp)) = tokio::time::timeout(url_budget, client.get(url).send()).await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let rem_body = url_deadline.saturating_duration_since(tokio::time::Instant::now());
        if rem_body.is_zero() {
            continue;
        }
        let Ok(Ok(bytes)) = tokio::time::timeout(rem_body, resp.bytes()).await else {
            continue;
        };
        if bytes.len() > 8192 {
            continue;
        }
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if let Some(loc) = parse_trace_loc(text) {
                return Some(loc);
            }
        }
    }
    None
}

pub(crate) fn block_on_exit_probe<F, T>(fut: F) -> Option<T>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
            return Some(tokio::task::block_in_place(|| handle.block_on(fut)));
        }
        return std::thread::spawn(move || shared_exit_runtime().map(|rt| rt.block_on(fut)))
            .join()
            .ok()
            .flatten();
    }
    shared_exit_runtime().map(|rt| rt.block_on(fut))
}

pub(crate) fn probe_proxy_exit_country_blocking(normalized_proxy: &str, urls: &[&str]) -> Option<String> {
    let client = pooled_exit_client(normalized_proxy)?;
    let urls_owned: Vec<String> = urls.iter().map(|u| (*u).to_string()).collect();
    let fut = probe_proxy_exit_country_async(client, urls_owned);
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
            return tokio::task::block_in_place(|| handle.block_on(fut));
        }
        return std::thread::spawn(move || shared_exit_runtime()?.block_on(fut))
            .join()
            .ok()
            .flatten();
    }
    shared_exit_runtime()?.block_on(fut)
}

pub(crate) fn evaluate_browser_launch_policy_with_urls(
    config: &Config,
    machine: &Machine,
    check_upstream_exit: bool,
    allow_direct: bool,
    trace_urls: &[&str],
) -> Result<(), String> {
    evaluate_browser_launch_policy_inner(
        config,
        machine,
        check_upstream_exit,
        allow_direct,
        trace_urls,
        None,
    )
}

pub(crate) fn evaluate_browser_launch_policy_inner(
    config: &Config,
    machine: &Machine,
    check_upstream_exit: bool,
    allow_direct: bool,
    trace_urls: &[&str],
    tun_active_override: Option<bool>,
) -> Result<(), String> {
    let trimmed = config.proxy.trim();
    let mut tun_down_on_empty_proxy = false;
    if trimmed.is_empty() {
        if machine_is_restricted_region(machine) && !allow_direct {
            return Err("browser.error.proxyRequiredOnRestrictedHost".into());
        }
        if !check_upstream_exit || allow_direct || trace_urls.is_empty() {
            return Ok(());
        }
        let tun_active = tun_active_override
            .unwrap_or_else(|| crate::risk_check::system_tun_and_dns_status().0);
        if !tun_active {
            tun_down_on_empty_proxy = true;
        }
    }
    if !check_upstream_exit || trace_urls.is_empty() {
        return Ok(());
    }
    let normalized = normalize_reqwest_proxy(trimmed);
    let cache_key = format!("{normalized}|{}", trace_urls.join(","));
    let cache = EXIT_COUNTRY_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if !tun_down_on_empty_proxy {
        if let Ok(mut guard) = cache.lock() {
            if let Some((at, cc)) = guard.get(&cache_key) {
                if at.elapsed() < EXIT_COUNTRY_CACHE_TTL {
                    if crate::regions::is_unsupported_exit_country(cc) {
                        guard.remove(&cache_key);
                        return Err("browser.error.unsupportedExitCountry".into());
                    }
                    return Ok(());
                }
                guard.remove(&cache_key);
            }
        }
    }
    match probe_proxy_exit_country_blocking(&normalized, trace_urls) {
        Some(loc) => {
            if crate::regions::is_unsupported_exit_country(&loc) {
                if let Ok(mut guard) = cache.lock() {
                    guard.remove(&cache_key);
                }
                return Err("browser.error.unsupportedExitCountry".into());
            }
            if let Ok(mut guard) = cache.lock() {
                if guard.len() >= 64 {
                    guard.retain(|_, (at, _)| at.elapsed() < EXIT_COUNTRY_CACHE_TTL);
                }
                guard.insert(cache_key, (std::time::Instant::now(), loc));
            }
        }
        None => {
            if !allow_direct && (machine_is_restricted_region(machine) || tun_down_on_empty_proxy) {
                if let Ok(mut guard) = cache.lock() {
                    guard.remove(&cache_key);
                }
                return Err(if tun_down_on_empty_proxy {
                    "伴生浏览器已拦截启动：当前未配置显式代理且未检测到活跃 TUN 通道，同时无法验证出口国家，请开启 TUN 或配置显式代理。"
                } else {
                    "伴生浏览器已拦截启动：无法通过当前代理验证出口国家，请检查代理节点连通性。"
                }
                .into());
            }
        }
    }
    Ok(())
}

pub(crate) fn preflight_browser_launch_policy(
    config: &Config,
    machine: &Machine,
    check_upstream_exit: bool,
) -> Result<(), String> {
    preflight_loopback_proxy(&config.proxy)?;
    if cfg!(test)
        || std::env::var("CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT")
            .ok()
            .as_deref()
            == Some("1")
    {
        return Ok(());
    }
    let allow_direct = std::env::var("CLAUDE_LOCAL_ALLOW_DIRECT")
        .ok()
        .as_deref()
        == Some("1");
    evaluate_browser_launch_policy_with_urls(
        config,
        machine,
        check_upstream_exit,
        allow_direct,
        &EXIT_TRACE_URLS,
    )
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn reqwest_proxy_upgrades_socks5_and_socks4_to_remote_dns() {
        assert_eq!(
            normalize_reqwest_proxy("socks5://127.0.0.1:7899"),
            "socks5h://127.0.0.1:7899"
        );
        assert_eq!(
            normalize_reqwest_proxy("  SOCKS5://[::1]:7899 "),
            "socks5h://[::1]:7899"
        );
        assert_eq!(
            normalize_reqwest_proxy("socks4://127.0.0.1:1080"),
            "socks4a://127.0.0.1:1080"
        );
        assert_eq!(
            normalize_reqwest_proxy("socks5h://127.0.0.1:7899"),
            "socks5h://127.0.0.1:7899"
        );
        assert_eq!(
            normalize_reqwest_proxy("http://127.0.0.1:7899"),
            "http://127.0.0.1:7899"
        );
    }

    #[test]
    fn loopback_http_proxy_locks_chromium_host_resolver_and_preflights_tcp() {
        let m = Machine {
            platform: "windows".into(),
            version: "10.0".into(),
            cores: 8,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en_US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into()],
            system_proxy: String::new(),
        };
        let mut cfg = Config::default();
        cfg.proxy = "http://127.0.0.1:7899".into();
        let args = arguments(&cfg, &m, Path::new("/profile"), "about:blank", "148.0.0.0");
        assert!(args.contains(
            &"--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost, EXCLUDE ::1".into()
        ));

        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(preflight_loopback_proxy_with_flag(&format!("socks5://127.0.0.1:{port}"), true).is_ok());
        drop(listener);
        assert!(preflight_loopback_proxy_with_flag(&format!("socks5://127.0.0.1:{port}"), true).is_err());
    }

    #[test]
    fn explicit_http_and_https_proxies_also_lock_host_resolver_and_empty_skips() {
        let m = Machine {
            platform: "windows".into(),
            version: "10.0".into(),
            cores: 8,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en_US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into()],
            system_proxy: String::new(),
        };
        let mut cfg = Config::default();
        cfg.proxy = "http://192.168.1.10:7890".into();
        let lan_args = arguments(&cfg, &m, Path::new("/profile"), "about:blank", "148.0.0.0");
        assert!(lan_args.contains(
            &"--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 192.168.1.10, EXCLUDE 127.0.0.1, EXCLUDE localhost, EXCLUDE ::1".into()
        ));
        assert!(!lan_args.contains(&"--test-type".into()));
        assert!(lan_args.contains(&"--fingerprint-platform-version=10.0.0".into()));
        assert!(lan_args.contains(&"--disable-spoofing=font,audio,gpu,canvas,clientrects".into()));
        assert!(!lan_args.iter().any(|arg| arg.starts_with("--fingerprint-screen-")));

        cfg.native_graphics = false;
        let seeded_args = arguments(&cfg, &m, Path::new("/profile"), "about:blank", "148.0.0.0");
        assert!(seeded_args.contains(&"--disable-spoofing=gpu,audio,font".into()));
        assert!(!seeded_args.iter().any(|arg| arg.starts_with("--fingerprint-screen-")));
        cfg.native_graphics = true;

        cfg.proxy = "https://proxy.example.com:443".into();
        let https_args = arguments(&cfg, &m, Path::new("/profile"), "about:blank", "148.0.0.0");
        assert!(https_args.contains(
            &"--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE proxy.example.com, EXCLUDE 127.0.0.1, EXCLUDE localhost, EXCLUDE ::1".into()
        ));
        assert!(!https_args.contains(&"--test-type".into()));

        cfg.proxy.clear();
        let direct_args = arguments(&cfg, &m, Path::new("/profile"), "about:blank", "148.0.0.0");
        assert!(!direct_args.iter().any(|arg| arg.starts_with("--host-resolver-rules=")));
        assert!(!direct_args.contains(&"--test-type".into()));
    }

    #[test]
    fn windows_ua_platform_and_chrome_stable_brand_version_mapping() {
        assert_eq!(windows_ua_platform_version("10.0.26100.0"), Some("19.0.0"));
        assert_eq!(windows_ua_platform_version("10.0.22631.0"), Some("15.0.0"));
        assert_eq!(windows_ua_platform_version("10.0.22000.0"), Some("13.0.0"));
        assert_eq!(windows_ua_platform_version("10.0.19045.0"), Some("10.0.0"));
        assert_eq!(windows_ua_platform_version("15.0.0"), Some("15.0.0"));
        let win_m = Machine {
            platform: "windows".into(),
            version: "10.0.22631.0".into(),
            cores: 24,
            timezone: "America/New_York".into(),
            languages: vec!["en-US".into()],
            locale: "en_US".into(),
            locale_country: "US".into(),
            location_enabled: Some(false),
            timezones: vec!["America/New_York".into()],
            system_proxy: String::new(),
        };
        let mut cfg = Config {
            seed: 201,
            native_graphics: false,
            ..Config::default()
        };
        let b1 = effective_brand_version(&cfg, &win_m, "148.0.7778.215");
        assert_ne!(b1, "148.0.7778.215");
        assert!(b1.starts_with("148.0.7778."));
        cfg.native_graphics = true;
        assert_eq!(
            effective_brand_version(&cfg, &win_m, "148.0.7778.215"),
            "148.0.7778.218"
        );
    }

    #[test]
    fn exit_preflight_timeouts_cover_dual_hop_residential_tls_handshake() {
        assert!(
            EXIT_CONNECT_TIMEOUT >= std::time::Duration::from_millis(2500),
            "EXIT_CONNECT_TIMEOUT must accommodate dual-hop TLS handshakes (~1.3-1.9s)"
        );
        assert!(EXIT_URL_TIMEOUT > EXIT_CONNECT_TIMEOUT);
        assert!(EXIT_TOTAL_BUDGET > EXIT_URL_TIMEOUT);
    }
}

#[cfg(any(target_os = "windows", test))]
fn verified_quota_bridge_dir(dir: std::path::PathBuf) -> Option<std::path::PathBuf> {
    (!compute_quota_bridge_revision_at(&dir).is_empty()).then_some(dir)
}

#[cfg(target_os = "windows")]
fn quota_bridge_extension() -> Option<std::path::PathBuf> {
    let installed = std::env::current_exe()
        .ok()?
        .parent()?
        .join("browser-runtime/quota-bridge");
    if let Some(valid) = verified_quota_bridge_dir(installed) {
        return Some(valid);
    }
    if cfg!(any(debug_assertions, test)) {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../browser-runtime/quota-bridge");
        if let Some(valid) = verified_quota_bridge_dir(source) {
            return Some(valid);
        }
    }
    None
}

#[cfg(any(target_os = "windows", test))]
fn push_safe_bridge_rel_path(paths: &mut Vec<String>, raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\\') {
        return false;
    }
    let rel = Path::new(trimmed);
    if !rel
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return false;
    }
    paths.push(trimmed.to_string());
    true
}

#[cfg(any(target_os = "windows", test))]
fn check_unlinked_bridge_file(dir: &Path, rel: &str) -> Option<std::path::PathBuf> {
    let mut current = dir.to_path_buf();
    for component in Path::new(rel).components() {
        let std::path::Component::Normal(part) = component else {
            return None;
        };
        current.push(part);
        let meta = std::fs::symlink_metadata(&current).ok()?;
        if crate::cleaner::linked(&meta) {
            return None;
        }
    }
    let meta = std::fs::symlink_metadata(&current).ok()?;
    (meta.is_file() && !crate::cleaner::linked(&meta)).then_some(current)
}

/// Computes a deterministic 16-hex SHA-256 revision over `manifest.json` and the
/// effective MV3 worker/content-script files it references, ignoring unrelated
/// stray or historical backup files and failing closed on links or traversal paths.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn compute_quota_bridge_revision_at(dir: &Path) -> String {
    use sha2::{Digest, Sha256};

    let Ok(dir_meta) = std::fs::symlink_metadata(dir) else {
        return String::new();
    };
    if crate::cleaner::linked(&dir_meta) || !dir_meta.is_dir() {
        return String::new();
    }
    let Some(manifest_path) = check_unlinked_bridge_file(dir, "manifest.json") else {
        return String::new();
    };
    let Ok(manifest_bytes) = std::fs::read(&manifest_path) else {
        return String::new();
    };
    let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&manifest_bytes) else {
        return String::new();
    };

    let mut rel_paths = vec!["manifest.json".to_string()];
    if let Some(worker) = manifest
        .pointer("/background/service_worker")
        .and_then(serde_json::Value::as_str)
    {
        if !push_safe_bridge_rel_path(&mut rel_paths, worker) {
            return String::new();
        }
    }
    if let Some(scripts) = manifest
        .get("content_scripts")
        .and_then(serde_json::Value::as_array)
    {
        for entry in scripts {
            for field in ["js", "css"] {
                if let Some(items) = entry.get(field).and_then(serde_json::Value::as_array) {
                    for item in items.iter().filter_map(serde_json::Value::as_str) {
                        if !push_safe_bridge_rel_path(&mut rel_paths, item) {
                            return String::new();
                        }
                    }
                }
            }
        }
    }
    rel_paths.sort();
    rel_paths.dedup();

    let mut hasher = Sha256::new();
    for rel in rel_paths {
        let Some(path) = check_unlinked_bridge_file(dir, &rel) else {
            return String::new();
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return String::new();
        };
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
        hasher.update([0xffu8]);
    }
    let digest = hasher.finalize();
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn current_quota_bridge_revision() -> String {
    #[cfg(target_os = "windows")]
    {
        quota_bridge_extension()
            .map(|dir| compute_quota_bridge_revision_at(&dir))
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "windows"))]
    {
        String::new()
    }
}
