// [INPUT]: 本地 Mihomo/Clash 候选配置路径及 running_core 进程发现的受限只读 YAML 投影（最多 2 MiB）。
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

fn project_resolvers(raw: &str, audit: &mut MihomoAudit) {
    let raw = raw.trim().trim_start_matches('-').trim();
    if raw.is_empty() {
        return;
    }
    if raw.contains(['{', '}', '&', '*', '|', '>']) {
        audit.dns_projection_complete = false;
        return;
    }
    // Resolver URI query fragments are retained; only resulting booleans escape this function.
    for item in raw.trim_matches(['[', ']']).split(',') {
        let value = item.trim().trim_matches(['\'', '"']).to_ascii_lowercase();
        if value.is_empty() {
            continue;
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
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote == Some('"') {
            escaped = true;
            cur.push(ch);
            continue;
        }
        if matches!(ch, '"' | '\'') {
            if quote == Some(ch) {
                quote = None;
                continue;
            }
            if quote.is_none() && cur.trim().is_empty() {
                cur.clear();
                quote = Some(ch);
                continue;
            }
        }
        if ch == ',' && quote.is_none() {
            let cleaned = cur.trim().trim_matches(['"', '\'']).trim();
            if !cleaned.is_empty() {
                items.push(cleaned.to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(ch);
    }
    let cleaned = cur.trim().trim_matches(['"', '\'']).trim();
    if !cleaned.is_empty() {
        items.push(cleaned.to_string());
    }
    items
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

fn extract_in_name_from_compound_rule(cleaned: &str) -> Vec<String> {
    let Some((op, after_op)) = cleaned.split_once(',') else {
        return Vec::new();
    };
    let op_upper = op.trim().to_ascii_uppercase();
    if !matches!(op_upper.as_str(), "AND" | "OR") {
        return Vec::new();
    }
    let expr = after_op.trim();
    if !expr.starts_with('(') {
        return Vec::new();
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
    let Some(end) = close_idx else {
        return Vec::new();
    };
    let rest = expr[end + 1..].trim();
    let Some(after_comma) = rest.strip_prefix(',') else {
        return Vec::new();
    };
    let target = after_comma.split(',').next().unwrap_or("").trim();
    if is_non_proxy_target(target) {
        return Vec::new();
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
    out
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
        IgnoredSecretSection,
    }

    #[derive(Default)]
    struct ParsedListener {
        name: Option<String>,
        port: Option<u16>,
        has_proxy: bool,
        explicit_non_proxy: bool,
        is_proxy_type: bool,
        rule: Option<String>,
    }

    let mut section = Section::Root;
    let mut dns_subkey = "";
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
                }
            }
            "port" => cur.port = parse_yaml_u16(v),
            "rule" if !v.is_empty() => cur.rule = Some(v.to_string()),
            "proxy" => {
                if is_non_proxy_target(v) {
                    cur.has_proxy = false;
                    cur.explicit_non_proxy = true;
                } else {
                    cur.has_proxy = true;
                    cur.explicit_non_proxy = false;
                }
            }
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
                        audit.mixed_port = parse_yaml_u16(rest);
                        section = Section::Root;
                    }
                    "port" if audit.mixed_port.is_none() => {
                        audit.mixed_port = parse_yaml_u16(rest);
                        section = Section::Root;
                    }
                    "socks-port" if audit.mixed_port.is_none() => {
                        audit.mixed_port = parse_yaml_u16(rest);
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
                        section = Section::IgnoredSecretSection;
                    }
                    _ => section = Section::Root,
                }
            }
            continue;
        }

        match section {
            Section::IgnoredSecretSection | Section::Root => {}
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
                let item = if line.starts_with('-') {
                    let item_indent = *listener_item_indent.get_or_insert(indent);
                    if indent != item_indent {
                        // Nested sequence under a listener sub-key (e.g. `users:\n  - username: ...`).
                        continue;
                    }
                    flush_listener(&mut parsed_listeners, &mut current_listener);
                    current_listener = Some(ParsedListener::default());
                    listener_prop_indent = None;
                    line[1..].trim()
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
                    for pair in inner.split(',') {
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

    fn is_exempt_unresolved_ip_rule(pattern: &str) -> bool {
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

    let mut seen_unresolved_ip_rule = false;
    let mut in_name_routed_listeners: HashSet<String> = HashSet::new();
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

    // Evaluate sections in Mihomo runtime precedence order (`prepend-rules` -> `rules` -> `append-rules`),
    // tracking unresolved IP-CIDR/GEOIP rules strictly in that effective order so later YAML sections
    // cannot retroactively shadow higher-precedence `prepend-rules:`.
    for section_lines in [&prepend_rule_lines, &main_rule_lines, &append_rule_lines] {
        for line in section_lines {
            let lower = line.to_ascii_lowercase();
            if (lower.contains("443") && lower.contains("udp") && lower.contains("reject"))
                || (lower.contains("quic") && lower.contains("reject"))
            {
                audit.has_quic_reject = true;
            }
            if lower.contains("geoip,cn") || lower.contains("geoip, cn") {
                audit.has_geoip_cn = true;
            }
            if let Some(rule_item) = line.strip_prefix('-') {
                let cleaned = rule_item.trim().trim_matches(['"', '\'']).trim();
                let upper_head = cleaned.to_ascii_uppercase();
                if upper_head.starts_with("AND,")
                    || upper_head.starts_with("OR,")
                    || upper_head.starts_with("NOT,")
                {
                    for listener_name in extract_in_name_from_compound_rule(cleaned) {
                        in_name_routed_listeners.insert(listener_name);
                    }
                    continue;
                }
                let parts: Vec<&str> = cleaned.split(',').map(str::trim).collect();
                if parts.len() >= 3 {
                    let rtype = parts[0].to_ascii_uppercase();
                    if rtype == "IN-NAME" {
                        let listener_name = parts[1].trim().trim_matches(['"', '\'']).trim();
                        if !listener_name.is_empty() && !is_non_proxy_target(parts[2]) {
                            in_name_routed_listeners.insert(listener_name.to_string());
                        }
                        continue;
                    }
                    let pattern = parts[1].trim_start_matches('.').to_ascii_lowercase();
                    let target = parts[2];
                    let has_no_resolve = parts[3..]
                        .iter()
                        .any(|p| p.eq_ignore_ascii_case("no-resolve"));
                    if matches!(
                        rtype.as_str(),
                        "IP-CIDR" | "IP-CIDR6" | "GEOIP" | "IP-ASN"
                    ) {
                        if !has_no_resolve && !is_exempt_unresolved_ip_rule(&pattern) {
                            seen_unresolved_ip_rule = true;
                        }
                        continue;
                    }
                    if matches!(
                        rtype.as_str(),
                        "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE"
                    ) && !target.is_empty()
                        && !target.eq_ignore_ascii_case("DIRECT")
                        && !target.eq_ignore_ascii_case("REJECT")
                        && !target.eq_ignore_ascii_case("REJECT-DROP")
                        && !target.eq_ignore_ascii_case("REJECT-NO-DROP")
                        && !seen_unresolved_ip_rule
                    {
                        if matches!(
                            pattern.as_str(),
                            "claude.ai" | "anthropic.com" | "claude.com"
                        ) || (matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE")
                            && matches!(pattern.as_str(), "claude" | "anthropic"))
                        {
                            claude_group.get_or_insert_with(|| target.to_string());
                        }
                        if matches!(
                            pattern.as_str(),
                            "withpersona.com" | "persona.com" | "persona.org" | "yoti.com"
                        ) || (rtype == "DOMAIN-KEYWORD"
                            && matches!(pattern.as_str(), "withpersona" | "yoti"))
                        {
                            kyc_groups.push(target.to_string());
                        }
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
                        if is_sift_rule {
                            has_sift_domain = true;
                            sift_groups.push(target.to_string());
                        }
                        if is_hexagon_rule {
                            has_hexagon_domain = true;
                            sift_groups.push(target.to_string());
                        }
                        let is_dd_keyword =
                            rtype == "DOMAIN-KEYWORD" && pattern == "datadoghq";
                        let is_dd_logs_domain = matches!(
                            pattern.as_str(),
                            "datadoghq.com" | "http-intake.logs.us5.datadoghq.com"
                        );
                        let is_dd_aux_domain = matches!(
                            pattern.as_str(),
                            "browser-intake-datadoghq.com"
                                | "browser-intake-us5-datadoghq.com"
                                | "datadoghq.eu"
                                | "ddog-gov.com"
                        );
                        if is_dd_keyword || is_dd_logs_domain || is_dd_aux_domain {
                            if is_dd_keyword || is_dd_logs_domain {
                                has_datadog_logs_rule = true;
                            }
                            datadog_groups.push(target.to_string());
                        }
                    } else if matches!(
                        rtype.as_str(),
                        "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE"
                    ) && target.eq_ignore_ascii_case("REJECT-DROP")
                        && !seen_unresolved_ip_rule
                    {
                        if matches!(
                            pattern.as_str(),
                            "claude.ai" | "anthropic.com" | "claude.com" | "anthropic-api.com"
                        ) || (matches!(rtype.as_str(), "DOMAIN-KEYWORD" | "GEOSITE")
                            && matches!(pattern.as_str(), "claude" | "anthropic"))
                        {
                            fail_closed_claude = true;
                        }
                        if matches!(
                            pattern.as_str(),
                            "withpersona.com" | "persona.com" | "persona.org" | "yoti.com"
                        ) || (rtype == "DOMAIN-KEYWORD"
                            && matches!(pattern.as_str(), "withpersona" | "yoti"))
                        {
                            fail_closed_persona = true;
                        }
                        if (matches!(rtype.as_str(), "DOMAIN" | "DOMAIN-SUFFIX")
                            && matches!(pattern.as_str(), "sift.com" | "siftscience.com"))
                            || (rtype == "DOMAIN-KEYWORD" && pattern == "sift")
                        {
                            fail_closed_sift = true;
                        }
                        if (matches!(rtype.as_str(), "DOMAIN" | "DOMAIN-SUFFIX")
                            && matches!(
                                pattern.as_str(),
                                "hexagon-cdn.com" | "hexagon-analytics.com"
                            ))
                            || (rtype == "DOMAIN-KEYWORD"
                                && matches!(
                                    pattern.as_str(),
                                    "hexagon" | "hexagon-cdn" | "hexagon-analytics"
                                ))
                        {
                            fail_closed_hexagon = true;
                        }
                        if (rtype == "DOMAIN-KEYWORD" && pattern == "datadoghq")
                            || matches!(
                                pattern.as_str(),
                                "datadoghq.com" | "http-intake.logs.us5.datadoghq.com"
                            )
                        {
                            fail_closed_datadog = true;
                        }
                    }
                }
            }
        }
    }

    #[derive(Default)]
    struct SubRuleSummary {
        routes_to_proxy: bool,
        has_catchall_proxy: bool,
        has_fake_ip_reject: bool,
        has_quic_reject: bool,
    }

    let inspect_sub_rule_table = |lines: &[String]| -> SubRuleSummary {
        let mut summary = SubRuleSummary::default();
        let mut match_target: Option<String> = None;
        let mut has_explicit_proxy_rule = false;
        for line in lines {
            let lower = line.to_ascii_lowercase();
            if (lower.contains("443") && lower.contains("udp") && lower.contains("reject"))
                || (lower.contains("quic") && lower.contains("reject"))
            {
                summary.has_quic_reject = true;
            }
            let Some(rule_item) = line.strip_prefix('-') else {
                continue;
            };
            let cleaned = rule_item.trim().trim_matches(['"', '\'']).trim();
            let parts: Vec<&str> = cleaned.split(',').map(str::trim).collect();
            if parts.len() >= 2 && parts[0].eq_ignore_ascii_case("MATCH") {
                match_target = Some(parts[1].to_string());
                break;
            }
            if parts.len() >= 3 {
                let rtype = parts[0].to_ascii_uppercase();
                let pattern = parts[1].trim().to_ascii_lowercase();
                let target = parts[2].trim();
                if rtype == "IP-CIDR"
                    && pattern == "198.18.0.0/15"
                    && (target.eq_ignore_ascii_case("REJECT")
                        || target.eq_ignore_ascii_case("REJECT-DROP")
                        || target.eq_ignore_ascii_case("REJECT-NO-DROP"))
                {
                    summary.has_fake_ip_reject = true;
                    continue;
                }
                if !is_non_proxy_target(target)
                    && matches!(
                        rtype.as_str(),
                        "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" | "GEOSITE" | "IP-CIDR" | "IP-CIDR6"
                    )
                {
                    has_explicit_proxy_rule = true;
                }
            }
        }
        if let Some(ref mt) = match_target {
            if !is_non_proxy_target(mt) {
                summary.has_catchall_proxy = true;
                summary.routes_to_proxy = true;
            } else {
                summary.routes_to_proxy = has_explicit_proxy_rule;
            }
        } else {
            summary.routes_to_proxy = has_explicit_proxy_rule;
        }
        summary
    };

    let sub_rule_summaries: BTreeMap<String, SubRuleSummary> = parsed_sub_rules
        .iter()
        .map(|(name, lines)| (name.clone(), inspect_sub_rule_table(lines)))
        .collect();

    let mut matched_sub_rule_count = 0usize;
    let mut guarded_sub_rule_count = 0usize;
    let mut has_catchall_sub_rule_listener = false;

    for listener in parsed_listeners {
        let Some(port) = listener.port else {
            continue;
        };
        if !listener.is_proxy_type {
            continue;
        }
        let routed_by_in_name = !listener.explicit_non_proxy
            && listener
                .name
                .as_deref()
                .is_some_and(|n| in_name_routed_listeners.contains(n));
        let sub_rule_match = if !listener.explicit_non_proxy {
            listener
                .rule
                .as_deref()
                .and_then(|rn| sub_rule_summaries.get(rn))
                .filter(|s| s.routes_to_proxy)
        } else {
            None
        };
        if let Some(sr) = sub_rule_match {
            matched_sub_rule_count += 1;
            if sr.has_fake_ip_reject {
                guarded_sub_rule_count += 1;
            }
            if sr.has_quic_reject {
                audit.has_quic_reject = true;
            }
            if sr.has_catchall_proxy {
                has_catchall_sub_rule_listener = true;
            }
        }
        if (listener.has_proxy || routed_by_in_name || sub_rule_match.is_some())
            && !audit.dedicated_listener_ports.contains(&port)
        {
            audit.dedicated_listener_ports.push(port);
        }
    }
    audit.dedicated_listener_port = audit.dedicated_listener_ports.first().copied();
    audit.sub_rules_fake_ip_guarded = if matched_sub_rule_count > 0 {
        Some(guarded_sub_rule_count == matched_sub_rule_count)
    } else {
        None
    };

    audit.has_claude_rules =
        claude_group.is_some() || (has_catchall_sub_rule_listener && fail_closed_claude);
    audit.has_persona_rules = (!kyc_groups.is_empty()
        && match &claude_group {
            Some(cg) => kyc_groups.iter().all(|kg| kg == cg),
            None => {
                let first = &kyc_groups[0];
                kyc_groups.iter().all(|kg| kg == first)
            }
        })
        || (has_catchall_sub_rule_listener && fail_closed_persona);
    audit.has_sift_rules = (has_sift_domain
        && has_hexagon_domain
        && !sift_groups.is_empty()
        && match &claude_group {
            Some(cg) => sift_groups.iter().all(|sg| sg == cg),
            None => {
                let first = &sift_groups[0];
                sift_groups.iter().all(|sg| sg == first)
            }
        })
        || (has_catchall_sub_rule_listener && fail_closed_sift && fail_closed_hexagon);
    audit.has_telemetry_rules = (has_datadog_logs_rule
        && !datadog_groups.is_empty()
        && match &claude_group {
            Some(cg) => datadog_groups.iter().all(|dg| dg == cg),
            None => {
                let first = &datadog_groups[0];
                datadog_groups.iter().all(|dg| dg == first)
            }
        })
        || (has_catchall_sub_rule_listener && fail_closed_datadog);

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
            .and_then(|path| config_source::read_bounded_utf8(path, 2 * 1024 * 1024))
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
        // 限制最大读取 2 MiB，拒绝超大异常文件或符号链接。
        if let Some(content) = config_source::read_bounded_utf8(&path, 2 * 1024 * 1024) {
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
