// [INPUT]: 冻结的显式代理（SOCKS 自动升级 socks5h/socks4a 锁远程 DNS）、多源 HTTPS 地理服务（ipquery.io / ipinfo.io / api.ip.sb / get.geojs.io / ipwho.is）、并发多源验纯服务（my.ippure.com / stat.ripe.net RIR+network-info / proxycheck.io / api.ipquery.io）、Cloudflare trace 轻量国家探针与版本化浏览器观测。
// [OUTPUT]: 多源验纯共识与机房/骨干网/商业租赁/广播段/脏子网/RIR 冲突硬阻断分类（收紧 NTT/Verizon/UUNET/PCCW 白名单并取消单源 hosting==false 静默标绿；生产 `probe()` 接入 15s 回环合流 `PURITY_CACHE`，`probe_country_fast()` 供断路器零 4 源验纯扇出快速复核国家/IP）、ExitBaseline 规范化结构、多源故障备援与同源限流去重、轻量出口国家与 IP 探针（probe_exit_trace）、本机与网页上报平台/CPU对比、去重有界 WebRTC 原因/耗时与探针核验；缺少观测或未获多源住宅确认保持 pending。
// [POS]: 环境核验边界；WebRTC 仅为无 STUN 本地候选观察，不证明 DNS 或公网 STUN 状态。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
pub const SERVICES: [&str; 5] = [
    "https://api.ipquery.io/?format=json",
    "https://ipinfo.io/json",
    "https://api.ip.sb/geoip",
    "https://get.geojs.io/v1/ip/geo.json",
    "https://ipwho.is/",
];
pub const CLASSIFICATION_SERVICE: &str = "https://api.ipquery.io/";
pub const IPPURE_SERVICE: &str = "https://my.ippure.com/v1/info";
pub const RIPE_RIR_SERVICE: &str = "https://stat.ripe.net/data/rir/data.json?resource=";
pub const RIPE_NETINFO_SERVICE: &str = "https://stat.ripe.net/data/network-info/data.json?resource=";
pub const PROXYCHECK_SERVICE: &str = "https://proxycheck.io/v2/";
const COUNTRY_TRACE_URLS: [&str; 2] = [
    "https://1.1.1.1/cdn-cgi/trace",
    "https://www.cloudflare.com/cdn-cgi/trace",
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Exit {
    pub ip: String,
    pub country: String,
    pub city: String,
    pub timezone: String,
    pub isp: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosting: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosting_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosting_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_broadcast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_residential: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet_proxy_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraud_score: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExitBaseline {
    pub ip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_residential: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_broadcast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet_proxy_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<u64>,
}

pub fn normalize_rir(raw: &str) -> Option<String> {
    let clean = raw.trim().to_ascii_uppercase();
    match clean.as_str() {
        "ARIN" => Some("ARIN".into()),
        "RIPE" | "RIPENCC" | "RIPE NCC" | "RIPE-NCC" => Some("RIPE".into()),
        "APNIC" => Some("APNIC".into()),
        "LACNIC" => Some("LACNIC".into()),
        "AFRINIC" => Some("AFRINIC".into()),
        _ => None,
    }
}

impl ExitBaseline {
    pub fn from_exit(exit: &Exit, observed_at: u64) -> Self {
        let asn = parse_asn_number(exit.asn.as_deref())
            .or_else(|| parse_asn_number(Some(&exit.isp)))
            .map(|n| format!("AS{n}"));
        let city = exit.city.trim();
        let country = exit.country.trim().to_ascii_uppercase();
        Self {
            ip: exit.ip.trim().to_string(),
            asn,
            city: (!city.is_empty()).then(|| city.to_string()),
            country: (country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()))
                .then_some(country),
            rir: exit.rir.as_deref().and_then(normalize_rir),
            is_residential: exit.is_residential,
            is_broadcast: exit.is_broadcast,
            subnet_proxy_count: exit.subnet_proxy_count,
            observed_at: Some(observed_at.max(1)),
        }
    }

    pub fn normalize(mut self) -> Result<Self, String> {
        let ip = self.ip.trim().to_string();
        ip.parse::<std::net::IpAddr>()
            .map_err(|_| "出口基线 IP 无效。".to_string())?;
        self.ip = ip;
        self.asn = self
            .asn
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.len() > 64 || s.chars().any(char::is_control) {
                    return Err("出口基线 ASN 无效。".to_string());
                }
                Ok(parse_asn_number(Some(&s))
                    .map(|n| format!("AS{n}"))
                    .unwrap_or(s))
            })
            .transpose()?;
        self.city = self
            .city
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.chars().count() > 120 || s.chars().any(char::is_control) {
                    Err("出口基线城市无效。".to_string())
                } else {
                    Ok(s)
                }
            })
            .transpose()?;
        self.country = self
            .country
            .take()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()) {
                    Ok(s)
                } else {
                    Err("出口基线国家无效。".to_string())
                }
            })
            .transpose()?;
        self.rir = self
            .rir
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| normalize_rir(&s).ok_or_else(|| "出口基线 RIR 无效。".to_string()))
            .transpose()?;
        if self.subnet_proxy_count.is_some_and(|c| c > 65_535) {
            return Err("出口基线子网代理数无效。".into());
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuritySignals {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_broadcast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_residential: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet_proxy_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraud_score: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgp_asn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxycheck_proxy: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxycheck_hosting: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_asn: Option<String>,
    #[serde(default)]
    pub sources_responded: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PurityServices<'a> {
    pub classification: Option<&'a str>,
    pub ippure: Option<&'a str>,
    pub ripe_rir: Option<&'a str>,
    pub ripe_netinfo: Option<&'a str>,
    pub proxycheck: Option<&'a str>,
}

impl PurityServices<'static> {
    pub const fn production() -> Self {
        Self {
            classification: Some(CLASSIFICATION_SERVICE),
            ippure: Some(IPPURE_SERVICE),
            ripe_rir: Some(RIPE_RIR_SERVICE),
            ripe_netinfo: Some(RIPE_NETINFO_SERVICE),
            proxycheck: Some(PROXYCHECK_SERVICE),
        }
    }
}
fn parse_asn_value(raw: Option<&Value>) -> Option<String> {
    match raw {
        Some(Value::Number(n)) => n.as_u64().filter(|v| *v > 0).map(|v| format!("AS{v}")),
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty()
                || trimmed.len() >= 60
                || trimmed == "0"
                || trimmed.eq_ignore_ascii_case("AS0")
            {
                return None;
            }
            if let Some(rest) = super::config::strip_prefix_ascii_ci(trimmed, "AS") {
                Some(format!("AS{rest}"))
            } else {
                Some(format!("AS{trimmed}"))
            }
        }
        _ => None,
    }
}
fn split_leading_asn(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.len() < 4 {
        return None;
    }
    let after_prefix = super::config::strip_prefix_ascii_ci(trimmed, "AS")?;
    let digit_len = after_prefix
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 || digit_len > 10 {
        return None;
    }
    let digits = &after_prefix[..digit_len];
    if digits.bytes().all(|b| b == b'0') {
        return None;
    }
    let rest = &after_prefix[digit_len..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let org = rest.trim();
    if org.is_empty() {
        return None;
    }
    Some((format!("AS{digits}"), org.to_string()))
}
pub fn parse(data: &Value) -> Result<Exit, String> {
    if data["success"].as_bool() == Some(false)
        || data["error"].as_bool() == Some(true)
        || data
            .get("error")
            .is_some_and(|v| v.is_object() || v.is_string())
    {
        return Err("出口服务未返回有效结果。".into());
    }
    let ip = data["ip"].as_str().ok_or("出口 IP 缺失。")?;
    ip.parse::<std::net::IpAddr>()
        .map_err(|_| "出口 IP 无效。")?;
    let raw_country = data
        .get("country_code")
        .filter(|v| !v.is_null())
        .or_else(|| {
            data.get("location")
                .and_then(|loc| loc.get("country_code"))
                .filter(|v| !v.is_null())
        })
        .or_else(|| data.get("country").filter(|v| !v.is_null()));
    let country = raw_country
        .and_then(Value::as_str)
        .filter(|x| x.len() == 2 && x.bytes().all(|c| c.is_ascii_uppercase()))
        .ok_or("出口国家无效。")?;
    fn non_empty(v: &Value) -> Option<&str> {
        v.as_str().map(str::trim).filter(|s| !s.is_empty())
    }
    let mut asn = parse_asn_value(data.get("asn"))
        .or_else(|| parse_asn_value(data.get("connection").and_then(|c| c.get("asn"))))
        .or_else(|| parse_asn_value(data.get("isp").and_then(|c| c.get("asn"))));
    let raw_isp = non_empty(&data["org"])
        .or_else(|| non_empty(&data["connection"]["isp"]))
        .or_else(|| non_empty(&data["connection"]["org"]))
        .or_else(|| non_empty(&data["isp"]["isp"]))
        .or_else(|| non_empty(&data["isp"]["org"]))
        .or_else(|| non_empty(&data["isp"]))
        .or_else(|| non_empty(&data["organization_name"]))
        .or_else(|| non_empty(&data["organization"]))
        .or_else(|| non_empty(&data["asn_organization"]))
        .unwrap_or("");
    let mut isp = raw_isp.to_string();
    if asn.is_none() {
        if let Some((parsed_asn, stripped_org)) = split_leading_asn(&isp) {
            asn = Some(parsed_asn);
            isp = stripped_org;
        }
    }
    let hosting = data["hosting"]
        .as_bool()
        .or_else(|| data["security"]["hosting"].as_bool())
        .or_else(|| data["risk"]["is_datacenter"].as_bool())
        .or_else(|| {
            let conn_type = data["connection"]["type"]
                .as_str()
                .or_else(|| data["asn"]["type"].as_str());
            match conn_type.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
                Some("hosting" | "datacenter") => Some(true),
                Some("isp") => Some(false),
                _ => None,
            }
        });
    let is_broadcast = data["isBroadcast"]
        .as_bool()
        .or_else(|| data["is_broadcast"].as_bool());
    let is_residential = data["isResidential"]
        .as_bool()
        .or_else(|| data["is_residential"].as_bool());
    let subnet_proxy_count = data["subnet_proxy_count"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v <= 65_535);
    let rir = data["rir"].as_str().and_then(normalize_rir);
    let fraud_score = data["fraudScore"]
        .as_u64()
        .or_else(|| data["fraud_score"].as_u64())
        .and_then(|v| u8::try_from(v.min(100)).ok());
    let mut exit = Exit {
        ip: ip.into(),
        country: country.into(),
        city: non_empty(&data["city"])
            .or_else(|| non_empty(&data["location"]["city"]))
            .unwrap_or("")
            .into(),
        timezone: non_empty(&data["timezone"])
            .or_else(|| non_empty(&data["timezone"]["id"]))
            .or_else(|| non_empty(&data["location"]["timezone"]))
            .unwrap_or("")
            .into(),
        isp,
        asn,
        hosting,
        is_broadcast,
        is_residential,
        subnet_proxy_count,
        rir,
        fraud_score,
        ..Default::default()
    };
    apply_builtin_classification(&mut exit);
    Ok(exit)
}
pub async fn probe(proxy: &str) -> Result<Exit, String> {
    probe_with_purity_services_mode(proxy, &SERVICES, PurityServices::production(), true).await
}
#[cfg(test)]
#[allow(dead_code)]
pub(crate) async fn probe_fresh(proxy: &str) -> Result<Exit, String> {
    probe_with_purity_services_mode(proxy, &SERVICES, PurityServices::production(), false).await
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExitTrace {
    pub country: String,
    pub ip: Option<String>,
}

pub(super) fn parse_trace_exit(body: &str) -> Option<ExitTrace> {
    let mut country = None;
    let mut ip = None;
    for line in body.lines().take(64) {
        if let Some((k, v)) = line.trim().split_once('=') {
            match k {
                "loc" => {
                    let cc = v.trim();
                    if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_alphabetic()) {
                        country = Some(cc.to_ascii_uppercase());
                    }
                }
                "ip" => {
                    let raw_ip = v.trim();
                    if raw_ip.parse::<std::net::IpAddr>().is_ok() {
                        ip = Some(raw_ip.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    country.map(|country| ExitTrace { country, ip })
}

pub(crate) async fn probe_exit_trace(proxy: &str) -> Result<ExitTrace, String> {
    probe_exit_trace_with_urls(proxy, &COUNTRY_TRACE_URLS, &SERVICES).await
}

/// Lightweight country & IP exit probe for kill-switch recovery and preflight paths:
/// uses Cloudflare trace first (zero 4-source purity/ISP API fan-out) and falls back to
/// plain 5-source GeoIP without invoking ipquery/ippure/RIPE/proxycheck purity APIs.
pub(crate) async fn probe_country_fast(proxy: &str) -> Result<Exit, String> {
    let trace = probe_exit_trace_with_urls(proxy, &COUNTRY_TRACE_URLS, &SERVICES).await?;
    Ok(Exit {
        ip: trace.ip.unwrap_or_default(),
        country: trace.country,
        ..Exit::default()
    })
}

pub(super) async fn probe_exit_trace_with_urls(
    proxy: &str,
    trace_urls: &[&str],
    geo_services: &[&str],
) -> Result<ExitTrace, String> {
    let normalized_proxy = super::config::normalize_reqwest_proxy(proxy);
    if !trace_urls.is_empty() {
        let mut builder = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(5));
        let proxy_ok = if !normalized_proxy.is_empty() {
            match reqwest::Proxy::all(&normalized_proxy) {
                Ok(req_proxy) => {
                    builder = builder.proxy(req_proxy);
                    true
                }
                Err(_) => false,
            }
        } else {
            true
        };
        if proxy_ok {
            if let Ok(client) = builder.build() {
                for url in trace_urls {
                    let Ok(mut resp) = client.get(*url).send().await else {
                        continue;
                    };
                    if !resp.status().is_success() {
                        continue;
                    }
                    let mut bytes = Vec::with_capacity(512);
                    let mut ok_body = true;
                    while let Ok(Some(chunk)) = resp.chunk().await {
                        if bytes.len() + chunk.len() > 8_192 {
                            ok_body = false;
                            break;
                        }
                        bytes.extend_from_slice(&chunk);
                    }
                    if ok_body {
                        if let Ok(text) = std::str::from_utf8(&bytes) {
                            if let Some(trace) = parse_trace_exit(text) {
                                return Ok(trace);
                            }
                        }
                    }
                }
            }
        }
    }
    probe_with_classification(proxy, geo_services, None)
        .await
        .map(|e| ExitTrace {
            country: e.country,
            ip: (!e.ip.trim().is_empty()).then_some(e.ip),
        })
}

#[cfg(test)]
pub(super) async fn probe_country_with_urls(
    proxy: &str,
    trace_urls: &[&str],
    geo_services: &[&str],
) -> Result<String, String> {
    probe_exit_trace_with_urls(proxy, trace_urls, geo_services)
        .await
        .map(|trace| trace.country)
}
#[cfg(test)]
pub(super) async fn probe_urls(proxy: &str, services: &[&str]) -> Result<Exit, String> {
    probe_with_classification(proxy, services, None).await
}
pub(super) async fn probe_with_classification(
    proxy: &str,
    services: &[&str],
    classification_service: Option<&str>,
) -> Result<Exit, String> {
    probe_with_purity_services(
        proxy,
        services,
        PurityServices {
            classification: classification_service,
            ippure: None,
            ripe_rir: None,
            ripe_netinfo: None,
            proxycheck: None,
        },
    )
    .await
}

fn build_probe_client(proxy: &str, connect_secs: u64, timeout_secs: u64) -> Result<reqwest::Client, String> {
    let mut client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        .connect_timeout(Duration::from_secs(connect_secs))
        .timeout(Duration::from_secs(timeout_secs));
    let normalized_proxy = super::config::normalize_reqwest_proxy(proxy);
    if !normalized_proxy.is_empty() {
        client = client.proxy(
            reqwest::Proxy::all(&normalized_proxy).map_err(|_| "代理格式无效。")?,
        );
    }
    client.build().map_err(|_| "无法建立出口检查。".into())
}

async fn read_bounded_json(
    client: &reqwest::Client,
    url: &str,
    timeout: Duration,
) -> Option<Value> {
    let mut resp = client.get(url).timeout(timeout).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 32_768 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice::<Value>(&bytes).ok()
}

async fn fetch_ippure_purity(
    client: &reqwest::Client,
    expected_ip: std::net::IpAddr,
    url: &str,
) -> Option<(Option<bool>, Option<bool>, Option<u8>, Option<String>)> {
    let data = read_bounded_json(client, url, Duration::from_secs(6)).await?;
    if let Some(returned) = data.get("ip").and_then(Value::as_str) {
        let actual = returned.trim().parse::<std::net::IpAddr>().ok()?;
        if actual != expected_ip {
            return None;
        }
    }
    let is_residential = data
        .get("isResidential")
        .and_then(Value::as_bool)
        .or_else(|| data.get("is_residential").and_then(Value::as_bool));
    let is_broadcast = data
        .get("isBroadcast")
        .and_then(Value::as_bool)
        .or_else(|| data.get("is_broadcast").and_then(Value::as_bool));
    let fraud_score = data
        .get("fraudScore")
        .or_else(|| data.get("fraud_score"))
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v.min(100)).ok());
    let asn = parse_asn_value(data.get("asn"));
    if is_residential.is_none()
        && is_broadcast.is_none()
        && fraud_score.is_none()
        && asn.is_none()
    {
        return None;
    }
    Some((is_residential, is_broadcast, fraud_score, asn))
}

async fn fetch_ripe_rir(
    client: &reqwest::Client,
    ip: &str,
    base_url: &str,
) -> Option<String> {
    let data = read_bounded_json(client, &format!("{base_url}{ip}"), Duration::from_secs(6)).await?;
    let rirs = data.get("data")?.get("rirs")?.as_array()?;
    for entry in rirs {
        if let Some(rir_raw) = entry.get("rir").and_then(Value::as_str) {
            if let Some(norm) = normalize_rir(rir_raw) {
                return Some(norm);
            }
        }
    }
    None
}

async fn fetch_ripe_netinfo(
    client: &reqwest::Client,
    ip: &str,
    base_url: &str,
) -> Option<String> {
    let data = read_bounded_json(client, &format!("{base_url}{ip}"), Duration::from_secs(6)).await?;
    let asns = data.get("data")?.get("asns")?.as_array()?;
    for entry in asns {
        if let Some(asn) = parse_asn_value(Some(entry)) {
            return Some(asn);
        }
    }
    None
}

async fn fetch_proxycheck_purity(
    client: &reqwest::Client,
    expected_ip: std::net::IpAddr,
    base_url: &str,
) -> Option<(Option<u32>, Option<bool>, Option<bool>, Option<u8>, Option<String>)> {
    let url = if base_url.contains('?') {
        format!("{base_url}{expected_ip}")
    } else {
        format!("{base_url}{expected_ip}?vpn=3&asn=1&risk=1")
    };
    let data = read_bounded_json(client, &url, Duration::from_secs(6)).await?;
    let obj = data.as_object()?;
    if obj
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("error") || s.eq_ignore_ascii_case("denied"))
    {
        return None;
    }
    let entry = obj
        .iter()
        .find(|(k, v)| {
            v.is_object()
                && k.trim()
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|parsed| parsed == expected_ip)
        })
        .map(|(_, v)| v)?;
    let subnet_count = entry
        .get("devices")
        .and_then(|d| d.get("subnet"))
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
        })
        .and_then(|v| u32::try_from(v.min(65_535)).ok());
    let is_proxy = entry
        .get("proxy")
        .and_then(Value::as_str)
        .map(|s| s.trim().eq_ignore_ascii_case("yes"));
    let is_hosting_type = entry.get("type").and_then(Value::as_str).map(|s| {
        let lower = s.trim().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "hosting" | "vpn" | "socks" | "socks4" | "socks5" | "http" | "compromised server"
        ) || lower.contains("hosting")
            || lower.contains("datacenter")
            || lower.contains("vpn")
    });
    let risk = entry
        .get("risk")
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
        })
        .and_then(|v| u8::try_from(v.min(100)).ok());
    let asn = parse_asn_value(entry.get("asn"));
    if subnet_count.is_none()
        && is_proxy.is_none()
        && is_hosting_type.is_none()
        && risk.is_none()
        && asn.is_none()
    {
        return None;
    }
    Some((subnet_count, is_proxy, is_hosting_type, risk, asn))
}

async fn probe_purity_with_services(
    client: &reqwest::Client,
    ip: &str,
    services: PurityServices<'_>,
) -> PuritySignals {
    let Ok(parsed_ip) = ip.trim().parse::<std::net::IpAddr>() else {
        return PuritySignals::default();
    };
    let ip_owned = ip.trim().to_string();
    let h_ippure = services.ippure.map(|url| {
        let c = client.clone();
        let u = url.to_string();
        tokio::spawn(async move { fetch_ippure_purity(&c, parsed_ip, &u).await })
    });
    let h_ripe_rir = services.ripe_rir.map(|url| {
        let c = client.clone();
        let u = url.to_string();
        let ip_s = ip_owned.clone();
        tokio::spawn(async move { fetch_ripe_rir(&c, &ip_s, &u).await })
    });
    let h_ripe_net = services.ripe_netinfo.map(|url| {
        let c = client.clone();
        let u = url.to_string();
        let ip_s = ip_owned.clone();
        tokio::spawn(async move { fetch_ripe_netinfo(&c, &ip_s, &u).await })
    });
    let h_pc = services.proxycheck.map(|url| {
        let c = client.clone();
        let u = url.to_string();
        tokio::spawn(async move { fetch_proxycheck_purity(&c, parsed_ip, &u).await })
    });
    let ippure_res = match h_ippure {
        Some(h) => h.await.ok().flatten(),
        None => None,
    };
    let ripe_rir_res = match h_ripe_rir {
        Some(h) => h.await.ok().flatten(),
        None => None,
    };
    let ripe_net_res = match h_ripe_net {
        Some(h) => h.await.ok().flatten(),
        None => None,
    };
    let pc_res = match h_pc {
        Some(h) => h.await.ok().flatten(),
        None => None,
    };

    let mut signals = PuritySignals::default();
    if let Some((is_res, is_bcast, fraud, asn)) = ippure_res {
        signals.is_residential = is_res;
        signals.is_broadcast = is_bcast;
        signals.fraud_score = fraud;
        if signals.fallback_asn.is_none() {
            signals.fallback_asn = asn;
        }
        signals.sources_responded = signals.sources_responded.saturating_add(1);
    }
    if let Some(rir) = ripe_rir_res {
        signals.rir = Some(rir);
        signals.sources_responded = signals.sources_responded.saturating_add(1);
    }
    if let Some(bgp_asn) = ripe_net_res {
        signals.bgp_asn = Some(bgp_asn);
        signals.sources_responded = signals.sources_responded.saturating_add(1);
    }
    if let Some((subnet, is_proxy, is_hosting, risk, asn)) = pc_res {
        signals.subnet_proxy_count = subnet;
        signals.proxycheck_proxy = is_proxy;
        signals.proxycheck_hosting = is_hosting;
        if signals.fraud_score.is_none() {
            signals.fraud_score = risk;
        }
        if signals.fallback_asn.is_none() {
            signals.fallback_asn = asn;
        }
        signals.sources_responded = signals.sources_responded.saturating_add(1);
    }
    signals
}

pub fn merge_purity_signals(exit: &mut Exit, signals: &PuritySignals) {
    if let Some(is_bcast) = signals.is_broadcast {
        exit.is_broadcast = Some(is_bcast);
    }
    if let Some(is_res) = signals.is_residential {
        exit.is_residential = Some(is_res);
    }
    if let Some(subnet) = signals.subnet_proxy_count {
        exit.subnet_proxy_count = Some(subnet);
    }
    if let Some(ref rir) = signals.rir {
        exit.rir = Some(rir.clone());
    }
    if let Some(score) = signals.fraud_score {
        exit.fraud_score = Some(score);
    }
    if let Some(ref bgp_asn) = signals.bgp_asn {
        if exit.asn.is_none() {
            exit.asn = Some(bgp_asn.clone());
        } else if let Some(num) = parse_asn_number(Some(bgp_asn)) {
            if HOSTING_ASNS.contains(&num) {
                exit.asn = Some(bgp_asn.clone());
                exit.hosting = Some(true);
            }
        }
    }
    if exit.asn.is_none() {
        if let Some(ref fallback_asn) = signals.fallback_asn {
            exit.asn = Some(fallback_asn.clone());
        }
    }
    if signals.proxycheck_proxy == Some(true) || signals.proxycheck_hosting == Some(true) {
        exit.hosting = Some(true);
        if exit.is_residential.is_none() {
            exit.is_residential = Some(false);
        }
    }
    if signals.sources_responded > 0 {
        apply_builtin_classification(exit);
        let has_report_evidence = exit.hosting.is_some()
            || exit.is_residential.is_some()
            || exit.is_broadcast.is_some()
            || exit.subnet_proxy_count.is_some()
            || exit.rir.is_some();
        if has_report_evidence {
            if exit.hosting_source.as_deref() == Some("ipquery") || signals.sources_responded >= 2 {
                exit.hosting_source = Some("multi_source".into());
            } else if signals.is_residential.is_some() || signals.is_broadcast.is_some() {
                exit.hosting_source = Some("ippure".into());
            } else if signals.subnet_proxy_count.is_some() || signals.proxycheck_proxy.is_some() {
                exit.hosting_source = Some("proxycheck".into());
            } else if signals.rir.is_some() || signals.bgp_asn.is_some() {
                exit.hosting_source = Some("ripe".into());
            }
        }
    } else {
        apply_builtin_classification(exit);
    }
    if exit.hosting.is_some() {
        exit.hosting_error = None;
    }
}

type PurityCacheEntry = std::sync::Arc<tokio::sync::Mutex<Option<(std::time::Instant, PuritySignals)>>>;
static PURITY_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<(String, String), PurityCacheEntry>>,
> = std::sync::OnceLock::new();

pub(crate) async fn probe_purity_for_ip(proxy: &str, ip: &str) -> PuritySignals {
    probe_purity_for_ip_cached(proxy, ip, None, PurityServices::production(), false).await
}

async fn probe_purity_for_ip_cached(
    proxy: &str,
    ip: &str,
    shared_client: Option<&reqwest::Client>,
    services: PurityServices<'_>,
    bypass_cache: bool,
) -> PuritySignals {
    const CACHE_TTL: Duration = Duration::from_secs(15);
    let normalized = super::config::normalize_reqwest_proxy(proxy);
    let route = super::config::loopback_proxy_group_key(&normalized).map_or(normalized, |(key, _)| key);
    let key = (route, ip.trim().to_string());
    let cache = PURITY_CACHE.get_or_init(Default::default);
    let entry = {
        let mut cache = cache.lock().unwrap();
        cache.retain(|_, entry| {
            entry.try_lock().map_or(true, |value| {
                value.as_ref().is_some_and(|(at, _)| at.elapsed() < CACHE_TTL)
                    || std::sync::Arc::strong_count(entry) > 1
            })
        });
        if let Some(entry) = cache.get(&key) {
            entry.clone()
        } else {
            let entry = PurityCacheEntry::default();
            if cache.len() < 32 {
                cache.insert(key, entry.clone());
            }
            entry
        }
    };
    if bypass_cache {
        // Never serialize live security/recovery probes behind an in-flight cached probe's mutex.
        let owned_client;
        let client = match shared_client {
            Some(c) => c,
            None => {
                let Ok(c) = build_probe_client(proxy, 4, 7) else {
                    return PuritySignals::default();
                };
                owned_client = c;
                &owned_client
            }
        };
        let started = std::time::Instant::now();
        let signals = probe_purity_with_services(client, ip, services).await;
        if signals.sources_responded > 0 {
            if let Ok(mut cached) = entry.try_lock() {
                if cached.as_ref().is_none_or(|(ts, _)| *ts <= started) {
                    *cached = Some((std::time::Instant::now(), signals.clone()));
                }
            }
        }
        return signals;
    }
    let mut cached = entry.lock().await;
    if let Some((_, signals)) = cached.as_ref().filter(|(ts, _)| ts.elapsed() < CACHE_TTL) {
        return signals.clone();
    }
    let owned_client;
    let client = match shared_client {
        Some(c) => c,
        None => {
            let Ok(c) = build_probe_client(proxy, 4, 7) else {
                return PuritySignals::default();
            };
            owned_client = c;
            &owned_client
        }
    };
    let signals = probe_purity_with_services(client, ip, services).await;
    if signals.sources_responded > 0 {
        *cached = Some((std::time::Instant::now(), signals.clone()));
    }
    signals
}

pub(crate) async fn probe_with_purity_services(
    proxy: &str,
    services: &[&str],
    purity_services: PurityServices<'_>,
) -> Result<Exit, String> {
    probe_with_purity_services_mode(proxy, services, purity_services, false).await
}

async fn probe_with_purity_services_mode(
    proxy: &str,
    services: &[&str],
    purity_services: PurityServices<'_>,
    use_purity_cache: bool,
) -> Result<Exit, String> {
    let client = build_probe_client(proxy, 5, 8)?;
    let classification_service = purity_services.classification;
    let classification_origin = classification_service
        .and_then(|s| reqwest::Url::parse(s).ok())
        .map(|u| u.origin().ascii_serialization());
    let mut prior_classification_error: Option<&'static str> = None;
    let mut errors = Vec::new();
    for address in services {
        let parsed_url = reqwest::Url::parse(address).ok();
        let name = parsed_url
            .as_ref()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let same_origin_as_classifier = classification_origin.as_deref().is_some_and(|origin| {
            parsed_url
                .as_ref()
                .is_some_and(|u| u.origin().ascii_serialization() == origin)
        });
        type ProbeServiceResult = Result<(Exit, Option<bool>), (String, Option<&'static str>)>;
        let result: ProbeServiceResult = async {
            let mut response = client.get(*address).send().await.map_err(|e| {
                if e.is_timeout() {
                    ("请求超时".to_string(), Some("timeout"))
                } else {
                    ("网络连接失败".to_string(), Some("network_error"))
                }
            })?;
            if !response.status().is_success() {
                let status = response.status().as_u16();
                let code = if status == 429 {
                    "rate_limited"
                } else {
                    "http_error"
                };
                return Err((format!("HTTP {status}"), Some(code)));
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| {
                if e.is_timeout() {
                    ("请求超时".to_string(), Some("timeout"))
                } else {
                    ("出口响应读取失败".to_string(), Some("network_error"))
                }
            })? {
                if bytes.len() + chunk.len() > 32_768 {
                    return Err(("出口响应过大".into(), Some("response_too_large")));
                }
                bytes.extend_from_slice(&chunk);
            }
            let raw: Value = serde_json::from_slice(&bytes)
                .map_err(|_| ("出口响应格式错误".to_string(), None))?;
            let ipquery_hosting = if name == "api.ipquery.io" {
                raw["risk"]["is_datacenter"].as_bool()
            } else {
                None
            };
            let exit = parse(&raw).map_err(|e| (e, None))?;
            Ok((exit, ipquery_hosting))
        }
        .await;
        match result {
            Ok((mut exit, ipquery_hosting)) => {
                if let Some(ipq_flag) = ipquery_hosting {
                    if exit.hosting == Some(ipq_flag) {
                        exit.hosting_source = Some("ipquery".into());
                    }
                }
                let has_extra_purity = purity_services.ippure.is_some()
                    || purity_services.ripe_rir.is_some()
                    || purity_services.ripe_netinfo.is_some()
                    || purity_services.proxycheck.is_some();
                let need_ipquery_supp = exit.hosting.is_none()
                    && classification_service.is_some()
                    && prior_classification_error.is_none();
                if exit.hosting.is_none() && classification_service.is_some() {
                    if let Some(err) = prior_classification_error {
                        exit.hosting_error = Some(err.into());
                    }
                }
                let supp_handle = if need_ipquery_supp {
                    let c = client.clone();
                    let ip_s = exit.ip.clone();
                    let cls_url = classification_service.unwrap().to_string();
                    Some(tokio::spawn(async move {
                        supplement_hosting(&c, &ip_s, &cls_url).await
                    }))
                } else {
                    None
                };
                let purity_signals = if has_extra_purity {
                    if purity_services == PurityServices::production() {
                        Some(
                            probe_purity_for_ip_cached(
                                proxy,
                                &exit.ip,
                                Some(&client),
                                purity_services,
                                !use_purity_cache,
                            )
                            .await,
                        )
                    } else {
                        Some(probe_purity_with_services(&client, &exit.ip, purity_services).await)
                    }
                } else {
                    None
                };
                let supp_res = match supp_handle {
                    Some(h) => h.await.ok(),
                    None => None,
                };
                if let Some(supp) = supp_res {
                    match supp {
                        Ok(hosting) => {
                            exit.hosting = Some(hosting);
                            exit.hosting_source = Some("ipquery".into());
                        }
                        Err(error) => exit.hosting_error = Some(error.into()),
                    }
                }
                if let Some(signals) = purity_signals {
                    merge_purity_signals(&mut exit, &signals);
                }
                return Ok(exit);
            }
            Err((error, classifier_code)) => {
                if same_origin_as_classifier && prior_classification_error.is_none() {
                    prior_classification_error = classifier_code;
                }
                errors.push(format!("{name}：{error}"));
            }
        }
    }
    Err(format!(
        "出口检测未完成（{}）。请检查 TUN/代理连接后重试。",
        errors.join("；")
    ))
}
pub(crate) async fn probe_ip_via_ipquery(proxy: &str, ip: &str) -> Result<Exit, String> {
    let parsed_ip = ip
        .trim()
        .parse::<std::net::IpAddr>()
        .map_err(|_| "出口 IP 无效。".to_string())?;
    let mut client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(6));
    let normalized_proxy = super::config::normalize_reqwest_proxy(proxy);
    if !normalized_proxy.is_empty() {
        client = client.proxy(
            reqwest::Proxy::all(&normalized_proxy).map_err(|_| "代理格式无效。".to_string())?,
        );
    }
    let client = client.build().map_err(|_| "无法建立出口检查。".to_string())?;
    let mut response = client
        .get(format!("{CLASSIFICATION_SERVICE}{parsed_ip}?format=json"))
        .send()
        .await
        .map_err(|_| "网络连接失败".to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "出口响应读取失败".to_string())?
    {
        if bytes.len() + chunk.len() > 32_768 {
            return Err("出口响应过大".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut data: Value =
        serde_json::from_slice(&bytes).map_err(|_| "出口响应格式错误".to_string())?;
    if data.get("country_code").is_none() {
        if let Some(cc) = data["location"]["country_code"]
            .as_str()
            .map(str::to_string)
        {
            data["country_code"] = Value::String(cc);
        }
    }
    if let Some(returned) = data.get("ip").and_then(Value::as_str) {
        let actual = returned
            .trim()
            .parse::<std::net::IpAddr>()
            .map_err(|_| "出口响应格式错误".to_string())?;
        if actual != parsed_ip {
            return Err("出口 IP 不一致".into());
        }
    } else {
        data["ip"] = Value::String(parsed_ip.to_string());
    }
    let ipquery_hosting = data["risk"]["is_datacenter"].as_bool();
    let mut exit = parse(&data)?;
    if let Some(ipq_flag) = ipquery_hosting {
        if exit.hosting == Some(ipq_flag) {
            exit.hosting_source = Some("ipquery".into());
        }
    }
    Ok(exit)
}

async fn supplement_hosting(
    client: &reqwest::Client,
    ip: &str,
    service: &str,
) -> Result<bool, &'static str> {
    let mut response = client
        .get(format!("{service}{ip}?format=json"))
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "timeout"
            } else {
                "network_error"
            }
        })?;
    if !response.status().is_success() {
        return Err(if response.status().as_u16() == 429 {
            "rate_limited"
        } else {
            "http_error"
        });
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        if e.is_timeout() {
            "timeout"
        } else {
            "network_error"
        }
    })? {
        if bytes.len() + chunk.len() > 32_768 {
            return Err("response_too_large");
        }
        bytes.extend_from_slice(&chunk);
    }
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid_response")?;
    let expected = ip
        .parse::<std::net::IpAddr>()
        .map_err(|_| "invalid_response")?;
    let actual = data["ip"]
        .as_str()
        .and_then(|s| s.parse::<std::net::IpAddr>().ok())
        .ok_or("invalid_response")?;
    if actual != expected {
        return Err("ip_mismatch");
    }
    data["risk"]["is_datacenter"]
        .as_bool()
        .ok_or("invalid_response")
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Report {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    pub language: String,
    pub languages: Vec<String>,
    pub timezone: String,
    pub platform: String,
    pub cores: u32,
    pub user_agent: String,
    pub platform_version: String,
    pub browser_version: String,
    pub geolocation: String,
    pub exit: Option<Exit>,
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_elapsed_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webdriver: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webgl_renderer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_fingerprint_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_fingerprint_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_hints_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_hints_detail: Option<String>,
}
impl Report {
    pub fn valid(&self) -> bool {
        self.language.len() < 80
            && self.languages.len() < 20
            && self.languages.iter().all(|x| x.len() < 80)
            && self.timezone.len() < 100
            && self.platform.len() < 60
            && self.user_agent.len() < 2048
            && self.platform_version.len() < 60
            && self.browser_version.len() < 60
            && self.geolocation.len() < 30
            && self.error.len() < 1000
            && self.cores > 0
            && self.cores <= 1024
            && self
                .webrtc_reason
                .as_deref()
                .map(|reason| {
                    matches!(
                        reason,
                        "complete"
                            | "non_local_candidate"
                            | "constructor_error"
                            | "setup_error"
                            | "offer_error"
                            | "description_error"
                            | "negotiation_timeout"
                            | "gathering_timeout"
                    )
                })
                .unwrap_or(true)
            && self
                .webrtc_elapsed_ms
                .map(|elapsed| elapsed <= 120_000)
                .unwrap_or(true)
            && self
                .webrtc_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .webgl_renderer
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .tz_offset_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .media_fingerprint_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .client_hints_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .exit
                .as_ref()
                .map(|x| {
                    x.ip.parse::<std::net::IpAddr>().is_ok()
                        && [&x.country, &x.city, &x.timezone, &x.isp]
                            .iter()
                            .all(|x| x.len() < 300)
                        && x.asn.as_ref().map(|a| a.len() < 80).unwrap_or(true)
                        && x.hosting_source
                            .as_deref()
                            .map(|source| {
                                matches!(
                                    source,
                                    "ipquery" | "ippure" | "ripe" | "proxycheck" | "multi_source"
                                ) && (x.hosting.is_some()
                                    || x.is_residential.is_some()
                                    || x.is_broadcast.is_some()
                                    || x.subnet_proxy_count.is_some()
                                    || x.rir.is_some())
                            })
                            .unwrap_or(true)
                        && x.rir
                            .as_deref()
                            .map(|r| {
                                matches!(
                                    r,
                                    "ARIN" | "RIPE" | "RIPENCC" | "APNIC" | "LACNIC" | "AFRINIC"
                                )
                            })
                            .unwrap_or(true)
                        && x.subnet_proxy_count
                            .map(|count| count <= 65_535)
                            .unwrap_or(true)
                        && x.fraud_score.map(|score| score <= 100).unwrap_or(true)
                        && x.hosting_error
                            .as_deref()
                            .map(|error| {
                                x.hosting.is_none()
                                    && matches!(
                                        error,
                                        "rate_limited"
                                            | "timeout"
                                            | "http_error"
                                            | "network_error"
                                            | "invalid_response"
                                            | "ip_mismatch"
                                            | "response_too_large"
                                    )
                            })
                            .unwrap_or(true)
                })
                .unwrap_or(true)
    }
}
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
    ResidentialIsp,
    Hosting,
    Unknown,
}

pub(crate) fn parse_asn_number(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let rest = super::config::strip_prefix_ascii_ci(s, "as").unwrap_or(s);
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u32>().ok()
    }
}

fn contains_ascii_word(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || nbytes.len() > bytes.len() {
        return false;
    }
    for start in 0..=(bytes.len() - nbytes.len()) {
        if &bytes[start..start + nbytes.len()] == nbytes {
            let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let next_idx = start + nbytes.len();
            let next_ok = next_idx == bytes.len() || !bytes[next_idx].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                return true;
            }
        }
    }
    false
}

const HOSTING_ASNS: &[u32] = &[
    174,    // Cogent
    906,    // DMIT
    1299,   // Arelion / Twelve99 / Telia Carrier (Tier-1 backbone)
    2914,   // NTT America / NTT Global IP Network (Tier-1 backbone)
    3214,   // xTom
    3257,   // GTT Communications (Tier-1 backbone)
    3356,   // Lumen / Level 3 (Tier-1 backbone)
    3491,   // PCCW Global (Tier-1 / commercial transit)
    4785,   // xTom
    6453,   // Tata Communications (Tier-1 backbone)
    6762,   // Telecom Italia Sparkle / Seabone (Tier-1 backbone)
    6939,   // Hurricane Electric
    8068,   // Microsoft
    8075,   // Microsoft Azure
    8100,   // QuadraNet
    8987,   // Amazon AWS
    9002,   // RETN (commercial transit backbone)
    9009,   // M247
    11854,  // Internap
    11878,  // Tzulo
    12876,  // Scaleway / Online S.A.S.
    13335,  // Cloudflare
    14061,  // DigitalOcean
    14618,  // Amazon AWS
    15169,  // Google Cloud (distinct from Google Fiber AS16591)
    16265,  // Leaseweb
    16276,  // OVH
    16509,  // Amazon AWS
    16625,  // Akamai
    20473,  // Vultr / Choopa / The Constant Company
    20940,  // Akamai
    21859,  // Zenlayer
    24940,  // Hetzner
    25820,  // IT7 Networks / Bandwagon
    28753,  // Leaseweb
    30633,  // Leaseweb US
    31898,  // Oracle Cloud
    32097,  // Wholesale Internet
    33387,  // Nocix
    35916,  // Multacom
    36007,  // Kamatera
    36351,  // HostPapa
    36352,  // ColoCrossing / Velocity Servers
    37963,  // Alibaba / Aliyun
    38895,  // Amazon AWS
    40021,  // Contabo
    40065,  // CeraNetworks
    40676,  // Psychz
    42708,  // GleSYS
    45090,  // Tencent
    45102,  // Alibaba Cloud
    46844,  // Sharktech
    47583,  // Hostinger
    51167,  // Contabo
    53667,  // FranTech / BuyVM
    54113,  // Fastly
    54290,  // Hostwinds
    54574,  // DMIT
    60068,  // Datacamp / CDN77
    60781,  // Leaseweb
    62567,  // DigitalOcean
    63949,  // Linode / Akamai Connected Cloud
    132203, // Tencent Cloud
    202053, // UpCloud
    209242, // Cloudflare
    212238, // Datacamp
    213230, // Hetzner
    396982, // Google Cloud
    398101, // RackNerd / Sharktech
    398493, // Hostwinds
];

const RESIDENTIAL_ASNS: &[u32] = &[
    209,    // CenturyLink / Quantum Fiber / Qwest
    577,    // Bell Canada
    701,    // Verizon / Fios / MCI residential
    812,    // Rogers
    852,    // Telus
    2516,   // KDDI
    2527,   // So-net
    2856,   // BT (British Telecom)
    3215,   // Orange
    3320,   // Deutsche Telekom
    3462,   // Chunghwa Telecom / HiNet
    3758,   // Singtel
    4181,   // TDS Telecom
    4657,   // StarHub
    4713,   // NTT OCN
    4760,   // HKT / PCCW / Netvigator
    5089,   // Virgin Media
    5607,   // Sky Broadband
    5650,   // Frontier Communications
    6079,   // RCN / RCN Corporation / Astound Broadband
    6128,   // Cablevision / Optimum / Altice USA
    6167,   // Verizon Cellco
    6389,   // BellSouth / AT&T
    7015,   // Comcast
    7016,   // Comcast
    7018,   // AT&T / SBC
    7029,   // Windstream / Kinetic
    7473,   // Singtel
    7843,   // Time Warner Cable / Spectrum / Grande
    7922,   // Comcast Cable / Xfinity
    8047,   // GCI Communications
    9269,   // HKBN
    9506,   // Singtel
    10796,  // Charter / Spectrum
    10910,  // Altafiber / Cincinnati Bell
    11232,  // Midco
    11351,  // Charter / Spectrum
    11404,  // Wave Broadband / Astound
    11426,  // Charter / Spectrum
    11427,  // Charter / Spectrum
    11492,  // Sparklight / Cable One
    11858,  // Hawaiian Telcom
    12083,  // WideOpenWest / WOW! / Knology
    12271,  // Charter / Spectrum
    12322,  // Free SAS
    13630,  // Armstrong
    13977,  // Consolidated Communications / Fidium
    14593,  // Starlink
    14654,  // Ting Fiber
    16591,  // Google Fiber (residential FTTH, distinct from Google Cloud)
    17676,  // SoftBank Broadband
    19108,  // Suddenlink / Optimum / Grande
    20001,  // Charter / Spectrum
    20055,  // Ziply Fiber
    20057,  // AT&T Mobility / Broadband
    20115,  // Charter / Spectrum
    21707,  // Breezeline / Atlantic Broadband
    21928,  // T-Mobile USA
    22394,  // Cellco / Verizon Wireless
    22561,  // CenturyLink
    22773,  // Cox Communications
    30036,  // Mediacom
    30600,  // Metronet
    33363,  // Bright House / Spectrum
    33651,  // Comcast
    33657,  // Comcast
    33668,  // Comcast
    40127,  // Brightspeed
    46375,  // Sonic.net
    394925, // Starry
];

pub fn has_rir_geo_conflict(country: &str, rir: Option<&str>) -> bool {
    let Some(norm_rir) = rir.and_then(normalize_rir) else {
        return false;
    };
    let cc = country.trim().to_ascii_uppercase();
    if cc.len() != 2 {
        return false;
    }
    let expected = match cc.as_str() {
        "US" | "CA" => Some("ARIN"),
        "GB" | "UK" | "DE" | "FR" | "NL" | "IE" | "ES" | "IT" | "SE" | "NO" | "FI" | "DK"
        | "CH" | "AT" | "BE" | "PL" | "CZ" | "PT" | "RO" | "BG" | "GR" | "HU" | "SK" | "HR"
        | "SI" | "LT" | "LV" | "EE" | "LU" | "IS" | "UA" | "TR" | "IL" | "AE" => Some("RIPE"),
        "JP" | "SG" | "AU" | "NZ" | "TW" | "KR" | "HK" | "MO" | "CN" | "MY" | "TH" | "VN"
        | "ID" | "PH" | "IN" => Some("APNIC"),
        "BR" | "MX" | "AR" | "CL" | "CO" | "PE" | "UY" | "EC" | "VE" | "CR" | "PA" => {
            Some("LACNIC")
        }
        "ZA" | "NG" | "KE" | "EG" | "MA" | "GH" | "TZ" => Some("AFRINIC"),
        _ => None,
    };
    expected.is_some_and(|exp| exp != norm_rir.as_str())
}

pub fn is_hard_datacenter_exit(exit: &Exit) -> bool {
    let asn_num = parse_asn_number(exit.asn.as_deref()).or_else(|| parse_asn_number(Some(&exit.isp)));
    if let Some(num) = asn_num {
        if HOSTING_ASNS.contains(&num) {
            return true;
        }
    }
    let text = format!(
        " {} {} ",
        exit.isp.to_ascii_lowercase(),
        exit.asn.as_deref().unwrap_or("").to_ascii_lowercase()
    );
    let is_google_fiber = asn_num == Some(16591) || text.contains("google fiber") || contains_ascii_word(&text, "gfiber");
    const WORD_KEYWORDS: [&str; 20] = [
        "aws", "gcp", "azure", "ovh", "m247", "vps", "idc", "xtom", "dmit", "cera", "kurun",
        "nocix", "buyvm", "v.ps", "tzulo", "cogent", "ec2", "ipxo", "netutils", "abuseradar",
    ];
    const SUBSTRING_KEYWORDS: [&str; 45] = [
        "amazon",
        "google cloud",
        "microsoft",
        "digitalocean",
        "linode",
        "akamai",
        "vultr",
        "choopa",
        "constant company",
        "hetzner",
        "contabo",
        "leaseweb",
        "datacamp",
        "cdn77",
        "cloudflare",
        "fastly",
        "oracle cloud",
        "ibm cloud",
        "alibaba",
        "aliyun",
        "tencent",
        "zenlayer",
        "sharktech",
        "multacom",
        "psychz",
        "quadranet",
        "colocrossing",
        "velocity servers",
        "hurricane electric",
        "hostpapa",
        "hostinger",
        "scaleway",
        "online s.a.s",
        "upcloud",
        "kamatera",
        "bandwagon",
        "it7 networks",
        "hostwinds",
        "racknerd",
        "wholesale internet",
        "internet utilities",
        "data center",
        "cloud network",
        "hosting network",
        "dedicated network",
    ];
    const EXTRA_KEYWORDS: [&str; 11] = [
        "frantech",
        "cloudie",
        "ceranetworks",
        "datacenter",
        "hosting",
        "colocation",
        "softlayer",
        "glesys",
        "internap",
        "server",
        "servers",
    ];
    if WORD_KEYWORDS.iter().any(|kw| contains_ascii_word(&text, kw))
        || SUBSTRING_KEYWORDS.iter().any(|kw| contains_ascii_word(&text, kw))
        || EXTRA_KEYWORDS.iter().any(|kw| contains_ascii_word(&text, kw))
    {
        return true;
    }
    if !is_google_fiber && text.contains("google llc") {
        return true;
    }
    exit.hosting == Some(true)
}

pub fn exit_purity_risk_reason(exit: &Exit) -> Option<&'static str> {
    if exit.is_broadcast == Some(true) {
        return Some("broadcast");
    }
    if exit.is_residential == Some(false) {
        return Some("non_residential");
    }
    if exit.subnet_proxy_count.is_some_and(|n| n > 0) {
        return Some("dirty_subnet");
    }
    if has_rir_geo_conflict(&exit.country, exit.rir.as_deref()) {
        return Some("rir_geo_mismatch");
    }
    if is_hard_datacenter_exit(exit) {
        return Some("hosting");
    }
    None
}

pub fn is_hosting_exit(exit: &Exit) -> bool {
    exit_purity_risk_reason(exit).is_some()
}

pub fn is_residential_isp_exit(exit: &Exit) -> bool {
    if is_hosting_exit(exit) {
        return false;
    }
    let asn_num = parse_asn_number(exit.asn.as_deref()).or_else(|| parse_asn_number(Some(&exit.isp)));
    let text = format!(" {} ", exit.isp.to_ascii_lowercase());
    if text.contains("verizon-business") || text.contains("verizon business") {
        let is_fios_dba = asn_num == Some(701)
            && (text.contains("mci communications") || contains_ascii_word(&text, "fios"));
        if !is_fios_dba {
            return false;
        }
    }
    if let Some(num) = asn_num {
        if RESIDENTIAL_ASNS.contains(&num) {
            return true;
        }
    }
    const RES_WORDS: &[&str] = &[
        "rcn",
        "astound",
        "comcast",
        "xfinity",
        "charter",
        "spectrum",
        "fios",
        "cellco",
        "cox",
        "optimum",
        "altice",
        "cablevision",
        "suddenlink",
        "frontier",
        "centurylink",
        "qwest",
        "windstream",
        "kinetic",
        "mediacom",
        "breezeline",
        "wideopenwest",
        "knology",
        "sparklight",
        "ziply",
        "fidium",
        "brightspeed",
        "midco",
        "midcontinent",
        "armstrong",
        "altafiber",
        "metronet",
        "starry",
        "hinet",
        "chunghwa",
        "netvigator",
        "hkbn",
        "hkt",
        "kddi",
        "softbank",
        "ocn",
        "singtel",
        "starhub",
        "rogers",
        "telus",
        "starlink",
    ];
    const RES_PHRASES: &[&str] = &[
        "rcn corporation",
        "rcn telecom",
        "astound broadband",
        "wave broadband",
        "grande communications",
        "time warner cable",
        "bright house",
        "at&t",
        "at & t",
        "att internet",
        "att services",
        "att mobility",
        "bellsouth",
        "sbc internet",
        "verizon fios",
        "quantum fiber",
        "atlantic broadband",
        "wow! internet",
        "cable one",
        "google fiber",
        "sonic.net",
        "sonic telecom",
        "consolidated communications",
        "tds telecom",
        "cincinnati bell",
        "ting fiber",
        "ting internet",
        "hawaiian telcom",
        "gci communications",
        "gci communication",
        "general communication",
        "mci communications",
        "t-mobile",
        "ntt communications",
        "ntt docomo",
        "ntt ocn",
        "so-net",
        "british telecom",
        "bt group",
        "virgin media",
        "sky broadband",
        "sky uk",
        "deutsche telekom",
        "orange s.a.",
        "orange sa",
        "free sas",
        "proxad",
        "bell canada",
    ];
    RES_WORDS.iter().any(|kw| contains_ascii_word(&text, kw))
        || RES_PHRASES.iter().any(|kw| contains_ascii_word(&text, kw))
}

pub fn is_confirmed_residential_exit(exit: &Exit) -> bool {
    !is_hosting_exit(exit) && (exit.is_residential == Some(true) || is_residential_isp_exit(exit))
}

#[cfg(test)]
pub fn classify_exit(exit: &Exit) -> ExitKind {
    if is_hosting_exit(exit) {
        ExitKind::Hosting
    } else if is_confirmed_residential_exit(exit) {
        ExitKind::ResidentialIsp
    } else {
        ExitKind::Unknown
    }
}

fn canonical_residential_alias(isp_lower: &str, asn_num: Option<u32>) -> Option<&'static str> {
    if (asn_num == Some(6079) || contains_ascii_word(isp_lower, "rcn"))
        && !isp_lower.contains("astound")
    {
        return Some("Astound Broadband");
    }
    if (asn_num == Some(11404) || isp_lower.contains("wave broadband"))
        && !isp_lower.contains("astound")
    {
        return Some("Astound");
    }
    if asn_num == Some(7922) && isp_lower.contains("comcast") && !isp_lower.contains("xfinity") {
        return Some("Xfinity");
    }
    if matches!(asn_num, Some(20115 | 10796 | 11351 | 11426 | 11427 | 12271 | 20001 | 33363))
        && (isp_lower.contains("charter") || isp_lower.contains("time warner") || isp_lower.contains("bright house"))
        && !isp_lower.contains("spectrum")
    {
        return Some("Spectrum");
    }
    if asn_num == Some(701)
        && isp_lower.contains("verizon")
        && !isp_lower.contains("fios")
        && !isp_lower.contains("verizon-business")
        && (!isp_lower.contains("verizon business") || isp_lower.contains("mci communications"))
    {
        return Some("Fios");
    }
    None
}

pub fn format_exit_isp_label(exit: &Exit) -> String {
    let base = exit.isp.trim();
    let asn_clean = exit
        .asn
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let asn_num = parse_asn_number(asn_clean).or_else(|| parse_asn_number(Some(base)));
    let padded_lower = format!(" {} ", base.to_ascii_lowercase());
    let alias = if is_hosting_exit(exit) {
        None
    } else {
        canonical_residential_alias(&padded_lower, asn_num)
    };
    let has_asn_in_base = asn_clean.is_some_and(|a| {
        base.to_ascii_uppercase()
            .contains(&a.to_ascii_uppercase())
    });

    if base.is_empty() {
        return match (alias, asn_clean) {
            (Some(al), Some(a)) => format!("{al} ({a})"),
            (Some(al), None) => al.to_string(),
            (None, Some(a)) => a.to_string(),
            (None, None) => String::new(),
        };
    }

    let formatted = match (alias, asn_clean.filter(|_| !has_asn_in_base)) {
        (Some(al), Some(a)) => format!("{base} ({al} · {a})"),
        (Some(al), None) => format!("{base} ({al})"),
        (None, Some(a)) => format!("{base} ({a})"),
        (None, None) => base.to_string(),
    };
    if formatted.len() < 280 {
        formatted
    } else {
        base.to_string()
    }
}

fn same_chromium_branch_version(reported: &str, engine_version: &str) -> bool {
    let parse_four = |s: &str| -> Option<(u32, u32, u32, u32)> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.len() != 4 {
            return None;
        }
        Some((
            parts[0].parse().ok()?,
            parts[1].parse().ok()?,
            parts[2].parse().ok()?,
            parts[3].parse().ok()?,
        ))
    };
    match (parse_four(reported), parse_four(engine_version)) {
        (Some((ma, mi, ba, _)), Some((mb, mib, bb, _))) => ma == mb && mi == mib && ba == bb,
        _ => false,
    }
}

pub(crate) fn browser_version_matches_engine(reported: &str, engine_version: &str) -> bool {
    let rep = reported.trim();
    let eng = engine_version.trim();
    !rep.is_empty() && !eng.is_empty() && (rep == eng || same_chromium_branch_version(rep, eng))
}

pub(crate) fn platform_version_matches_machine(
    machine: &super::config::Machine,
    reported_platform_version: &str,
) -> bool {
    if machine.platform == "linux" {
        return true;
    }
    if reported_platform_version == machine.version {
        return true;
    }
    if machine.platform.eq_ignore_ascii_case("windows") {
        if let Some(expected_ua_ver) =
            super::config::windows_ua_platform_version(&machine.version)
        {
            return reported_platform_version.trim() == expected_ua_ver;
        }
    }
    false
}

pub fn apply_builtin_classification(exit: &mut Exit) {
    if is_hosting_exit(exit) {
        exit.hosting = Some(true);
        exit.hosting_error = None;
        exit.isp = format_exit_isp_label(exit);
    } else if is_confirmed_residential_exit(exit) {
        if exit.hosting.is_none() {
            exit.hosting = Some(false);
            exit.hosting_error = None;
        }
        exit.isp = format_exit_isp_label(exit);
    }
}
#[derive(Serialize)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: &'static str,
    pub detail: String,
}
pub fn checks(
    machine: &super::config::Machine,
    config: &super::config::Config,
    report: Option<&Report>,
    host: Option<&Exit>,
    version: &str,
) -> Vec<Check> {
    let check = |id, title, ok: Option<bool>, detail: String| Check {
        id,
        title,
        status: match ok {
            Some(true) => "ok",
            Some(false) => "mismatch",
            None => "pending",
        },
        detail,
    };
    let target = config.region(machine);
    vec![
        check(
            "exit.target-country",
            "目标地区网络出口",
            target
                .zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(r, x)| x.country == r.country),
            report
                .and_then(|r| r.exit.as_ref())
                .map(|x| {
                    format!(
                        "目标：{}；实际：{} · {} · {} · {}",
                        target.map(|r| r.label).unwrap_or("自定义组合，未确定国家"),
                        x.country,
                        x.ip,
                        x.city,
                        x.isp
                    )
                })
                .unwrap_or("需要打开浏览器实测出口。".into()),
        ),
        check(
            "exit.machine-match",
            "浏览器与机器出口",
            host.zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(a, b)| a.ip == b.ip),
            host.map(|x| format!("上次检测的机器出口：{}", x.ip))
                .unwrap_or("点击检测机器出口；配置代理不等于已核验。".into()),
        ),
        check(
            "environment.timezone",
            "时区一致",
            report
                .zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(r, e)| {
                    r.timezone == config.timezone(machine)
                        && r.timezone == machine.timezone
                        && r.timezone == e.timezone
                }),
            format!(
                "本机：{}；浏览器：{}；出口：{}",
                machine.timezone,
                report.map(|x| x.timezone.as_str()).unwrap_or("待测"),
                report
                    .and_then(|x| x.exit.as_ref())
                    .map(|x| x.timezone.as_str())
                    .unwrap_or("待测")
            ),
        ),
        check(
            "environment.language-region",
            "目标语言与系统区域",
            target.zip(report).and_then(|(target, r)| {
                let language = config.language(machine);
                let first = machine.languages.first()?;
                if machine.locale_country.is_empty() || first.is_empty() || r.language.is_empty() {
                    return None;
                }
                Some(
                    r.language == language
                        && (first == &language
                            || first.starts_with(&format!("{language}-"))
                            || (config.follow_machine && first == "en" && language == "en-US"))
                        && machine.locale_country == target.country,
                )
            }),
            format!(
                "机器：{} / {}；浏览器：{}",
                machine.languages.join(" → "),
                machine.locale,
                report.map(|x| x.language.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "device.platform-cpu",
            "真实设备与 CPU",
            report.map(|r| {
                let platform = r.platform.to_lowercase();
                (match machine.platform.as_str() {
                    "windows" => platform == "win32",
                    "linux" => platform.contains("linux"),
                    _ => platform.contains("mac"),
                }) && r.cores == machine.cores
                    && platform_version_matches_machine(machine, &r.platform_version)
            }),
            format!(
                "本机：{} {} · {} 核；网页上报：{} · {} 核",
                match machine.platform.as_str() {
                    "windows" => "Windows",
                    "macos" => "macOS",
                    "linux" => "Linux",
                    other => other,
                },
                super::config::ua_platform_version_for_machine(machine),
                machine.cores,
                report
                    .map(|x| x.platform_version.as_str())
                    .unwrap_or("待测"),
                report.map(|x| x.cores.to_string()).unwrap_or("待测".into())
            ),
        ),
        check(
            "browser.version",
            "浏览器版本",
            report.map(|r| browser_version_matches_engine(&r.browser_version, version)),
            format!(
                "引擎：{version}；实测：{}",
                report.map(|x| x.browser_version.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "privacy.geolocation",
            "地理位置关闭",
            report.and_then(|r| {
                if r.geolocation != "denied" {
                    Some(false)
                } else {
                    machine.location_enabled.map(|enabled| !enabled)
                }
            }),
            format!(
                "机器定位：{}；网页权限：{}",
                match machine.location_enabled {
                    Some(true) => "开启",
                    Some(false) => "关闭",
                    None => "尚未核验",
                },
                report.map(|x| x.geolocation.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "probe.graphics-webdriver",
            "真实图形与字体",
            report
                .filter(|r| r.schema_version == Some(1))
                .and_then(|r| r.graphics_ok.map(|g| g && r.webdriver != Some(true))),
            if let Some(renderer) = report
                .and_then(|r| r.webgl_renderer.as_deref())
                .filter(|s| !s.is_empty())
            {
                format!(
                    "硬件渲染：{renderer}；webdriver：{}",
                    if report.and_then(|r| r.webdriver) == Some(true) {
                        "暴露"
                    } else {
                        "已隐藏"
                    }
                )
            } else if config.native_graphics {
                "已配置使用真实字体、GPU、音频、Canvas 与布局；读数尚未独立核验。".into()
            } else {
                "Canvas 与布局矩形使用稳定种子；不作为机器完全一致。".into()
            },
        ),
        check(
            "probe.webrtc-local-candidates",
            "WebRTC 本地候选观察",
            report
                .filter(|r| r.schema_version == Some(1))
                .and_then(|r| r.webrtc_ok),
            if let Some(detail) = report
                .and_then(|r| r.webrtc_detail.as_deref())
                .filter(|s| !s.is_empty())
            {
                if detail.starts_with("无 STUN") {
                    detail.to_string()
                } else {
                    format!("无 STUN 的短时本地候选观察；不覆盖 DNS 或公网 STUN：{detail}")
                }
            } else {
                "尚无完整的本地候选观察；此项不测 DNS 或公网 STUN。".into()
            },
        ),
        check(
            "exit.provider-probes",
            "防封特征与出口纯净度",
            report.and_then(|r| {
                let exit = r.exit.as_ref()?;
                let isp_ok = if is_hosting_exit(exit) {
                    Some(false)
                } else if is_confirmed_residential_exit(exit) {
                    Some(true)
                } else {
                    None
                };
                let probes_ok = if r.schema_version != Some(1) {
                    None
                } else if [r.tz_offset_ok, r.media_fingerprint_ok, r.client_hints_ok]
                    .contains(&Some(false))
                {
                    Some(false)
                } else if r.tz_offset_ok == Some(true)
                    && r.media_fingerprint_ok == Some(true)
                    && r.client_hints_ok == Some(true)
                {
                    Some(true)
                } else {
                    None
                };
                match (isp_ok, probes_ok) {
                    (Some(false), _) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                }
            }),
            if let Some(r) = report {
                if let Some(exit) = r.exit.as_ref() {
                    let isp_tag = match exit_purity_risk_reason(exit) {
                        Some("broadcast") => "广播/租赁 IP（高风控）".to_string(),
                        Some("non_residential") => "非住宅/商业 IP（高风控）".to_string(),
                        Some("dirty_subnet") => format!(
                            "同网段共享代理（{} 台，高风控）",
                            exit.subnet_proxy_count.unwrap_or(1)
                        ),
                        Some("rir_geo_mismatch") => format!(
                            "RIR（{}）与地区（{}）冲突（高风控）",
                            exit.rir.as_deref().unwrap_or("?"),
                            exit.country
                        ),
                        Some(_) => "IDC 机房 / 骨干中转（高风控）".to_string(),
                        None if is_confirmed_residential_exit(exit) => "住宅宽带 ISP".to_string(),
                        None if exit.hosting == Some(false) => {
                            "单源未标机房，未获多源住宅确认（建议复核）".to_string()
                        }
                        None => "运营商未知".to_string(),
                    };
                    let probes_tag = if r.tz_offset_ok == Some(false)
                        || r.media_fingerprint_ok == Some(false)
                        || r.client_hints_ok == Some(false)
                    {
                        "部分防封探针异常"
                    } else if r.tz_offset_ok == Some(true)
                        && r.media_fingerprint_ok == Some(true)
                        && r.client_hints_ok == Some(true)
                    {
                        "时区偏移 / Canvas / 音频 / UA-CH 已核验正常"
                    } else {
                        "时区偏移 / Canvas / UA-CH 待核验或正常"
                    };
                    format!("出口属性：{isp_tag}；探针：{probes_tag}")
                } else {
                    "等待出口与防封探针实测结果。".into()
                }
            } else {
                "内建 ISP 纯净度、时区偏移、Canvas/音频与 UA-CH 深度核验；打开浏览器实测。".into()
            },
        ),
    ]
}

#[cfg(test)]
mod purity_cache_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn purity_cache_coalesces_loopback_schemes_and_bypass_cache_forces_refresh() {
        let hits = Arc::new(AtomicUsize::new(0));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let hits_srv = hits.clone();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                hits_srv.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let body = r#"{"isResidential":true,"isBroadcast":false,"fraudScore":5}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let ippure_url = format!("http://{addr}/ippure");
        let services = PurityServices {
            classification: None,
            ippure: Some(&ippure_url),
            ripe_rir: None,
            ripe_netinfo: None,
            proxycheck: None,
        };
        let test_ip = format!("198.51.100.{}", (std::process::id() % 200) + 10);
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        // 1st call via http://127.0.0.1:7899 populates cache (1 hit).
        let s1 = rt.block_on(probe_purity_for_ip_cached(
            "http://127.0.0.1:7899",
            &test_ip,
            Some(&client),
            services,
            false,
        ));
        assert_eq!(s1.is_residential, Some(true));
        assert_eq!(s1.sources_responded, 1);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // 2nd call via socks5://localhost:7899 hits the SAME loopback cache key -> 0 extra upstream requests!
        let s2 = rt.block_on(probe_purity_for_ip_cached(
            "socks5://localhost:7899",
            &test_ip,
            Some(&client),
            services,
            false,
        ));
        assert_eq!(s2.is_residential, Some(true));
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // 3rd call with bypass_cache = true (probe_fresh) MUST re-query upstream (2nd hit).
        let s3 = rt.block_on(probe_purity_for_ip_cached(
            "http://127.0.0.1:7899",
            &test_ip,
            Some(&client),
            services,
            true,
        ));
        assert_eq!(s3.is_residential, Some(true));
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        server.join().unwrap();
    }

    #[test]
    fn purity_bypass_cache_does_not_block_behind_inflight_cached_probe() {
        let slow_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let slow_addr = slow_listener.local_addr().unwrap();
        let fast_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let fast_addr = fast_listener.local_addr().unwrap();

        let (slow_accepted_tx, slow_accepted_rx) = std::sync::mpsc::channel::<()>();
        let (release_slow_tx, release_slow_rx) = std::sync::mpsc::channel::<()>();

        let slow_server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = slow_listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = slow_accepted_tx.send(());
                let _ = release_slow_rx.recv_timeout(Duration::from_secs(5));
                let body = r#"{"isResidential":false,"isBroadcast":false,"fraudScore":80}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let fast_server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = fast_listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let body = r#"{"isResidential":true,"isBroadcast":false,"fraudScore":3}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let test_ip = format!("198.51.100.{}", ((std::process::id() + 77) % 180) + 10);
        let slow_url = format!("http://{slow_addr}/ippure");
        let fast_url = format!("http://{fast_addr}/ippure");
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let slow_client = client.clone();
            let slow_ip = test_ip.clone();
            let slow_handle = tokio::spawn(async move {
                let services = PurityServices {
                    classification: None,
                    ippure: Some(&slow_url),
                    ripe_rir: None,
                    ripe_netinfo: None,
                    proxycheck: None,
                };
                probe_purity_for_ip_cached(
                    "http://127.0.0.1:7905",
                    &slow_ip,
                    Some(&slow_client),
                    services,
                    false,
                )
                .await
            });

            // Wait until the slow cached probe holds the per-key mutex while awaiting HTTP response.
            slow_accepted_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("slow probe never reached server");

            let fast_services = PurityServices {
                classification: None,
                ippure: Some(&fast_url),
                ripe_rir: None,
                ripe_netinfo: None,
                proxycheck: None,
            };
            // bypass_cache = true MUST complete immediately without blocking behind slow_handle's mutex!
            let fresh = tokio::time::timeout(
                Duration::from_secs(2),
                probe_purity_for_ip_cached(
                    "socks5://localhost:7905",
                    &test_ip,
                    Some(&client),
                    fast_services,
                    true,
                ),
            )
            .await
            .expect("probe_fresh (bypass_cache=true) starved behind in-flight cached probe mutex");
            assert_eq!(fresh.is_residential, Some(true));
            assert_eq!(fresh.sources_responded, 1);

            let _ = release_slow_tx.send(());
            let slow_res = slow_handle.await.unwrap();
            assert_eq!(slow_res.is_residential, Some(false));
        });

        slow_server.join().unwrap();
        fast_server.join().unwrap();
    }
}
