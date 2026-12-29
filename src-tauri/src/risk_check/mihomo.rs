// [INPUT]: 本地 Mihomo/Clash 候选配置路径及 running_core 进程发现的受限只读 YAML 投影（最多 8 MiB）。
// [OUTPUT]: 基于 `yaml_ast` 结构化 YAML 1.2 AST 的 Mihomo 布尔/多端口专属监听（支持 `&anchor`/`*alias`/`<<:` 合并键、流式与块式映射/序列、`proxy:`、`listeners[].rule` + `sub-rules:` 与 `IN-NAME`/`AND((IN-NAME,...))` 路由，校验子规则 `198.18.0.0/15,REJECT` 防漏并保留 `dedicated_listener_port` 兼容）/DNS 投影与按生效顺序（`prepend-rules -> rules -> append-rules`，遇 `MATCH` 短路且追踪先行 `DIRECT` 遮蔽）的 Claude/Persona/Yoti/Sift+Hexagon/Datadog 分流一致性结构诊断。
// [POS]: risk_check 子模块：代理内核规则与 DNS 结构只读解析，由 `yaml_ast` 扫描期零分配跳过 `proxies`/`proxy-providers`/`authentication`/`secret`/`hosts` 等敏感段落。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use super::{
    config_source,
    yaml_ast::{self, YamlNode},
    MihomoAudit,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

fn project_resolver_str(raw: &str, audit: &mut MihomoAudit) {
    let value = raw.trim().trim_matches(['\'', '"']).to_ascii_lowercase();
    if value.is_empty() {
        return;
    }
    if value.contains(['{', '}', '*', '|', '>']) {
        audit.dns_projection_complete = false;
        return;
    }
    if let Some(amp_pos) = value.find('&') {
        let has_uri_delim_before = value[..amp_pos].contains(['#', '?']);
        if !has_uri_delim_before {
            audit.dns_projection_complete = false;
            return;
        }
    }
    if value.starts_with("rcode://") {
        // Local synthetic DNS response (e.g. rcode://success or rcode://refused in nameserver-policy);
        // never contacts an external resolver and keeps DNS projection complete.
        return;
    }
    if value.starts_with("dhcp://") {
        audit.dns_has_domestic_plain = true;
        return;
    }
    let encrypted = ["https://", "tls://", "quic://", "h3://"]
        .iter()
        .any(|s| value.starts_with(s));
    let host = if value.contains("://") {
        reqwest::Url::parse(&value)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
    } else {
        Some(value.split(['#', ':']).next().unwrap_or("").to_owned())
    };
    let Some(host) = host else {
        audit.dns_projection_complete = false;
        return;
    };
    let domestic = matches!(
        host.as_str(),
        "223.5.5.5"
            | "223.6.6.6"
            | "119.29.29.29"
            | "1.12.12.12"
            | "120.53.53.53"
            | "114.114.114.114"
            | "180.76.76.76"
            | "dns.alidns.com"
            | "doh.pub"
            | "dot.pub"
            | "dns.pub"
    );
    if encrypted {
        audit.dns_has_encrypted_resolver = true;
        audit.dns_has_domestic_encrypted |= domestic;
        audit.dns_has_remote_doh |= !domestic;
    } else if value == "system" || domestic {
        audit.dns_has_domestic_plain = true;
    } else if host.parse::<IpAddr>().is_err() {
        audit.dns_projection_complete = false;
    }
}

fn project_resolver_node(node: &YamlNode, audit: &mut MihomoAudit) {
    match node {
        YamlNode::Str(s) => project_resolver_str(s, audit),
        YamlNode::Seq(items) => {
            for item in items {
                project_resolver_node(item, audit);
            }
        }
        YamlNode::Null => {}
        _ => audit.dns_projection_complete = false,
    }
}

fn is_reject_target(target: &str) -> bool {
    ["REJECT", "REJECT-DROP", "REJECT-NO-DROP"]
        .iter()
        .any(|value| target.eq_ignore_ascii_case(value))
}

fn is_non_proxy_target(target: &str) -> bool {
    let t = target.trim().trim_matches(['"', '\'']).trim();
    t.is_empty()
        || t.eq_ignore_ascii_case("DIRECT")
        || t.eq_ignore_ascii_case("REJECT")
        || t.eq_ignore_ascii_case("REJECT-DROP")
        || t.eq_ignore_ascii_case("REJECT-NO-DROP")
        || t.eq_ignore_ascii_case("PASS")
}

fn extract_in_name_from_compound_rule_with_target(cleaned: &str) -> Option<(String, Vec<String>)> {
    let (op, after_op) = cleaned.split_once(',')?;
    let op_upper = op.trim().to_ascii_uppercase();
    if !matches!(op_upper.as_str(), "AND" | "OR") {
        return None;
    }
    let expr = after_op.trim();
    if !expr.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    let mut close_idx = None;
    for (i, ch) in expr.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_idx = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = close_idx?;
    let rest = expr[end + 1..].trim();
    let after_comma = rest.strip_prefix(',')?;
    let target = after_comma
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['"', '\''])
        .trim();
    if is_non_proxy_target(target) {
        return None;
    }
    let inner = &expr[1..end];
    let mut out = Vec::new();
    let mut stack: Vec<(usize, bool)> = Vec::new();
    let mut negated_depth = 0usize;
    for (i, ch) in inner.char_indices() {
        if ch == '(' {
            let before = inner[..i].trim_end();
            let is_not = before
                .strip_suffix(',')
                .map(str::trim_end)
                .is_some_and(|s| {
                    let bytes = s.as_bytes();
                    bytes.len() >= 3
                        && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b"NOT")
                        && (bytes.len() == 3
                            || matches!(bytes[bytes.len() - 4], b'(' | b',' | b' ' | b'\t'))
                });
            if is_not {
                negated_depth += 1;
            }
            stack.push((i, is_not));
        } else if ch == ')' {
            if let Some((start, was_not)) = stack.pop() {
                if negated_depth == 0 {
                    let seg = &inner[start + 1..i];
                    if !seg.contains('(') && !seg.contains(')') {
                        if let Some((rtype, val)) = seg.split_once(',') {
                            if rtype.trim().eq_ignore_ascii_case("IN-NAME") {
                                let name = val.trim().trim_matches(['"', '\'']).trim();
                                if !name.is_empty() {
                                    out.push(name.to_string());
                                }
                            }
                        }
                    }
                }
                if was_not {
                    negated_depth = negated_depth.saturating_sub(1);
                }
            }
        }
    }
    (!out.is_empty()).then_some((target.to_string(), out))
}

fn extract_in_name_from_sub_rule_expr(expr: &str) -> Vec<String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let unwrapped = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .map(str::trim)
        .unwrap_or(trimmed);
    let upper = unwrapped.to_ascii_uppercase();
    if upper.starts_with("AND,") || upper.starts_with("OR,") {
        let synthetic = format!("{unwrapped},PROXY");
        return extract_in_name_from_compound_rule_with_target(&synthetic)
            .map(|(_, names)| names)
            .unwrap_or_default();
    }
    if let Some((rtype, val)) = unwrapped.split_once(',') {
        if rtype.trim().eq_ignore_ascii_case("IN-NAME") {
            let name = val.trim().trim_matches(['"', '\'']).trim();
            if !name.is_empty() {
                return vec![name.to_string()];
            }
        }
    }
    Vec::new()
}

fn is_exempt_unresolved_ip_rule(rtype: &str, pattern: &str) -> bool {
    if rtype == "GEOIP" && matches!(pattern, "lan" | "private") {
        return true;
    }
    if matches!(
        pattern,
        "127.0.0.0/8"
            | "10.0.0.0/8"
            | "172.16.0.0/12"
            | "192.168.0.0/16"
            | "198.18.0.0/15"
            | "::1/128"
    ) {
        return true;
    }
    if let Some((ip_str, prefix_str)) = pattern.split_once('/') {
        if let (Ok(ip), Ok(prefix)) = (ip_str.parse::<Ipv4Addr>(), prefix_str.parse::<u8>()) {
            if prefix <= 32 {
                let octets = ip.octets();
                return (octets[0] == 127 && prefix >= 8)
                    || (octets[0] == 10 && prefix >= 8)
                    || (octets[0] == 172 && (16..=31).contains(&octets[1]) && prefix >= 12)
                    || (octets[0] == 192 && octets[1] == 168 && prefix >= 16)
                    || (octets[0] == 198 && (18..=19).contains(&octets[1]) && prefix >= 15);
            }
        }
    }
    false
}

#[derive(Default)]
struct ParsedListener {
    name: Option<String>,
    port: Option<u16>,
    proxy_target: Option<String>,
    loopback: bool,
    udp: Option<bool>,
    supports_udp: bool,
    explicit_non_proxy: bool,
    is_proxy_type: bool,
    rule: Option<String>,
}

#[derive(Default)]
struct SubRuleSummary {
    routes_to_proxy: bool,
    match_target: Option<String>,
    has_stun_reject: bool,
    lan_direct: HashSet<String>,
    has_fake_ip_reject: bool,
    has_quic_reject: bool,
}

fn parse_listener_node(node: &YamlNode) -> Option<ParsedListener> {
    let entries = node.as_map()?;
    let mut cur = ParsedListener::default();
    for (k, v) in entries {
        match k.as_str() {
            "name" => {
                if let Some(s) = v.to_scalar_string() {
                    let s = s.trim();
                    if !s.is_empty() {
                        cur.name = Some(s.to_string());
                    }
                }
            }
            "type" => {
                if let Some(s) = v.to_scalar_string() {
                    let lower = s.trim().to_ascii_lowercase();
                    if matches!(lower.as_str(), "mixed" | "socks" | "socks5" | "http") {
                        cur.is_proxy_type = true;
                        cur.supports_udp = lower != "http";
                    }
                }
            }
            "port" => cur.port = v.as_u16(),
            "rule" => {
                if let Some(s) = v.to_scalar_string() {
                    let s = s.trim();
                    if !s.is_empty() {
                        cur.rule = Some(s.to_string());
                    }
                }
            }
            "proxy" => {
                if let Some(s) = v.to_scalar_string() {
                    let s = s.trim();
                    cur.explicit_non_proxy = !s.is_empty() && is_non_proxy_target(s);
                    cur.proxy_target = (!is_non_proxy_target(s)).then(|| s.to_string());
                }
            }
            "listen" => {
                if let Some(s) = v.to_scalar_string() {
                    let host = s.trim().trim_matches(['[', ']']);
                    cur.loopback = host.eq_ignore_ascii_case("localhost")
                        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
                }
            }
            "udp" => cur.udp = v.as_bool(),
            _ => {}
        }
    }
    (cur.port.is_some() || cur.name.is_some()).then_some(cur)
}

fn extract_rule_strings(node: Option<&YamlNode>) -> Vec<String> {
    let Some(items) = node.and_then(YamlNode::as_seq) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(YamlNode::to_scalar_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn inspect_sub_rule_table(rules: &[String]) -> SubRuleSummary {
    let mut summary = SubRuleSummary::default();
    let mut has_explicit_proxy_rule = false;
    for raw in rules {
        let cleaned = raw.trim().trim_matches(['"', '\'']).trim();
        let compact = cleaned
            .split_whitespace()
            .collect::<String>()
            .to_ascii_uppercase();
        if compact.starts_with("AND,") && compact.contains("(NETWORK,UDP)") {
            let rejects = compact
                .rsplit_once(',')
                .is_some_and(|(_, action)| is_reject_target(action));
            if rejects
                && (compact.contains("(DST-PORT,443)")
                    || compact.contains("(DESTINATION-PORT,443)"))
            {
                summary.has_quic_reject = true;
            }
        }
        let parts: Vec<&str> = cleaned.split(',').map(str::trim).collect();
        if parts.len() == 2 && parts[0].eq_ignore_ascii_case("MATCH") {
            let target = parts[1].trim_matches(['"', '\'']).trim();
            if !is_non_proxy_target(target) {
                summary.match_target = Some(target.to_string());
            }
            break;
        }
        let [rtype, pattern, target, extra @ ..] = parts.as_slice() else {
            continue;
        };
        if rtype.eq_ignore_ascii_case("IP-CIDR")
            && *pattern == "198.18.0.0/15"
            && is_reject_target(target)
        {
            summary.has_fake_ip_reject = true;
        }
        if rtype.eq_ignore_ascii_case("DOMAIN-KEYWORD")
            && pattern.eq_ignore_ascii_case("stun")
            && is_reject_target(target)
        {
            summary.has_stun_reject = true;
        }
        if rtype.eq_ignore_ascii_case("IP-CIDR")
            && target.eq_ignore_ascii_case("DIRECT")
            && extra
                .iter()
                .any(|flag| flag.eq_ignore_ascii_case("no-resolve"))
        {
            summary.lan_direct.insert((*pattern).to_string());
        }
        if !is_non_proxy_target(target)
            && matches!(
                rtype.to_ascii_uppercase().as_str(),
                "DOMAIN"
                    | "DOMAIN-SUFFIX"
                    | "DOMAIN-KEYWORD"
                    | "GEOSITE"
                    | "IP-CIDR"
                    | "IP-CIDR6"
            )
        {
            has_explicit_proxy_rule = true;
        }
    }
    summary.routes_to_proxy = summary.match_target.is_some() || has_explicit_proxy_rule;
    summary
}

/// 仅对 Mihomo/Clash 配置做纯布尔/端口/规则命中特征扫描；经 `yaml_ast` 零分配跳过 proxies / proxy-providers 等敏感段落，零秘密提取。
pub fn audit_mihomo_yaml_structure(content: &str, client_kind: Option<&str>) -> MihomoAudit {
    let mut audit = MihomoAudit {
        detected: true,
        client_kind: client_kind.map(str::to_string),
        dns_projection_complete: true,
        ..Default::default()
    };

    let doc = yaml_ast::parse_yaml_document(content);
    if doc.had_limits_or_errors
        || doc.saw_unresolved_alias
        || doc.saw_flow_map_at_dns_or_tun
        || doc.saw_alias_at_dns
    {
        audit.dns_projection_complete = false;
    }

    let mut saw_root_port_7890 = false;
    for (key, node) in &doc.root {
        match key.as_str() {
            "mixed-port" => {
                let parsed = node.as_u16();
                if parsed == Some(7890) {
                    saw_root_port_7890 = true;
                }
                audit.mixed_port = parsed;
            }
            "port" | "socks-port" => {
                let parsed = node.as_u16();
                if parsed == Some(7890) {
                    saw_root_port_7890 = true;
                }
                if audit.mixed_port.is_none() {
                    audit.mixed_port = parsed;
                }
            }
            "allow-lan" => audit.allow_lan = node.as_bool(),
            _ => {}
        }
    }

    // Project `tun:` (only top-level keys inside `tun:`; unknown nested maps keep projection uncertain).
    if let Some(tun_node) = doc.get("tun") {
        if let Some(entries) = tun_node.as_map() {
            for (k, v) in entries {
                match k.as_str() {
                    "enable" => audit.tun_enabled = v.as_bool(),
                    "strict-route" => audit.tun_strict_route = v.as_bool(),
                    "dns-hijack"
                    | "inet4-address"
                    | "inet6-address"
                    | "inet4-route-exclude-address"
                    | "inet6-route-exclude-address"
                    | "inet4-route-address"
                    | "inet6-route-address"
                    | "route-exclude-address"
                    | "route-address"
                    | "include-interface"
                    | "exclude-interface"
                    | "include-uid"
                    | "exclude-uid"
                    | "include-package"
                    | "exclude-package" => {
                        if !matches!(v, YamlNode::Seq(_) | YamlNode::Str(_) | YamlNode::Null) {
                            audit.dns_projection_complete = false;
                        }
                    }
                    _ => {
                        if matches!(v, YamlNode::Map(_)) {
                            audit.dns_projection_complete = false;
                        }
                    }
                }
            }
        } else if !matches!(tun_node, YamlNode::Null) {
            audit.dns_projection_complete = false;
        }
    }

    // Project `dns:` (unless flow-map form was flagged uncertain at root).
    let mut dns_prefer_h3 = None;
    if !doc.saw_flow_map_at_dns_or_tun {
        if let Some(dns_node) = doc.get("dns") {
            if let Some(entries) = dns_node.as_map() {
                for (k, v) in entries {
                    match k.as_str() {
                        "enable" => audit.dns_enabled = v.as_bool(),
                        "enhanced-mode" => {
                            if let Some(mode) = v.as_str() {
                                if matches!(mode, "fake-ip" | "redir-host" | "normal") {
                                    audit.dns_enhanced_mode = Some(mode.to_ascii_lowercase());
                                } else {
                                    audit.dns_projection_complete = false;
                                }
                            } else {
                                audit.dns_projection_complete = false;
                            }
                        }
                        "respect-rules" => audit.dns_respect_rules = v.as_bool(),
                        "ipv6" => audit.dns_ipv6_enabled = v.as_bool(),
                        "prefer-h3" => dns_prefer_h3 = v.as_bool(),
                        "nameserver" | "fallback" => project_resolver_node(v, &mut audit),
                        "nameserver-policy" => {
                            audit.dns_has_nameserver_policy = true;
                            if let Some(policy_entries) = v.as_map() {
                                for (_, pv) in policy_entries {
                                    project_resolver_node(pv, &mut audit);
                                }
                            } else if !matches!(v, YamlNode::Null) {
                                audit.dns_projection_complete = false;
                            }
                        }
                        _ => {}
                    }
                }
            } else if !matches!(dns_node, YamlNode::Null) {
                audit.dns_projection_complete = false;
            }
        }
    }
    audit.dns_respect_rules_prefer_h3_conflict =
        audit.dns_respect_rules == Some(true) && dns_prefer_h3 == Some(true);

    // Parse listeners (supports both block & flow items, plus `&anchor`/`<<:` merged listeners).
    let mut parsed_listeners = Vec::new();
    if let Some(items) = doc.get("listeners").and_then(YamlNode::as_seq) {
        for item in items {
            if let Some(listener) = parse_listener_node(item) {
                parsed_listeners.push(listener);
            }
        }
    }

    // Parse sub-rules tables.
    let mut sub_rule_summaries: BTreeMap<String, SubRuleSummary> = BTreeMap::new();
    if let Some(entries) = doc.get("sub-rules").and_then(YamlNode::as_map) {
        for (name, val) in entries {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let rules = extract_rule_strings(Some(val));
            sub_rule_summaries.insert(trimmed.to_string(), inspect_sub_rule_table(&rules));
        }
    }

    let prepend_rules = extract_rule_strings(doc.get("prepend-rules"));
    let main_rules = extract_rule_strings(doc.get("rules"));
    let append_rules = extract_rule_strings(doc.get("append-rules"));

    let mut enabled_sub_rules = HashSet::new();
    let mut seen_unresolved_ip_rule = false;
    let mut in_name_routed_listeners: HashSet<String> = HashSet::new();
    let mut in_name_target_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut claude_group: Option<String> = None;
    let mut kyc_groups: Vec<String> = Vec::new();
    let mut sift_groups: Vec<String> = Vec::new();
    let mut has_sift_domain = false;
    let mut has_hexagon_domain = false;
    let mut has_datadog_logs_rule = false;
    let mut datadog_groups: Vec<String> = Vec::new();
    let mut fail_closed_claude = false;
    let mut fail_closed_persona = false;
    let mut fail_closed_sift = false;
    let mut fail_closed_hexagon = false;
    let mut fail_closed_datadog = false;
    let mut matched_domain_rules: HashSet<String> = HashSet::new();
    let mut direct_shadowed_claude = false;
    let mut direct_shadowed_persona = false;
    let mut direct_shadowed_sift = false;
    let mut direct_shadowed_hexagon = false;
    let mut direct_shadowed_datadog = false;

    // Evaluate sections in Mihomo runtime precedence order (`prepend-rules` -> `rules` -> `append-rules`),
    // short-circuiting on MATCH and tracking first-hit DIRECT shadowing so dead/lower rules cannot fake green.
    'main_rules: for section_rules in [&prepend_rules, &main_rules, &append_rules] {
        for raw_rule in section_rules {
            let cleaned = raw_rule.trim().trim_matches(['"', '\'']).trim();
            let upper_head = cleaned.to_ascii_uppercase();
            if upper_head.starts_with("MATCH,") || upper_head == "MATCH" {
                break 'main_rules;
            }
            let lower = cleaned.to_ascii_lowercase();
            if (lower.contains("443") && lower.contains("udp") && lower.contains("reject"))
                || (lower.contains("quic") && lower.contains("reject"))
            {
                audit.has_quic_reject = true;
            }
            if lower.contains("geoip,cn") || lower.contains("geoip, cn") {
                audit.has_geoip_cn = true;
            }
            if upper_head.starts_with("SUB-RULE,") {
                if let Some((_, rest)) = cleaned.split_once(',') {
                    if let Some((expr, raw_name)) = rest.rsplit_once(',') {
                        let name = raw_name.trim().trim_matches(['"', '\'']).trim();
                        if !name.is_empty() {
                            let summary = sub_rule_summaries.get(name);
                            if summary.is_none_or(|s| s.routes_to_proxy) {
                                enabled_sub_rules.insert(name.to_string());
                            }
                            if summary.is_some_and(|s| s.routes_to_proxy) {
                                let sub_target = summary.and_then(|s| s.match_target.clone());
                                for listener_name in extract_in_name_from_sub_rule_expr(expr) {
                                    in_name_routed_listeners.insert(listener_name.clone());
                                    if let Some(ref target) = sub_target {
                                        in_name_target_groups
                                            .entry(listener_name)
                                            .or_default()
                                            .push(target.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                continue;
            }
            if upper_head.starts_with("AND,")
                || upper_head.starts_with("OR,")
                || upper_head.starts_with("NOT,")
            {
                if let Some((target, names)) =
                    extract_in_name_from_compound_rule_with_target(cleaned)
                {
                    for listener_name in names {
                        in_name_routed_listeners.insert(listener_name.clone());
                        in_name_target_groups
                            .entry(listener_name)
                            .or_default()
                            .push(target.clone());
                    }
                }
                continue;
            }
            let parts: Vec<&str> = cleaned.split(',').map(str::trim).collect();
            if parts.len() < 3 {
                continue;
            }
            let rtype = parts[0].to_ascii_uppercase();
            if rtype == "IN-NAME" {
                let listener_name = parts[1].trim().trim_matches(['"', '\'']).trim();
                let target = parts[2].trim().trim_matches(['"', '\'']).trim();
                if !listener_name.is_empty() && !is_non_proxy_target(target) {
                    in_name_routed_listeners.insert(listener_name.to_string());
                    in_name_target_groups
                        .entry(listener_name.to_string())
                        .or_default()
                        .push(target.to_string());
                }
                continue;
            }
            let pattern = parts[1].trim_start_matches('.').to_ascii_lowercase();
            let target = parts[2].trim().trim_matches(['"', '\'']).trim();
            let has_no_resolve = parts[3..]
                .iter()
                .any(|p| p.eq_ignore_ascii_case("no-resolve"));
            if matches!(rtype.as_str(), "IP-CIDR" | "IP-CIDR6" | "GEOIP" | "IP-ASN") {
                if !has_no_resolve && !is_exempt_unresolved_ip_rule(&rtype, &pattern) {
                    seen_unresolved_ip_rule = true;
                }
                continue;
            }
            if !matches!(
                rtype.as_str(),
                "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE"
            ) || seen_unresolved_ip_rule
            {
                continue;
            }

            let is_claude = matches!(pattern.as_str(), "claude.ai" | "anthropic.com" | "claude.com")
                || (matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE")
                    && matches!(pattern.as_str(), "claude" | "anthropic"));
            let is_claude_fail_closed = is_claude || pattern == "anthropic-api.com";
            let is_persona = matches!(
                pattern.as_str(),
                "withpersona.com" | "persona.com" | "persona.org" | "yoti.com"
            ) || (rtype == "DOMAIN-KEYWORD"
                && matches!(pattern.as_str(), "withpersona" | "yoti"));
            let is_sift_rule = (matches!(rtype.as_str(), "DOMAIN" | "DOMAIN-SUFFIX")
                && matches!(pattern.as_str(), "sift.com" | "siftscience.com"))
                || (rtype == "DOMAIN-KEYWORD" && pattern == "sift");
            let is_hexagon_rule = (matches!(rtype.as_str(), "DOMAIN" | "DOMAIN-SUFFIX")
                && matches!(
                    pattern.as_str(),
                    "hexagon-cdn.com" | "hexagon-analytics.com"
                ))
                || (rtype == "DOMAIN-KEYWORD"
                    && matches!(
                        pattern.as_str(),
                        "hexagon" | "hexagon-cdn" | "hexagon-analytics"
                    ));
            let is_dd_keyword = rtype == "DOMAIN-KEYWORD" && pattern == "datadoghq";
            let is_dd_logs_domain = matches!(
                pattern.as_str(),
                "datadoghq.com" | "us5.datadoghq.com" | "http-intake.logs.us5.datadoghq.com"
            );
            let is_dd_aux_domain = matches!(
                pattern.as_str(),
                "browser-intake-datadoghq.com"
                    | "browser-intake-us5-datadoghq.com"
                    | "datadoghq.eu"
                    | "ddog-gov.com"
            );

            if target.eq_ignore_ascii_case("DIRECT") {
                let covered = |cat: &str| {
                    matched_domain_rules.contains(&format!("{cat}:{pattern}"))
                        || matched_domain_rules.contains(&format!("{cat}:*"))
                };
                if is_claude_fail_closed && !covered("claude") {
                    direct_shadowed_claude = true;
                }
                if is_persona && !covered("persona") {
                    direct_shadowed_persona = true;
                }
                if is_sift_rule && !covered("sift") {
                    direct_shadowed_sift = true;
                }
                if is_hexagon_rule && !covered("hexagon") {
                    direct_shadowed_hexagon = true;
                }
                if (is_dd_keyword || is_dd_logs_domain || is_dd_aux_domain) && !covered("datadog") {
                    direct_shadowed_datadog = true;
                }
            } else if !target.is_empty() && !is_reject_target(target) {
                if is_claude {
                    claude_group.get_or_insert_with(|| target.to_string());
                    matched_domain_rules.insert(format!("claude:{pattern}"));
                    if matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE") {
                        matched_domain_rules.insert("claude:*".to_string());
                    }
                }
                if is_persona {
                    kyc_groups.push(target.to_string());
                    matched_domain_rules.insert(format!("persona:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("persona:*".to_string());
                    }
                }
                if is_sift_rule {
                    has_sift_domain = true;
                    sift_groups.push(target.to_string());
                    matched_domain_rules.insert(format!("sift:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("sift:*".to_string());
                    }
                }
                if is_hexagon_rule {
                    has_hexagon_domain = true;
                    sift_groups.push(target.to_string());
                    matched_domain_rules.insert(format!("hexagon:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("hexagon:*".to_string());
                    }
                }
                if is_dd_keyword || is_dd_logs_domain || is_dd_aux_domain {
                    if is_dd_keyword || is_dd_logs_domain {
                        has_datadog_logs_rule = true;
                    }
                    datadog_groups.push(target.to_string());
                    matched_domain_rules.insert(format!("datadog:{pattern}"));
                    if is_dd_keyword {
                        matched_domain_rules.insert("datadog:*".to_string());
                    }
                }
            } else if target.eq_ignore_ascii_case("REJECT-DROP") {
                if is_claude_fail_closed {
                    fail_closed_claude = true;
                    matched_domain_rules.insert(format!("claude:{pattern}"));
                    if matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE") {
                        matched_domain_rules.insert("claude:*".to_string());
                    }
                }
                if is_persona {
                    fail_closed_persona = true;
                    matched_domain_rules.insert(format!("persona:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("persona:*".to_string());
                    }
                }
                if is_sift_rule {
                    fail_closed_sift = true;
                    matched_domain_rules.insert(format!("sift:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("sift:*".to_string());
                    }
                }
                if is_hexagon_rule {
                    fail_closed_hexagon = true;
                    matched_domain_rules.insert(format!("hexagon:{pattern}"));
                    if rtype == "DOMAIN-KEYWORD" {
                        matched_domain_rules.insert("hexagon:*".to_string());
                    }
                }
                if is_dd_keyword || is_dd_logs_domain {
                    fail_closed_datadog = true;
                    matched_domain_rules.insert(format!("datadog:{pattern}"));
                    if is_dd_keyword {
                        matched_domain_rules.insert("datadog:*".to_string());
                    }
                }
            }
        }
    }

    let mut groups = BTreeMap::<String, BTreeSet<u16>>::new();
    let mut catchall_count = 0;
    let mut routed_sub_rule_count = 0;
    let mut saw_listener_port_7890 = false;
    for listener in parsed_listeners {
        let Some(port) = listener.port else {
            continue;
        };
        if listener.is_proxy_type && port == 7890 {
            saw_listener_port_7890 = true;
        }
        if !listener.is_proxy_type || listener.explicit_non_proxy {
            continue;
        }
        let routed_by_in_name = listener
            .name
            .as_ref()
            .is_some_and(|n| in_name_routed_listeners.contains(n));
        let sub_rule = if listener.proxy_target.is_none() {
            listener.rule.as_ref().and_then(|rule| {
                let summary = sub_rule_summaries.get(rule);
                if summary.is_none_or(|s| s.routes_to_proxy) {
                    enabled_sub_rules.insert(rule.clone());
                }
                summary
            })
        } else {
            None
        };
        let routes_by_sub_rule = sub_rule.is_some_and(|rule| rule.routes_to_proxy);
        if routes_by_sub_rule {
            routed_sub_rule_count += 1;
        }
        let terminal = sub_rule.and_then(|rule| rule.match_target.as_ref());
        if terminal.is_some() {
            catchall_count += 1;
        }
        let dedicated = routes_by_sub_rule || routed_by_in_name || listener.proxy_target.is_some();
        if let Some(group) = listener.proxy_target.or_else(|| terminal.cloned()) {
            groups.entry(group).or_default().insert(port);
        } else if let Some(ref lname) = listener.name {
            if let Some(in_name_groups) = in_name_target_groups.get(lname) {
                for group in in_name_groups {
                    groups.entry(group.clone()).or_default().insert(port);
                }
            }
        }
        if dedicated {
            if !audit.dedicated_listener_ports.contains(&port) {
                audit.dedicated_listener_ports.push(port);
            }
            if !listener.loopback {
                audit.dedicated_listener_exposed_ports.push(port);
            }
            if listener.udp.unwrap_or(listener.supports_udp) {
                audit.dedicated_listener_udp_ports.push(port);
            }
        }
    }
    audit.shared_listener_target_groups = groups
        .into_values()
        .filter(|ports| ports.len() > 1)
        .map(|ports| {
            ports
                .into_iter()
                .map(|port| format!(":{port}"))
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect();
    audit.shared_listener_target_groups.sort();
    audit.dedicated_listener_exposed_ports.sort_unstable();
    audit.dedicated_listener_exposed_ports.dedup();
    audit.dedicated_listener_udp_ports.sort_unstable();
    audit.dedicated_listener_udp_ports.dedup();
    audit.dedicated_listener_port = audit.dedicated_listener_ports.first().copied();
    audit.default_clash_port_7890 = saw_root_port_7890
        || saw_listener_port_7890
        || audit.mixed_port == Some(7890)
        || audit.dedicated_listener_ports.contains(&7890);

    if !enabled_sub_rules.is_empty() {
        let all_enabled = |predicate: fn(&SubRuleSummary) -> bool| {
            enabled_sub_rules
                .iter()
                .all(|name| sub_rule_summaries.get(name).is_some_and(predicate))
        };
        audit.sub_rules_fake_ip_guarded = Some(all_enabled(|s| s.has_fake_ip_reject));
        audit.sub_rules_leak_guarded = Some(all_enabled(|s| {
            s.has_fake_ip_reject
                && s.has_quic_reject
                && s.has_stun_reject
                && s.match_target.is_some()
                && ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]
                    .iter()
                    .all(|cidr| s.lan_direct.contains(*cidr))
        }));
        audit.has_quic_reject |= all_enabled(|s| s.has_quic_reject);
    }
    let has_catchall_sub_rule_listener = catchall_count > 0 && catchall_count == routed_sub_rule_count;

    audit.has_claude_rules = !direct_shadowed_claude
        && (claude_group.is_some() || (has_catchall_sub_rule_listener && fail_closed_claude));
    audit.has_persona_rules = !direct_shadowed_persona
        && ((!kyc_groups.is_empty()
            && match &claude_group {
                Some(cg) => kyc_groups.iter().all(|kg| kg == cg),
                None => {
                    let first = &kyc_groups[0];
                    kyc_groups.iter().all(|kg| kg == first)
                }
            })
            || (has_catchall_sub_rule_listener && fail_closed_persona));
    audit.has_sift_rules = !direct_shadowed_sift
        && !direct_shadowed_hexagon
        && ((has_sift_domain
            && has_hexagon_domain
            && !sift_groups.is_empty()
            && match &claude_group {
                Some(cg) => sift_groups.iter().all(|sg| sg == cg),
                None => {
                    let first = &sift_groups[0];
                    sift_groups.iter().all(|sg| sg == first)
                }
            })
            || (has_catchall_sub_rule_listener && fail_closed_sift && fail_closed_hexagon));
    audit.has_telemetry_rules = !direct_shadowed_datadog
        && ((has_datadog_logs_rule
            && !datadog_groups.is_empty()
            && match &claude_group {
                Some(cg) => datadog_groups.iter().all(|dg| dg == cg),
                None => {
                    let first = &datadog_groups[0];
                    datadog_groups.iter().all(|dg| dg == first)
                }
            })
            || (has_catchall_sub_rule_listener && fail_closed_datadog));

    audit
}

fn candidate_mihomo_paths() -> Vec<(&'static str, PathBuf)> {
    let mut paths = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(appdata);
        paths.push((
            "clash-verge-rev",
            base.join("io.github.clash-verge-rev.clash-verge-rev")
                .join("clash-verge.yaml"),
        ));
        paths.push((
            "clash-party",
            base.join("mihomo-party").join("work").join("config.yaml"),
        ));
        paths.push(("flclash", base.join("com.follow").join("config.yaml")));
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(home) = std::env::var_os("HOME") {
        let base = PathBuf::from(home);
        paths.push((
            "clash-verge-rev",
            base.join(".local/share/io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml"),
        ));
        paths.push((
            "clash-verge-rev",
            base.join(
                "Library/Application Support/io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml",
            ),
        ));
        paths.push(("mihomo", base.join(".config/mihomo/config.yaml")));
    }
    paths
}

pub(super) fn inspect_local_mihomo() -> MihomoAudit {
    let discovery = config_source::running_core_configs();
    if discovery.status == "confirmed" {
        if let Some(content) = discovery
            .paths
            .first()
            .and_then(|path| {
                config_source::read_bounded_utf8(
                    path,
                    crate::generated_specs::MAX_MIHOMO_CONFIG_BYTES as u64,
                )
            })
        {
            let after = config_source::running_core_configs();
            let mut audit = audit_mihomo_yaml_structure(&content, Some("mihomo"));
            audit.config_source = Some("running_core".into());
            audit.config_source_status = Some(
                if after.status == "confirmed"
                    && after.paths == discovery.paths
                    && after.process_stamps == discovery.process_stamps
                {
                    "confirmed"
                } else {
                    "ambiguous"
                }
                .into(),
            );
            return audit;
        }
        return MihomoAudit {
            config_source: Some("running_core".into()),
            config_source_status: Some("unreadable".into()),
            ..Default::default()
        };
    }
    for (kind, path) in candidate_mihomo_paths() {
        // 限制最大读取 8 MiB，拒绝超大异常文件或符号链接。
        if let Some(content) = config_source::read_bounded_utf8(
            &path,
            crate::generated_specs::MAX_MIHOMO_CONFIG_BYTES as u64,
        ) {
            let mut audit = audit_mihomo_yaml_structure(&content, Some(kind));
            audit.config_source = Some("candidate_file".into());
            audit.config_source_status = Some(discovery.status.into());
            return audit;
        }
    }
    MihomoAudit {
        config_source_status: Some(discovery.status.into()),
        ..Default::default()
    }
}
