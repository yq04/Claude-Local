// [INPUT]: 本地 Mihomo/Clash 候选配置路径及 running_core 进程发现的受限只读 YAML 投影（最多 8 MiB）。
// [OUTPUT]: Mihomo 布尔/多端口专属监听（`dedicated_listener_ports` 同时覆盖 `proxy:`、`listeners[].rule` + `sub-rules:` 与 `IN-NAME`/`AND((IN-NAME,...))` 路由，校验子规则 `198.18.0.0/15,REJECT` 防漏并保留 `dedicated_listener_port` 兼容）/DNS 投影与按生效顺序（prepend-rules -> rules -> append-rules）的 Claude/Persona/Yoti/Sift+Hexagon/Datadog 分流一致性结构诊断。
// [POS]: risk_check 子模块：代理内核规则与 DNS 结构只读解析，显式跳过 proxies/authentication/secret 等敏感段落。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use super::{config_source, MihomoAudit};
use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

fn parse_yaml_bool(raw: &str) -> Option<bool> {
    let val = raw
        .split('#')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['"', '\'']);
    if val.eq_ignore_ascii_case("true") {
        Some(true)
    } else if val.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_yaml_u16(raw: &str) -> Option<u16> {
    raw.split('#')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['"', '\''])
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
}

// A deliberately narrow YAML projection: unsupported aliases/maps stay uncertain.
fn yaml_without_comment(line: &str) -> &str {
    let mut quote = None;
    let mut previous = ' ';
    for (i, ch) in line.char_indices() {
        if matches!(ch, '\'' | '"') && previous != '\\' {
            if quote == Some(ch) {
                quote = None;
            } else if quote.is_none() {
                quote = Some(ch);
            }
        }
        if ch == '#' && quote.is_none() && previous.is_whitespace() {
            return &line[..i];
        }
        previous = ch;
    }
    line
}

fn contains_yaml_anchor(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'&' {
            let starts_token =
                i == 0 || bytes[i - 1].is_ascii_whitespace() || matches!(bytes[i - 1], b'[' | b',');
            if starts_token {
                return true;
            }
        }
    }
    false
}

fn project_resolvers(raw: &str, audit: &mut MihomoAudit) {
    let raw = raw.trim().trim_start_matches('-').trim();
    if raw.is_empty() {
        return;
    }
    if raw.contains(['{', '}', '*', '|', '>']) || contains_yaml_anchor(raw) {
        audit.dns_projection_complete = false;
        return;
    }
    // Resolver URI query/fragment params (e.g. `#Group&h3=true`) are allowed; only booleans escape.
    for item in raw.trim_matches(['[', ']']).split(',') {
        let value = item.trim().trim_matches(['\'', '"']).to_ascii_lowercase();
        if value.is_empty() {
            continue;
        }
        if let Some(amp_pos) = value.find('&') {
            let has_uri_delim_before = value[..amp_pos].contains(['#', '?']);
            if !has_uri_delim_before {
                audit.dns_projection_complete = false;
                continue;
            }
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
            continue;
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
            // Unknown plaintext/system transports cannot establish a hardened DNS setup.
            audit.dns_projection_complete = false;
        }
    }
}

fn split_yaml_flow_sequence(inner: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    let mut nesting = 0usize;
    for (i, ch) in inner.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' && q == '"' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '[' | '{' => nesting += 1,
            ']' | '}' => nesting = nesting.saturating_sub(1),
            ',' if nesting == 0 => {
                items.push(inner[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(inner[start..].trim().to_string());
    items.retain(|value| !value.is_empty());
    items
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
        return extract_in_name_from_compound_rule(&synthetic);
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

fn is_reject_target(target: &str) -> bool {
    ["REJECT", "REJECT-DROP", "REJECT-NO-DROP"].iter().any(|value| target.eq_ignore_ascii_case(value))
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

fn extract_in_name_from_compound_rule(cleaned: &str) -> Vec<String> {
    extract_in_name_from_compound_rule_with_target(cleaned)
        .map(|(_, names)| names)
        .unwrap_or_default()
}

/// 仅对 Mihomo/Clash 配置做纯布尔/端口/规则命中特征扫描；跳过 proxies / proxy-providers 等敏感段落，零秘密提取。
pub fn audit_mihomo_yaml_structure(content: &str, client_kind: Option<&str>) -> MihomoAudit {
    let mut audit = MihomoAudit {
        detected: true,
        client_kind: client_kind.map(str::to_string),
        dns_projection_complete: true,
        ..Default::default()
    };

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Root,
        Tun,
        Dns,
        Listeners,
        SubRules,
        PrependRules,
        Rules,
        AppendRules,
        IgnoredSecret,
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

    let mut section = Section::Root;
    let mut saw_root_port_7890 = false;
    let mut dns_subkey = "";
    let mut dns_prefer_h3 = None;
    let mut dns_child_indent = None;
    let mut tun_child_indent = None;
    let mut tun_list_subkey = false;
    let mut listener_item_indent: Option<usize> = None;
    let mut listener_prop_indent: Option<usize> = None;
    let mut sub_rule_name_indent: Option<usize> = None;
    let mut current_sub_rule_name: Option<String> = None;
    let mut parsed_sub_rules: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut parsed_listeners: Vec<ParsedListener> = Vec::new();
    let mut current_listener: Option<ParsedListener> = None;
    let mut prepend_rule_lines: Vec<String> = Vec::new();
    let mut main_rule_lines: Vec<String> = Vec::new();
    let mut append_rule_lines: Vec<String> = Vec::new();

    let flush_listener =
        |listeners: &mut Vec<ParsedListener>, cur: &mut Option<ParsedListener>| {
            if let Some(listener) = cur.take() {
                if listener.port.is_some() || listener.name.is_some() {
                    listeners.push(listener);
                }
            }
        };
    let parse_listener_kv = |cur: &mut ParsedListener, k: &str, v: &str| {
        let k = k.trim();
        let v = v.trim().trim_matches(['"', '\'']).trim();
        match k {
            "name" if !v.is_empty() => cur.name = Some(v.to_string()),
            "type" => {
                let lower = v.to_ascii_lowercase();
                if matches!(lower.as_str(), "mixed" | "socks" | "socks5" | "http") {
                    cur.is_proxy_type = true;
                    cur.supports_udp = lower != "http";
                }
            }
            "port" => cur.port = parse_yaml_u16(v),
            "rule" if !v.is_empty() => cur.rule = Some(v.to_string()),
            "proxy" => {
                cur.explicit_non_proxy = !v.is_empty() && is_non_proxy_target(v);
                cur.proxy_target = (!is_non_proxy_target(v)).then(|| v.to_string());
            }
            "listen" => {
                let host = v.trim_matches(['[', ']']);
                cur.loopback = host.eq_ignore_ascii_case("localhost")
                    || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
            }
            "udp" => cur.udp = parse_yaml_bool(v),
            _ => {}
        }
    };

    for raw_line in content.lines() {
        let trimmed_comment = yaml_without_comment(raw_line).trim_end();
        if trimmed_comment.trim().is_empty() {
            continue;
        }
        let indent = trimmed_comment.len() - trimmed_comment.trim_start().len();
        let line = trimmed_comment.trim();

        if indent == 0 && !line.starts_with('-') {
            if section == Section::Listeners {
                flush_listener(&mut parsed_listeners, &mut current_listener);
            }
            dns_subkey = "";
            dns_child_indent = None;
            tun_child_indent = None;
            tun_list_subkey = false;
            listener_item_indent = None;
            listener_prop_indent = None;
            sub_rule_name_indent = None;
            current_sub_rule_name = None;
            if let Some((key, rest)) = line.split_once(':') {
                let key = key.trim();
                let rest = rest.trim();
                match key {
                    "mixed-port" => {
                        let parsed = parse_yaml_u16(rest);
                        if parsed == Some(7890) {
                            saw_root_port_7890 = true;
                        }
                        audit.mixed_port = parsed;
                        section = Section::Root;
                    }
                    "port" => {
                        let parsed = parse_yaml_u16(rest);
                        if parsed == Some(7890) {
                            saw_root_port_7890 = true;
                        }
                        if audit.mixed_port.is_none() {
                            audit.mixed_port = parsed;
                        }
                        section = Section::Root;
                    }
                    "socks-port" => {
                        let parsed = parse_yaml_u16(rest);
                        if parsed == Some(7890) {
                            saw_root_port_7890 = true;
                        }
                        if audit.mixed_port.is_none() {
                            audit.mixed_port = parsed;
                        }
                        section = Section::Root;
                    }
                    "allow-lan" => {
                        audit.allow_lan = parse_yaml_bool(rest);
                        section = Section::Root;
                    }
                    "tun" => {
                        section = Section::Tun;
                        if !rest.is_empty() {
                            audit.dns_projection_complete = false;
                        }
                    }
                    "dns" => {
                        section = Section::Dns;
                        if !rest.is_empty() {
                            audit.dns_projection_complete = false;
                        }
                    }
                    "listeners" => section = Section::Listeners,
                    "sub-rules" => section = Section::SubRules,
                    "prepend-rules" => section = Section::PrependRules,
                    "rules" => section = Section::Rules,
                    "append-rules" => section = Section::AppendRules,
                    // 显式跳过可能包含节点域名、密码、订阅链接与认证口令的所有段落。
                    "proxies" | "proxy-providers" | "authentication" | "secret" | "hosts" => {
                        section = Section::IgnoredSecret;
                    }
                    _ => section = Section::Root,
                }
            }
            continue;
        }

        match section {
            Section::IgnoredSecret | Section::Root => {}
            Section::Tun => {
                let child_indent = *tun_child_indent.get_or_insert(indent);
                if indent > child_indent && tun_list_subkey && line.starts_with('-') {
                    continue;
                }
                if indent != child_indent {
                    audit.dns_projection_complete = false;
                    continue;
                }
                if !line.starts_with('-') {
                    if let Some((k, v)) = line.split_once(':') {
                        let k = k.trim();
                        tun_list_subkey = matches!(
                            k,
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
                                | "exclude-package"
                        ) && v.trim().is_empty();
                        match k {
                            "enable" => audit.tun_enabled = parse_yaml_bool(v),
                            "strict-route" => audit.tun_strict_route = parse_yaml_bool(v),
                            _ => {}
                        }
                    } else {
                        tun_list_subkey = false;
                    }
                }
            }
            Section::Dns => {
                let child_indent = *dns_child_indent.get_or_insert(indent);
                if indent == child_indent && !line.starts_with('-') {
                    if let Some((k, v)) = line.split_once(':') {
                        let k = k.trim();
                        let v = v.trim();
                        dns_subkey = match k {
                            "nameserver" => "nameserver",
                            "fallback" => "fallback",
                            "nameserver-policy" => "nameserver-policy",
                            "proxy-server-nameserver" => "proxy-server-nameserver",
                            "default-nameserver" => "default-nameserver",
                            _ => "",
                        };
                        match k {
                            "enable" => audit.dns_enabled = parse_yaml_bool(v),
                            "enhanced-mode" => {
                                let mode = v.trim_matches(['"', '\'']);
                                if matches!(mode, "fake-ip" | "redir-host" | "normal") {
                                    audit.dns_enhanced_mode = Some(mode.to_ascii_lowercase());
                                } else {
                                    audit.dns_projection_complete = false;
                                }
                            }
                            "respect-rules" => audit.dns_respect_rules = parse_yaml_bool(v),
                            "ipv6" => audit.dns_ipv6_enabled = parse_yaml_bool(v),
                            "prefer-h3" => dns_prefer_h3 = parse_yaml_bool(v),
                            "nameserver-policy" => audit.dns_has_nameserver_policy = true,
                            _ => {}
                        }
                        if matches!(dns_subkey, "nameserver" | "fallback") {
                            project_resolvers(v, &mut audit);
                        }
                        if dns_subkey == "nameserver-policy" && !v.is_empty() {
                            audit.dns_projection_complete = false;
                        }
                    }
                } else {
                    if matches!(dns_subkey, "nameserver" | "fallback" | "nameserver-policy") {
                        let resolver =
                            if dns_subkey == "nameserver-policy" && !line.starts_with('-') {
                                line.split_once(": ").map(|(_, v)| v).unwrap_or("")
                            } else {
                                line
                            };
                        project_resolvers(resolver, &mut audit);
                    }
                    if dns_subkey == "nameserver-policy" {
                        audit.dns_has_nameserver_policy = true;
                    }
                }
            }
            Section::Listeners => {
                let item = if let Some(rest) = line.strip_prefix('-') {
                    let item_indent = *listener_item_indent.get_or_insert(indent);
                    if indent != item_indent {
                        // Nested sequence under a listener sub-key (e.g. `users:\n  - username: ...`).
                        continue;
                    }
                    flush_listener(&mut parsed_listeners, &mut current_listener);
                    current_listener = Some(ParsedListener::default());
                    listener_prop_indent = None;
                    rest.trim()
                } else {
                    if let Some(item_indent) = listener_item_indent {
                        if indent <= item_indent {
                            continue;
                        }
                        let prop_indent = *listener_prop_indent.get_or_insert(indent);
                        if indent != prop_indent {
                            continue;
                        }
                    }
                    line
                };
                if item.is_empty() {
                    continue;
                }
                let cur = current_listener.get_or_insert_with(ParsedListener::default);
                if let Some(inner) = item.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    for pair in split_yaml_flow_sequence(inner) {
                        if let Some((k, v)) = pair.split_once(':') {
                            parse_listener_kv(cur, k, v);
                        }
                    }
                } else if let Some((k, v)) = item.split_once(':') {
                    parse_listener_kv(cur, k, v);
                }
            }
            Section::SubRules => {
                if !line.starts_with('-') {
                    if let Some((k, rest)) = line.split_once(':') {
                        let name_indent = *sub_rule_name_indent.get_or_insert(indent);
                        if indent == name_indent {
                            let sub_name = k.trim().trim_matches(['"', '\'']).trim();
                            if !sub_name.is_empty() {
                                current_sub_rule_name = Some(sub_name.to_string());
                                let entry =
                                    parsed_sub_rules.entry(sub_name.to_string()).or_default();
                                let trimmed_rest = rest.trim();
                                if let Some(inner) = trimmed_rest
                                    .strip_prefix('[')
                                    .and_then(|s| s.strip_suffix(']'))
                                {
                                    for cleaned in split_yaml_flow_sequence(inner) {
                                        entry.push(format!("- {cleaned}"));
                                    }
                                }
                            } else {
                                current_sub_rule_name = None;
                            }
                        }
                    }
                } else if let Some(ref sub_name) = current_sub_rule_name {
                    if sub_rule_name_indent.is_none_or(|ni| indent >= ni) {
                        parsed_sub_rules
                            .entry(sub_name.clone())
                            .or_default()
                            .push(line.to_string());
                    }
                }
            }
            Section::PrependRules => {
                prepend_rule_lines.push(line.to_string());
            }
            Section::Rules => {
                main_rule_lines.push(line.to_string());
            }
            Section::AppendRules => {
                append_rule_lines.push(line.to_string());
            }
        }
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
            if let (Ok(ip), Ok(prefix)) =
                (ip_str.parse::<Ipv4Addr>(), prefix_str.parse::<u8>())
            {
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

    if section == Section::Listeners {
        flush_listener(&mut parsed_listeners, &mut current_listener);
    }

    audit.dns_respect_rules_prefer_h3_conflict = audit.dns_respect_rules == Some(true) && dns_prefer_h3 == Some(true);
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
    'main_rules: for section_lines in [&prepend_rule_lines, &main_rule_lines, &append_rule_lines] {
        for line in section_lines {
            if let Some(rule_item) = line.strip_prefix('-') {
                let cleaned = rule_item.trim().trim_matches(['"', '\'']).trim();
                let upper_head = cleaned.to_ascii_uppercase();
                if upper_head.starts_with("MATCH,") || upper_head == "MATCH" {
                    break 'main_rules;
                }
                let lower = line.to_ascii_lowercase();
                if (lower.contains("443") && lower.contains("udp") && lower.contains("reject"))
                    || (lower.contains("quic") && lower.contains("reject"))
                {
                    audit.has_quic_reject = true;
                }
                if lower.contains("geoip,cn") || lower.contains("geoip, cn") {
                    audit.has_geoip_cn = true;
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
                if parts.len() >= 3 {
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
                    if matches!(
                        rtype.as_str(),
                        "IP-CIDR" | "IP-CIDR6" | "GEOIP" | "IP-ASN"
                    ) {
                        if !has_no_resolve && !is_exempt_unresolved_ip_rule(&rtype, &pattern) {
                            seen_unresolved_ip_rule = true;
                        }
                        continue;
                    }
                    if matches!(
                        rtype.as_str(),
                        "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE"
                    ) && !seen_unresolved_ip_rule
                    {
                        let is_claude = matches!(
                            pattern.as_str(),
                            "claude.ai" | "anthropic.com" | "claude.com"
                        ) || (matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE")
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
                        let is_hexagon_rule =
                            (matches!(rtype.as_str(), "DOMAIN" | "DOMAIN-SUFFIX")
                                && matches!(
                                    pattern.as_str(),
                                    "hexagon-cdn.com" | "hexagon-analytics.com"
                                ))
                                || (rtype == "DOMAIN-KEYWORD"
                                    && matches!(
                                        pattern.as_str(),
                                        "hexagon" | "hexagon-cdn" | "hexagon-analytics"
                                    ));
                        let is_dd_keyword =
                            rtype == "DOMAIN-KEYWORD" && pattern == "datadoghq";
                        let is_dd_logs_domain = matches!(
                            pattern.as_str(),
                            "datadoghq.com"
                                | "us5.datadoghq.com"
                                | "http-intake.logs.us5.datadoghq.com"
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
                            if (is_dd_keyword || is_dd_logs_domain || is_dd_aux_domain)
                                && !covered("datadog")
                            {
                                direct_shadowed_datadog = true;
                            }
                        } else if !target.is_empty()
                            && !target.eq_ignore_ascii_case("REJECT")
                            && !target.eq_ignore_ascii_case("REJECT-DROP")
                            && !target.eq_ignore_ascii_case("REJECT-NO-DROP")
                        {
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
            }
        }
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

    let inspect_sub_rule_table = |lines: &[String]| -> SubRuleSummary {
        let mut summary = SubRuleSummary::default();
        let mut has_explicit_proxy_rule = false;
        for line in lines {
            let Some(rule_item) = line.strip_prefix('-') else { continue; };
            let cleaned = rule_item.trim().trim_matches(['"', '\'']).trim();
            let compact = cleaned.split_whitespace().collect::<String>().to_ascii_uppercase();
            if compact.starts_with("AND,") && compact.contains("(NETWORK,UDP)") {
                let rejects = compact.rsplit_once(',').is_some_and(|(_, action)| is_reject_target(action));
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
            let [rtype, pattern, target, extra @ ..] = parts.as_slice() else { continue; };
            if rtype.eq_ignore_ascii_case("IP-CIDR")
                && *pattern == "198.18.0.0/15" && is_reject_target(target)
            {
                summary.has_fake_ip_reject = true;
            }
            if rtype.eq_ignore_ascii_case("DOMAIN-KEYWORD") && pattern.eq_ignore_ascii_case("stun")
                && is_reject_target(target)
            {
                summary.has_stun_reject = true;
            }
            if rtype.eq_ignore_ascii_case("IP-CIDR") && target.eq_ignore_ascii_case("DIRECT")
                && extra.iter().any(|flag| flag.eq_ignore_ascii_case("no-resolve"))
            {
                summary.lan_direct.insert((*pattern).to_string());
            }
            if !is_non_proxy_target(target)
                && matches!(rtype.to_ascii_uppercase().as_str(),
                    "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE" | "IP-CIDR" | "IP-CIDR6")
            {
                has_explicit_proxy_rule = true;
            }
        }
        summary.routes_to_proxy = summary.match_target.is_some() || has_explicit_proxy_rule;
        summary
    };

    let sub_rule_summaries: BTreeMap<String, SubRuleSummary> = parsed_sub_rules
        .iter()
        .map(|(name, lines)| (name.clone(), inspect_sub_rule_table(lines)))
        .collect();

    for line in prepend_rule_lines.iter().chain(&main_rule_lines).chain(&append_rule_lines) {
        let rule = line.trim_start_matches('-').trim().trim_matches(['"', '\'']);
        let Some((kind, rest)) = rule.split_once(',') else { continue; };
        if kind.eq_ignore_ascii_case("MATCH") {
            break;
        }
        if kind.eq_ignore_ascii_case("SUB-RULE") {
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
    }
    let mut groups = BTreeMap::<String, std::collections::BTreeSet<u16>>::new();
    let mut catchall_count = 0;
    let mut routed_sub_rule_count = 0;
    let mut saw_listener_port_7890 = false;
    for listener in parsed_listeners {
        let Some(port) = listener.port else { continue; };
        if listener.is_proxy_type && port == 7890 {
            saw_listener_port_7890 = true;
        }
        if !listener.is_proxy_type || listener.explicit_non_proxy {
            continue;
        }
        let routed_by_in_name = listener.name.as_ref().is_some_and(|n| in_name_routed_listeners.contains(n));
        let sub_rule = if listener.proxy_target.is_none() {
            listener.rule.as_ref().and_then(|rule| {
                let summary = sub_rule_summaries.get(rule);
                if summary.is_none_or(|s| s.routes_to_proxy) {
                    enabled_sub_rules.insert(rule.clone());
                }
                summary
            })
        } else { None };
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
    audit.shared_listener_target_groups = groups.into_values().filter(|ports| ports.len() > 1)
        .map(|ports| ports.into_iter().map(|port| format!(":{port}")).collect::<Vec<_>>().join(" / "))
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
        let all_enabled = |predicate: fn(&SubRuleSummary) -> bool| enabled_sub_rules.iter()
            .all(|name| sub_rule_summaries.get(name).is_some_and(predicate));
        audit.sub_rules_fake_ip_guarded = Some(all_enabled(|s| s.has_fake_ip_reject));
        audit.sub_rules_leak_guarded = Some(all_enabled(|s| {
            s.has_fake_ip_reject && s.has_quic_reject && s.has_stun_reject && s.match_target.is_some()
                && ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]
                    .iter().all(|cidr| s.lan_direct.contains(*cidr))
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
            base.join("Library/Application Support/io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml"),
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
            .and_then(|path| config_source::read_bounded_utf8(path, 8 * 1024 * 1024))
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
        if let Some(content) = config_source::read_bounded_utf8(&path, 8 * 1024 * 1024) {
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
