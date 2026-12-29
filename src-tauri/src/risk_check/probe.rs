// [INPUT]: 冻结浏览器代理配置、目标地区参数以及用户触发的三路 trace URL。
// [OUTPUT]: 浏览器 DNS/代理防护投影（parse_browser_dns_guard，对齐 browser::config::proxy 覆盖 http/https/socks5/socks5h 远端 DNS 锁定）、Cloudflare trace 解析、远端 DNS 解析器防 CN/HK/JP 泄露核验（probe_remote_dns_exit_with_url）、多槽位代理批量验纯（probe_slot_proxies_batch）、按脱敏账号归属与 `has_unattributed` 区分跨号/养号卡同端口碰撞、混合未归属 `/24` 聚集与单账号复用的聚集告警（exit_cluster_warnings）及并发验证的一致性报告（ConsistencyProbeReport）。
// [POS]: risk_check 子模块：只读浏览器代理语义投影与边缘 trace 出口一致性并发探测。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use super::{
    is_valid_rfc1918_lan_ipv4, BrowserDnsGuard, ConsistencyProbeReport, DnsResolverExitResult,
    ExitClusterWarning, SlotExitPurityAudit, TraceEndpointResult,
};
use std::{collections::{BTreeMap, BTreeSet}, net::{IpAddr, Ipv4Addr}};
use std::time::{Duration, Instant};

const TRACE_BODY_LIMIT: usize = 4096;
const DNS_RESOLVER_BODY_LIMIT: usize = 8192;

fn contains_ascii_phrase_boundary(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || nbytes.len() > bytes.len() {
        return false;
    }
    for start in 0..=(bytes.len() - nbytes.len()) {
        if &bytes[start..start + nbytes.len()] == nbytes {
            let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let end = start + nbytes.len();
            let next_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                return true;
            }
        }
    }
    false
}

pub(crate) fn infer_country_from_dns_geo(geo: &str) -> Option<String> {
    let lower = geo.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let head = lower
        .split(" - ")
        .next()
        .unwrap_or(&lower)
        .trim();
    if head.len() == 2 && head.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Some(head.to_ascii_uppercase());
    }
    const MAP: &[(&str, &str)] = &[
        ("china", "CN"),
        ("hong kong", "HK"),
        ("macao", "MO"),
        ("macau", "MO"),
        ("japan", "JP"),
        ("russia", "RU"),
        ("russian federation", "RU"),
        ("iran", "IR"),
        ("democratic people's republic of korea", "KP"),
        ("north korea", "KP"),
        ("dprk", "KP"),
        ("belarus", "BY"),
        ("cuba", "CU"),
        ("syria", "SY"),
        ("united states", "US"),
        ("usa", "US"),
        ("united kingdom", "GB"),
        ("canada", "CA"),
        ("singapore", "SG"),
        ("germany", "DE"),
        ("netherlands", "NL"),
        ("france", "FR"),
        ("ireland", "IE"),
        ("australia", "AU"),
        ("taiwan", "TW"),
        ("south korea", "KR"),
        ("korea", "KR"),
        ("switzerland", "CH"),
        ("sweden", "SE"),
    ];
    for (needle, cc) in MAP {
        if head == *needle || contains_ascii_phrase_boundary(head, needle) {
            return Some((*cc).to_string());
        }
    }
    for (needle, cc) in MAP {
        if contains_ascii_phrase_boundary(&lower, needle) {
            return Some((*cc).to_string());
        }
    }
    None
}

pub(crate) fn is_leaked_dns_resolver_country(
    resolver_country: &str,
    exit_country: Option<&str>,
) -> bool {
    let rc = resolver_country.trim().to_ascii_uppercase();
    if rc.len() != 2 {
        return false;
    }
    if matches!(
        rc.as_str(),
        "CN" | "HK" | "MO" | "RU" | "KP" | "IR" | "BY" | "CU" | "SY"
    ) || crate::regions::is_unsupported_exit_country(&rc)
    {
        return true;
    }
    if rc == "JP" {
        return !exit_country
            .map(str::trim)
            .is_some_and(|e| e.eq_ignore_ascii_case("JP"));
    }
    false
}

pub(crate) fn parse_dns_resolver_exit_json(
    body: &str,
    exit_country: Option<&str>,
) -> Option<DnsResolverExitResult> {
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    let dns = val.get("dns").unwrap_or(&val);
    let ip = dns
        .get("ip")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| s.parse::<IpAddr>().is_ok())
        .map(str::to_string);
    let geo = dns
        .get("geo")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 120)
        .map(str::to_string);
    let explicit_cc = dns
        .get("country_code")
        .or_else(|| dns.get("country"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()));
    let country = explicit_cc.or_else(|| geo.as_deref().and_then(infer_country_from_dns_geo));
    if ip.is_none() && country.is_none() && geo.is_none() {
        return None;
    }
    let leaked = country
        .as_deref()
        .is_some_and(|cc| is_leaked_dns_resolver_country(cc, exit_country));
    Some(DnsResolverExitResult {
        checked: true,
        resolver_ip: ip,
        resolver_country: country,
        resolver_geo: geo,
        leaked_restricted_region: leaked,
        error: None,
    })
}

pub(crate) async fn probe_remote_dns_exit_with_url(
    proxy: &str,
    url: &str,
    exit_country: Option<&str>,
    _unlisted_dns_country: Option<&str>,
) -> DnsResolverExitResult {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(7));
    let normalized = crate::browser::config::normalize_reqwest_proxy(proxy);
    if !normalized.is_empty() {
        if let Ok(p) = reqwest::Proxy::all(&normalized) {
            builder = builder.proxy(p);
        }
    }
    // Fail honestly when EDNS resolver probe is unavailable: never fabricate DNS resolver country
    // from cloudflare-dns.com HTTP exit country (which measures HTTP proxy egress, not recursive DNS).
    let fail_result = |err_code: &str| DnsResolverExitResult {
        checked: false,
        resolver_ip: None,
        resolver_country: None,
        resolver_geo: None,
        leaked_restricted_region: false,
        error: Some(err_code.to_string()),
    };
    let Ok(client) = builder.build() else {
        return fail_result("client_error");
    };
    let resp = match client.get(url).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => return fail_result(&format!("HTTP {}", r.status().as_u16())),
        Err(err) => {
            return fail_result(if err.is_timeout() {
                "timeout"
            } else {
                "network_error"
            });
        }
    };
    let mut bytes = Vec::with_capacity(512);
    let mut stream = resp;
    while let Ok(Some(chunk)) = stream.chunk().await {
        if bytes.len() + chunk.len() > DNS_RESOLVER_BODY_LIMIT {
            return fail_result("body_too_large");
        }
        bytes.extend_from_slice(&chunk);
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return fail_result("invalid_utf8");
    };
    parse_dns_resolver_exit_json(text, exit_country)
        .unwrap_or_else(|| fail_result("invalid_json"))
}

fn random_edns_url() -> String {
    let mut raw = [0u8; 16];
    let ok = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut raw).is_ok();
    let nonce = if ok {
        raw.iter().map(|b| format!("{b:02x}")).collect::<String>()
    } else {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1);
        format!("{nanos:032x}")
    };
    format!("https://{nonce}.edns.ip-api.com/json")
}

fn proxy_port_only(proxy: &str) -> Option<u16> {
    reqwest::Url::parse(proxy.trim())
        .ok()
        .and_then(|u| u.port_or_known_default())
}

pub(crate) fn build_slot_purity_audit_from_exit(
    slot_labels: Vec<String>,
    source: String,
    proxy_port: Option<u16>,
    exit: crate::browser::network::Exit,
) -> SlotExitPurityAudit {
    let risk = crate::browser::network::exit_purity_risk_reason(&exit)
        .map(str::to_string)
        .or_else(|| {
            if !crate::browser::network::is_confirmed_residential_exit(&exit) {
                Some("unverified".to_string())
            } else {
                None
            }
        });
    SlotExitPurityAudit {
        slot_label: slot_labels.join(" / "),
        slot_labels,
        source,
        proxy_port,
        ok: true,
        ip: (!exit.ip.trim().is_empty()).then_some(exit.ip),
        country: (!exit.country.trim().is_empty()).then_some(exit.country),
        city: (!exit.city.trim().is_empty()).then_some(exit.city),
        asn: exit.asn,
        isp: (!exit.isp.trim().is_empty()).then_some(exit.isp),
        rir: exit.rir,
        is_residential: exit.is_residential,
        is_broadcast: exit.is_broadcast,
        subnet_proxy_count: exit.subnet_proxy_count,
        purity_risk: risk,
        error: None,
        owner_keys: Vec::new(),
        has_unattributed: false,
        browser_count: 0,
        relay_count: 0,
    }
}

pub(crate) fn batch_probe_group_key(raw_proxy: &str) -> (String, bool) {
    let normalized = crate::browser::config::normalize_reqwest_proxy(raw_proxy);
    crate::browser::config::loopback_proxy_group_key(&normalized)
        .unwrap_or((normalized, false))
}

#[derive(Clone, Debug)]
pub(crate) struct SlotProbeTarget {
    pub label: String,
    pub source: String,
    pub proxy: String,
    pub owner_key: Option<String>,
}

#[derive(Default)]
pub(crate) struct ProxyProbeGroup {
    pub(crate) labels: BTreeSet<String>,
    pub(crate) sources: BTreeSet<String>,
    pub(crate) owners: BTreeSet<String>,
    pub(crate) has_unattributed: bool,
    pub(crate) browser_count: usize,
    pub(crate) relay_count: usize,
    socks: Option<String>,
    other: Option<String>,
    http: Option<String>,
}

pub(crate) fn group_slot_probes(targets: Vec<SlotProbeTarget>) -> BTreeMap<String, ProxyProbeGroup> {
    let mut groups = BTreeMap::<String, ProxyProbeGroup>::new();
    for target in targets {
        let trimmed = target.proxy.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (key, prefers_socks) = batch_probe_group_key(trimmed);
        let entry = groups.entry(key).or_default();
        let inserted = entry.labels.insert(target.label);
        if inserted {
            if target.source == "browser" {
                entry.browser_count += 1;
            } else if target.source == "relay" {
                entry.relay_count += 1;
            }
        }
        entry.sources.insert(target.source);
        if let Some(owner) = target.owner_key.filter(|s| !s.trim().is_empty()) {
            entry.owners.insert(owner);
        } else {
            entry.has_unattributed = true;
        }
        if prefers_socks {
            entry.socks.get_or_insert_with(|| trimmed.to_string());
        } else {
            entry.other.get_or_insert_with(|| trimmed.to_string());
            if trimmed.to_ascii_lowercase().starts_with("http://") {
                entry.http.get_or_insert_with(|| trimmed.to_string());
            }
        }
    }
    groups
}

async fn probe_group_with<Fut>(
    group: &ProxyProbeGroup,
    probe: impl Fn(String) -> Fut,
) -> Result<crate::browser::network::Exit, String>
where
    Fut: std::future::Future<Output = Result<crate::browser::network::Exit, String>>,
{
    let primary = group.socks.as_ref().or(group.other.as_ref())
        .ok_or_else(|| "invalid_proxy".to_string())?;
    let first = probe(primary.clone()).await;
    if first.is_err() && group.socks.is_some() {
        if let Some(http) = &group.http {
            return probe(http.clone()).await;
        }
    }
    first
}

pub(crate) async fn probe_slot_proxies_batch(
    targets: Vec<SlotProbeTarget>,
    preprobed: Option<(String, crate::browser::network::Exit)>,
) -> (Vec<SlotExitPurityAudit>, usize) {
    const MAX_PROXY_GROUPS: usize = 32;
    let grouped = group_slot_probes(targets);
    let omitted = grouped.len().saturating_sub(MAX_PROXY_GROUPS);
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
    let mut handles = Vec::new();
    for (group_key, group) in grouped.into_iter().take(MAX_PROXY_GROUPS) {
        let preprobed_exit = preprobed
            .as_ref()
            .filter(|(k, _)| k == &group_key)
            .map(|(_, exit)| exit.clone());
        let permit_sem = sem.clone();
        handles.push(tauri::async_runtime::spawn(async move {
            let port = group.socks.as_deref().or(group.other.as_deref()).and_then(proxy_port_only);
            let result = if let Some(exit) = preprobed_exit {
                Ok(exit)
            } else {
                let _permit = permit_sem.acquire_owned().await.ok();
                probe_group_with(&group, |proxy| async move {
                    tokio::time::timeout(Duration::from_secs(12), crate::browser::network::probe(&proxy))
                        .await.map_err(|_| "timeout".to_string())?
                }).await
            };
            let labels: Vec<_> = group.labels.into_iter().collect();
            let source = group.sources.into_iter().collect::<Vec<_>>().join("+");
            let owner_keys: Vec<_> = group.owners.into_iter().collect();
            let has_unattributed = group.has_unattributed;
            let browser_count = group.browser_count;
            let relay_count = group.relay_count;
            match result {
                Ok(exit) => {
                    let mut audit = build_slot_purity_audit_from_exit(labels, source, port, exit);
                    audit.owner_keys = owner_keys;
                    audit.has_unattributed = has_unattributed;
                    audit.browser_count = browser_count;
                    audit.relay_count = relay_count;
                    audit
                }
                Err(err) => SlotExitPurityAudit {
                    slot_label: labels.join(" / "),
                    slot_labels: labels,
                    source,
                    proxy_port: port,
                    ok: false,
                    ip: None,
                    country: None,
                    city: None,
                    asn: None,
                    isp: None,
                    rir: None,
                    is_residential: None,
                    is_broadcast: None,
                    subnet_proxy_count: None,
                    purity_risk: None,
                    error: Some(err),
                    owner_keys,
                    has_unattributed,
                    browser_count,
                    relay_count,
                },
            }
        }));
    }
    let mut results = Vec::with_capacity(handles.len());
    for handle in handles {
        if let Ok(item) = handle.await {
            results.push(item);
        }
    }
    results.sort_by_key(|item| (item.proxy_port.unwrap_or(u16::MAX), item.slot_label.clone()));
    (results, omitted)
}

fn public_exit_ip(raw: &str) -> Option<IpAddr> {
    let ip = raw.trim().parse::<IpAddr>().ok()?.to_canonical();
    let is_public = match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            !v4.is_private() && !v4.is_link_local() && !v4.is_documentation()
                && !matches!((a,b,c), (0 | 127 | 224..=255, _, _) | (100,64..=127,_) |
                    (192,0,0 | 2) | (192,88,99) | (198,18 | 19,_,))
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            segments[0] & 0xe000 == 0x2000
                && !matches!((segments[0], segments[1]), (0x2001, 0..=0x1ff | 0xdb8) | (0x2002 | 0x3fff, _))
        }
    };
    is_public.then_some(ip)
}

pub(crate) fn exit_cluster_warnings(items: &[SlotExitPurityAudit]) -> Vec<ExitClusterWarning> {
    let mut ips: BTreeMap<IpAddr, Vec<&SlotExitPurityAudit>> = BTreeMap::new();
    let mut subnets: BTreeMap<Ipv4Addr, BTreeSet<IpAddr>> = BTreeMap::new();
    for item in items.iter().filter(|a| a.ok) {
        if let Some(ip) = item.ip.as_deref().and_then(public_exit_ip) {
            ips.entry(ip).or_default().push(item);
            if let IpAddr::V4(v4) = ip {
                let [a,b,c,_] = v4.octets();
                subnets.entry(Ipv4Addr::new(a,b,c,0)).or_default().insert(ip);
            }
        }
    }
    let warning = |kind: &str, value: String, items: Vec<&SlotExitPurityAudit>| {
        let mut labels = BTreeSet::new();
        let mut asns = BTreeSet::new();
        for item in items {
            if item.slot_labels.is_empty() {
                labels.insert(item.slot_label.clone());
            }
            labels.extend(item.slot_labels.iter().cloned());
            if let Some(asn) = crate::browser::network::parse_asn_number(item.asn.as_deref())
                .or_else(|| crate::browser::network::parse_asn_number(item.isp.as_deref()))
            {
                asns.insert(format!("AS{asn}"));
            }
        }
        ExitClusterWarning { kind: kind.into(), value, asns: asns.into_iter().collect(), slot_labels: labels.into_iter().collect() }
    };
    let row_role_counts = |row: &SlotExitPurityAudit| -> (usize, usize) {
        if row.browser_count > 0 || row.relay_count > 0 {
            return (row.browser_count, row.relay_count);
        }
        let browsers = row
            .slot_labels
            .iter()
            .filter(|label| {
                label.starts_with("browser")
                    || label.starts_with("cli-browser#")
                    || label.starts_with("warming#")
            })
            .count();
        let relays = row
            .slot_labels
            .iter()
            .filter(|label| label.starts_with("relay") || label.starts_with("cli#"))
            .count();
        (browsers, relays)
    };
    let mut warnings = Vec::new();
    for (ip, rows) in &ips {
        let distinct_acct_owners: BTreeSet<&str> = rows
            .iter()
            .flat_map(|row| row.owner_keys.iter().map(String::as_str))
            .collect();
        let all_targets_attributed = rows
            .iter()
            .all(|row| !row.has_unattributed && !row.owner_keys.is_empty());
        let mut browser_labels = 0usize;
        let mut relay_labels = 0usize;
        for row in rows {
            let (b, r) = row_role_counts(row);
            browser_labels += b;
            relay_labels += r;
        }
        let same_single_owner_across_rows = all_targets_attributed
            && distinct_acct_owners.len() == 1
            && browser_labels <= 1
            && relay_labels <= 1;
        let has_collision = distinct_acct_owners.len() > 1
            || browser_labels > 1
            || relay_labels > 1
            || (rows.len() > 1 && !same_single_owner_across_rows);
        if has_collision {
            warnings.push(warning("same_ip", ip.to_string(), rows.clone()));
        }
    }
    for (subnet, members) in subnets.into_iter().filter(|(_, members)| members.len() > 1) {
        let rows: Vec<&SlotExitPurityAudit> =
            members.iter().flat_map(|ip| ips[ip].iter().copied()).collect();
        let distinct_acct_owners: BTreeSet<&str> = rows
            .iter()
            .flat_map(|row| row.owner_keys.iter().map(String::as_str))
            .collect();
        let all_targets_attributed = rows
            .iter()
            .all(|row| !row.has_unattributed && !row.owner_keys.is_empty());
        let mut browser_labels = 0usize;
        let mut relay_labels = 0usize;
        for row in &rows {
            let (b, r) = row_role_counts(row);
            browser_labels += b;
            relay_labels += r;
        }
        if all_targets_attributed
            && distinct_acct_owners.len() == 1
            && browser_labels <= 1
            && relay_labels <= 1
        {
            continue;
        }
        warnings.push(warning("same_subnet24", format!("{subnet}/24"), rows));
    }
    warnings
}

pub fn parse_browser_dns_guard(
    configured_proxy: &str,
    target_country: Option<String>,
    target_timezone: String,
    target_language: String,
) -> BrowserDnsGuard {
    let trimmed = configured_proxy.trim();
    if trimmed.is_empty() {
        return BrowserDnsGuard {
            proxy_configured: false,
            proxy_scheme: None,
            proxy_local_port: None,
            remote_dns_locked: false,
            target_country,
            target_timezone,
            target_language,
        };
    }
    if let Ok(url) = reqwest::Url::parse(trimmed) {
        let scheme = url.scheme().to_ascii_lowercase();
        let remote_dns_locked = crate::browser::config::proxy(trimmed).is_ok_and(|u| u.is_some());
        let local_host = url.host_str().is_some_and(|host| {
            let clean = host.trim_matches(['[', ']']);
            clean.eq_ignore_ascii_case("localhost")
                || clean == "127.0.0.1"
                || clean == "::1"
                || clean
                    .parse::<Ipv4Addr>()
                    .is_ok_and(is_valid_rfc1918_lan_ipv4)
        });
        return BrowserDnsGuard {
            proxy_configured: true,
            proxy_scheme: Some(scheme),
            proxy_local_port: if local_host { url.port_or_known_default() } else { None },
            remote_dns_locked,
            target_country,
            target_timezone,
            target_language,
        };
    }
    BrowserDnsGuard {
        proxy_configured: true,
        proxy_scheme: None,
        proxy_local_port: None,
        remote_dns_locked: false,
        target_country,
        target_timezone,
        target_language,
    }
}

pub fn parse_cloudflare_trace(domain: &str, body: &str, latency_ms: u64) -> TraceEndpointResult {
    let mut ip: Option<String> = None;
    let mut country: Option<String> = None;
    let mut colo: Option<String> = None;

    for line in body.lines().take(32) {
        if let Some((k, v)) = line.trim().split_once('=') {
            let v = v.trim();
            match k {
                "ip" if v.parse::<IpAddr>().is_ok() => {
                    ip = Some(v.to_string());
                }
                "loc" if v.len() == 2 && v.bytes().all(|b| b.is_ascii_uppercase()) => {
                    country = Some(v.to_string());
                }
                "colo"
                    if !v.is_empty()
                        && v.len() <= 8
                        && v.bytes().all(|b| b.is_ascii_alphanumeric()) =>
                {
                    colo = Some(v.to_ascii_uppercase());
                }
                _ => {}
            }
        }
    }

    if country.is_some() && ip.is_some() {
        TraceEndpointResult {
            domain: domain.to_string(),
            ok: true,
            country,
            colo,
            ip,
            latency_ms: Some(latency_ms),
            error: None,
        }
    } else {
        TraceEndpointResult {
            domain: domain.to_string(),
            ok: false,
            country,
            colo,
            ip,
            latency_ms: Some(latency_ms),
            error: Some("invalid_trace".into()),
        }
    }
}

async fn fetch_trace_endpoint_once(
    client: &reqwest::Client,
    domain: &'static str,
    url: &str,
) -> TraceEndpointResult {
    let started = Instant::now();
    let response = match client.get(url).send().await {
        Ok(resp) => resp,
        Err(err) => {
            let code = if err.is_timeout() {
                "timeout"
            } else if err.is_connect() {
                "connect_failed"
            } else {
                "network_error"
            };
            return TraceEndpointResult {
                domain: domain.to_string(),
                ok: false,
                country: None,
                colo: None,
                ip: None,
                latency_ms: Some(started.elapsed().as_millis() as u64),
                error: Some(code.into()),
            };
        }
    };

    if !response.status().is_success() {
        return TraceEndpointResult {
            domain: domain.to_string(),
            ok: false,
            country: None,
            colo: None,
            ip: None,
            latency_ms: Some(started.elapsed().as_millis() as u64),
            error: Some(format!("HTTP {}", response.status().as_u16())),
        };
    }

    let mut bytes = Vec::with_capacity(512);
    let mut resp = response;
    while let Ok(Some(chunk)) = resp.chunk().await {
        if bytes.len() + chunk.len() > TRACE_BODY_LIMIT {
            return TraceEndpointResult {
                domain: domain.to_string(),
                ok: false,
                country: None,
                colo: None,
                ip: None,
                latency_ms: Some(started.elapsed().as_millis() as u64),
                error: Some("invalid_trace".into()),
            };
        }
        bytes.extend_from_slice(&chunk);
    }

    let latency_ms = started.elapsed().as_millis() as u64;
    match std::str::from_utf8(&bytes) {
        Ok(text) => parse_cloudflare_trace(domain, text, latency_ms),
        Err(_) => TraceEndpointResult {
            domain: domain.to_string(),
            ok: false,
            country: None,
            colo: None,
            ip: None,
            latency_ms: Some(latency_ms),
            error: Some("invalid_trace".into()),
        },
    }
}

pub(crate) async fn fetch_trace_endpoint(
    client: reqwest::Client,
    domain: &'static str,
    url: String,
    fallback_url: Option<&'static str>,
) -> TraceEndpointResult {
    let first = fetch_trace_endpoint_once(&client, domain, &url).await;
    if first.ok {
        return first;
    }
    let transient = matches!(
        first.error.as_deref(),
        Some("timeout" | "connect_failed" | "network_error")
    );
    if transient {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let retry = fetch_trace_endpoint_once(&client, domain, &url).await;
        if retry.ok {
            return retry;
        }
        if let Some(alt) = fallback_url {
            let alt_res = fetch_trace_endpoint_once(&client, domain, alt).await;
            if alt_res.ok {
                return alt_res;
            }
        }
        return retry;
    }
    if let Some(alt) = fallback_url {
        let alt_res = fetch_trace_endpoint_once(&client, domain, alt).await;
        if alt_res.ok {
            return alt_res;
        }
    }
    first
}

pub(crate) async fn probe_consistency_urls(
    proxy: &str,
    claude_url: &str,
    persona_url: &str,
    unlisted_url: &str,
    include_isp: bool,
) -> ConsistencyProbeReport {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(12));

    let trimmed = crate::browser::config::normalize_reqwest_proxy(proxy);
    if !trimmed.is_empty() {
        if let Ok(p) = reqwest::Proxy::all(&trimmed) {
            builder = builder.proxy(p);
        }
    }

    let client = match builder.build() {
        Ok(c) => c,
        Err(_) => {
            let fail = |domain: &str| TraceEndpointResult {
                domain: domain.into(),
                ok: false,
                country: None,
                colo: None,
                ip: None,
                latency_ms: None,
                error: Some("client_error".into()),
            };
            return ConsistencyProbeReport {
                context_id: None,
                claude: fail("claude.ai"),
                persona: fail("withpersona.com"),
                unlisted_dns: fail("cloudflare-dns.com"),
                exit_isp: None,
                same_country: None,
                same_exit_ip: None,
                unlisted_same_country: None,
                dns_resolver: None,
                slot_audits: Vec::new(),
                exit_clusters: Vec::new(),
                slot_audit_omitted: 0,
            };
        }
    };

    let c_url = claude_url.to_string();
    let p_url = persona_url.to_string();
    let p_fallback = (persona_url == "https://withpersona.com/cdn-cgi/trace")
        .then_some("https://inquiry.withpersona.com/cdn-cgi/trace");
    let u_url = unlisted_url.to_string();
    let proxy_owned = trimmed.to_string();

    let t_claude = tauri::async_runtime::spawn(fetch_trace_endpoint(
        client.clone(),
        "claude.ai",
        c_url,
        None,
    ));
    let t_persona = tauri::async_runtime::spawn(fetch_trace_endpoint(
        client.clone(),
        "withpersona.com",
        p_url,
        p_fallback,
    ));
    let t_unlisted = tauri::async_runtime::spawn(fetch_trace_endpoint(
        client,
        "cloudflare-dns.com",
        u_url,
        None,
    ));
    let t_isp = if include_isp {
        Some(tauri::async_runtime::spawn(async move {
            crate::browser::network::probe(&proxy_owned).await.ok()
        }))
    } else {
        None
    };
    let proxy_for_dns = trimmed.to_string();
    let t_dns_resolver = if include_isp {
        let edns_url = random_edns_url();
        Some(tauri::async_runtime::spawn(async move {
            probe_remote_dns_exit_with_url(&proxy_for_dns, &edns_url, None, None).await
        }))
    } else {
        None
    };

    let fallback = |domain: &str| TraceEndpointResult {
        domain: domain.into(),
        ok: false,
        country: None,
        colo: None,
        ip: None,
        latency_ms: None,
        error: Some("network_error".into()),
    };

    let claude = t_claude.await.unwrap_or_else(|_| fallback("claude.ai"));
    let persona = t_persona
        .await
        .unwrap_or_else(|_| fallback("withpersona.com"));
    let unlisted_dns = t_unlisted
        .await
        .unwrap_or_else(|_| fallback("cloudflare-dns.com"));
    let claude_parsed_ip = claude
        .ip
        .as_deref()
        .and_then(|s| s.trim().parse::<IpAddr>().ok());
    let mut exit_isp = match t_isp {
        Some(handle) => handle.await.ok().flatten(),
        None => None,
    };
    if let (Some(expected_ip), Some(ref current_exit)) = (claude_parsed_ip, &exit_isp) {
        let actual_ip = current_exit.ip.trim().parse::<IpAddr>().ok();
        if actual_ip != Some(expected_ip) {
            exit_isp = None;
        }
    }
    if exit_isp.is_none() && include_isp {
        if let Some(ref cip) = claude.ip {
            let mut fallback_exit = crate::browser::network::probe_ip_via_ipquery(&trimmed, cip)
                .await
                .ok()
                .filter(
                    |queried| match (claude_parsed_ip, queried.ip.trim().parse::<IpAddr>().ok()) {
                        (Some(exp), Some(act)) => exp == act,
                        _ => false,
                    },
                );
            if let Some(ref mut exit) = fallback_exit {
                let signals = crate::browser::network::probe_purity_for_ip(&trimmed, cip).await;
                crate::browser::network::merge_purity_signals(exit, &signals);
            }
            exit_isp = fallback_exit;
        }
    }
    if let Some(ref mut exit) = exit_isp {
        crate::browser::network::apply_builtin_classification(exit);
    }

    let same_country = match (&claude.country, &persona.country) {
        (Some(a), Some(b)) => Some(a == b),
        _ => None,
    };
    let same_exit_ip = match (&claude.ip, &persona.ip) {
        (Some(a), Some(b)) => {
            let ca = a.parse::<IpAddr>().ok();
            let cb = b.parse::<IpAddr>().ok();
            match (ca, cb) {
                (Some(ia), Some(ib)) => Some(ia == ib),
                _ => Some(a == b),
            }
        }
        _ => None,
    };
    let unlisted_same_country = match (&claude.country, &unlisted_dns.country) {
        (Some(a), Some(b)) => Some(a == b),
        _ => None,
    };

    let mut dns_resolver = match t_dns_resolver {
        Some(handle) => handle.await.ok(),
        None => None,
    };
    if let Some(ref mut dr) = dns_resolver {
        if let Some(ref rc) = dr.resolver_country {
            dr.leaked_restricted_region =
                is_leaked_dns_resolver_country(rc, claude.country.as_deref());
        }
    }

    ConsistencyProbeReport {
        context_id: None,
        claude,
        persona,
        unlisted_dns,
        exit_isp,
        same_country,
        same_exit_ip,
        unlisted_same_country,
        dns_resolver,
        slot_audits: Vec::new(),
        exit_clusters: Vec::new(),
        slot_audit_omitted: 0,
    }
}

#[cfg(test)]
mod probe_batch_tests {
    use super::*;

    #[test]
    fn loopback_mixed_port_dedupes_socks5_and_http_onto_one_probe_preferring_socks5() {
        let (k_socks, p_socks) = batch_probe_group_key("socks5://127.0.0.1:7899");
        let (k_http, p_http) = batch_probe_group_key("http://127.0.0.1:7899");
        let (k_localhost, _) = batch_probe_group_key("http://localhost:7899");
        let (k_other, _) = batch_probe_group_key("socks5://127.0.0.1:7901");
        assert_eq!(k_socks, "loopback:7899");
        assert_eq!(k_http, "loopback:7899");
        assert_eq!(k_localhost, "loopback:7899");
        assert_eq!(k_other, "loopback:7901");
        assert!(p_socks);
        assert!(!p_http);
    }
}
