// [INPUT]: 冻结的显式代理（SOCKS 自动升级 socks5h/socks4a 锁远程 DNS）、多源 HTTPS 地理服务（ipquery.io / ipinfo.io / api.ip.sb / get.geojs.io / ipwho.is）、并发多源验纯服务（my.ippure.com / stat.ripe.net RIR+network-info / proxycheck.io / api.ipquery.io）、Cloudflare trace 轻量国家探针与版本化浏览器观测。
// [OUTPUT]: 正交四模块门面（`trace` 轻量国家/IP 探针、`purity` 4 源并发验纯/15s 合流缓存与词边界 ISP/ASN/RIR 分类器、`report` 浏览器观测验证与核验投影）与全部公共类型统一导出，保持外部签名 100% 兼容。
// [POS]: 环境核验模块门面；WebRTC 仅为无 STUN 本地候选观察，不证明 DNS 或公网 STUN 状态。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
mod purity;
mod report;
mod trace;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub const SERVICES: &[&str] = crate::generated_specs::GEOIP_SERVICES;
pub const CLASSIFICATION_SERVICE: &str = crate::generated_specs::PURITY_CLASSIFICATION_SERVICE;
pub const IPPURE_SERVICE: &str = crate::generated_specs::PURITY_IPPURE_SERVICE;
pub const RIPE_RIR_SERVICE: &str = crate::generated_specs::PURITY_RIPE_RIR_SERVICE;
pub const RIPE_NETINFO_SERVICE: &str = crate::generated_specs::PURITY_RIPE_NETINFO_SERVICE;
pub const PROXYCHECK_SERVICE: &str = crate::generated_specs::PURITY_PROXYCHECK_SERVICE;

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

fn build_probe_client(
    proxy: &str,
    connect_secs: u64,
    timeout_secs: u64,
) -> Result<reqwest::Client, String> {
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

pub async fn probe(proxy: &str) -> Result<Exit, String> {
    purity::probe_with_purity_services_mode(proxy, SERVICES, PurityServices::production(), true)
        .await
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) async fn probe_fresh(proxy: &str) -> Result<Exit, String> {
    purity::probe_with_purity_services_mode(proxy, SERVICES, PurityServices::production(), false)
        .await
}

pub(crate) use purity::{
    apply_builtin_classification, exit_purity_risk_reason, is_confirmed_residential_exit,
    is_hosting_exit, merge_purity_signals, normalize_rir, parse_asn_number, probe_ip_via_ipquery,
    probe_purity_for_ip,
};
#[cfg(test)]
pub(crate) use purity::{
    classify_exit, format_exit_isp_label, is_hard_datacenter_exit, probe_urls,
    probe_with_classification, probe_with_purity_services, ExitKind,
};

pub(crate) use report::{checks, Check, Report};
#[cfg(test)]
pub(crate) use report::{browser_version_matches_engine, platform_version_matches_machine};

pub(crate) use trace::{parse, probe_country_fast, probe_exit_trace, ExitTrace};
#[cfg(test)]
pub(super) use trace::{parse_trace_exit, probe_country_with_urls};
