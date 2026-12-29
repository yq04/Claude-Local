// [INPUT]: 代理字符串、Cloudflare `/cdn-cgi/trace` 与 5 源 GeoIP HTTPS 端点。
// [OUTPUT]: 轻量出口国家/IP 探针（`probe_exit_trace`、`probe_country_fast`、`parse`），零 4 源验纯 API 依赖。
// [POS]: `browser/network` 子模块：供断路器后台轮询、启动预检与解警复核使用的低延迟出口探针。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
use super::{
    apply_builtin_classification, build_probe_client, normalize_rir, parse_asn_value, Exit,
    SERVICES,
};
use crate::generated_specs::COUNTRY_TRACE_URLS;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExitTrace {
    pub country: String,
    pub ip: Option<String>,
}

fn split_leading_asn(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.len() < 4 {
        return None;
    }
    let after_prefix = super::super::config::strip_prefix_ascii_ci(trimmed, "AS")?;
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

pub(crate) fn parse_trace_exit(body: &str) -> Option<ExitTrace> {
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

async fn probe_plain_geo_services(proxy: &str, geo_services: &[&str]) -> Result<Exit, String> {
    let client = build_probe_client(proxy, 5, 8)?;
    let mut errors = Vec::new();
    for address in geo_services {
        let name = reqwest::Url::parse(address)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let outcome: Result<Exit, String> = async {
            let mut response = client.get(*address).send().await.map_err(|e| {
                if e.is_timeout() {
                    "请求超时".to_string()
                } else {
                    "网络连接失败".to_string()
                }
            })?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status().as_u16()));
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| {
                if e.is_timeout() {
                    "请求超时".to_string()
                } else {
                    "出口响应读取失败".to_string()
                }
            })? {
                if bytes.len() + chunk.len() > 32_768 {
                    return Err("出口响应过大".into());
                }
                bytes.extend_from_slice(&chunk);
            }
            let raw: Value =
                serde_json::from_slice(&bytes).map_err(|_| "出口响应格式错误".to_string())?;
            parse(&raw)
        }
        .await;
        match outcome {
            Ok(exit) => return Ok(exit),
            Err(err) => errors.push(format!("{name}：{err}")),
        }
    }
    Err(format!(
        "出口检测未完成（{}）。请检查 TUN/代理连接后重试。",
        errors.join("；")
    ))
}

pub(crate) async fn probe_exit_trace(proxy: &str) -> Result<ExitTrace, String> {
    probe_exit_trace_with_urls(proxy, COUNTRY_TRACE_URLS, SERVICES).await
}

/// Lightweight country & IP exit probe for kill-switch recovery and preflight paths:
/// uses Cloudflare trace first (zero 4-source purity/ISP API fan-out) and falls back to
/// plain 5-source GeoIP without invoking ipquery/ippure/RIPE/proxycheck purity APIs.
pub(crate) async fn probe_country_fast(proxy: &str) -> Result<Exit, String> {
    let trace = probe_exit_trace_with_urls(proxy, COUNTRY_TRACE_URLS, SERVICES).await?;
    Ok(Exit {
        ip: trace.ip.unwrap_or_default(),
        country: trace.country,
        ..Exit::default()
    })
}

pub(crate) async fn probe_exit_trace_with_urls(
    proxy: &str,
    trace_urls: &[&str],
    geo_services: &[&str],
) -> Result<ExitTrace, String> {
    let normalized_proxy = super::super::config::normalize_reqwest_proxy(proxy);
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
    probe_plain_geo_services(proxy, geo_services)
        .await
        .map(|e| ExitTrace {
            country: e.country,
            ip: (!e.ip.trim().is_empty()).then_some(e.ip),
        })
}

#[cfg(test)]
pub(crate) async fn probe_country_with_urls(
    proxy: &str,
    trace_urls: &[&str],
    geo_services: &[&str],
) -> Result<String, String> {
    probe_exit_trace_with_urls(proxy, trace_urls, geo_services)
        .await
        .map(|trace| trace.country)
}
