// [INPUT]: 出口 IP、代理与 4 源并发验纯端点（ippure / RIPE RIR & netinfo / proxycheck / ipquery）。
// [OUTPUT]: 15s 回环合流 `PURITY_CACHE`、多源验纯共识归并（`merge_purity_signals`）、词边界 ISP/ASN/RIR 机房与住宅分类器及品牌标签格式化。
// [POS]: `browser/network` 子模块：供全景风控诊断与验证页使用的只读验纯分类引擎。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
use super::{
    build_probe_client, parse, parse_asn_value, Exit, PurityServices, PuritySignals,
    CLASSIFICATION_SERVICE,
};
use serde_json::Value;
use std::time::Duration;

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
    ResidentialIsp,
    Hosting,
    Unknown,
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

pub(crate) fn parse_asn_number(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let rest = super::super::config::strip_prefix_ascii_ci(s, "as").unwrap_or(s);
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

use crate::generated_specs::{
    HOSTING_ASNS, ISP_HOSTING_EXTRA_KEYWORDS as EXTRA_KEYWORDS,
    ISP_HOSTING_SUBSTRING_KEYWORDS as SUBSTRING_KEYWORDS,
    ISP_HOSTING_WORD_KEYWORDS as WORD_KEYWORDS, ISP_RESIDENTIAL_PHRASES as RES_PHRASES,
    ISP_RESIDENTIAL_WORDS as RES_WORDS, RESIDENTIAL_ASNS,
};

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
    let is_google_fiber = asn_num == Some(16591)
        || text.contains("google fiber")
        || contains_ascii_word(&text, "gfiber");
    if WORD_KEYWORDS.iter().any(|kw| contains_ascii_word(&text, kw))
        || SUBSTRING_KEYWORDS
            .iter()
            .any(|kw| contains_ascii_word(&text, kw))
        || EXTRA_KEYWORDS
            .iter()
            .any(|kw| contains_ascii_word(&text, kw))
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
    if matches!(
        asn_num,
        Some(20115 | 10796 | 11351 | 11426 | 11427 | 12271 | 20001 | 33363)
    ) && (isp_lower.contains("charter")
        || isp_lower.contains("time warner")
        || isp_lower.contains("bright house"))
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

#[cfg(test)]
pub(crate) async fn probe_urls(proxy: &str, services: &[&str]) -> Result<Exit, String> {
    probe_with_classification(proxy, services, None).await
}

#[cfg(test)]
pub(crate) async fn probe_with_classification(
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

type PurityCacheEntry =
    std::sync::Arc<tokio::sync::Mutex<Option<(std::time::Instant, PuritySignals)>>>;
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
    let normalized = super::super::config::normalize_reqwest_proxy(proxy);
    let route = super::super::config::loopback_proxy_group_key(&normalized)
        .map_or(normalized, |(key, _)| key);
    let key = (route, ip.trim().to_string());
    let cache = PURITY_CACHE.get_or_init(Default::default);
    let entry = {
        let mut cache = cache.lock().unwrap();
        cache.retain(|_, entry| {
            entry.try_lock().map_or(true, |value| {
                value
                    .as_ref()
                    .is_some_and(|(at, _)| at.elapsed() < CACHE_TTL)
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

#[cfg(test)]
pub(crate) async fn probe_with_purity_services(
    proxy: &str,
    services: &[&str],
    purity_services: PurityServices<'_>,
) -> Result<Exit, String> {
    probe_with_purity_services_mode(proxy, services, purity_services, false).await
}

pub(super) async fn probe_with_purity_services_mode(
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
    let client = build_probe_client(proxy, 4, 6)?;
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

        let s2 = rt.block_on(probe_purity_for_ip_cached(
            "socks5://localhost:7899",
            &test_ip,
            Some(&client),
            services,
            false,
        ));
        assert_eq!(s2.is_residential, Some(true));
        assert_eq!(hits.load(Ordering::SeqCst), 1);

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
            .expect("bypass_cache=true starved behind in-flight cached probe mutex");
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
