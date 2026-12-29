// [INPUT]: UTF-8 Mihomo/Clash 配置文件文本（已做 8 MiB 文件大小上限与非符号链接校验）。
// [OUTPUT]: 纯 Rust 零依赖 YAML 1.2 AST 解析器（支持块式/流式映射与序列、`&anchor`/`*alias`/`<<:` 合并键、单双引号转义、`।`/`>` 块标量与注释剥离；顶层敏感段零分配跳过，强制 Billion Laughs 深度/别名展开/总节点配额防炸弹）。
// [POS]: `risk_check` 子模块：为 `mihomo.rs` 提供安全有界、零凭据留存的结构化 YAML 投影。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use std::collections::BTreeMap;

pub(crate) const MAX_YAML_BYTES: usize = crate::generated_specs::MAX_MIHOMO_CONFIG_BYTES;
pub(crate) const MAX_YAML_DEPTH: usize = 16;
pub(crate) const MAX_ALIAS_EXPANSIONS: usize = 2048;
pub(crate) const MAX_YAML_NODES: usize = 150_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum YamlNode {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Seq(Vec<YamlNode>),
    Map(Vec<(String, YamlNode)>),
}

impl YamlNode {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Str(s) => {
                if s.eq_ignore_ascii_case("true") {
                    Some(true)
                } else if s.eq_ignore_ascii_case("false") {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(crate) fn as_u16(&self) -> Option<u16> {
        match self {
            Self::Int(n) => u16::try_from(*n).ok().filter(|p| *p > 0),
            Self::Str(s) => s.trim().parse::<u16>().ok().filter(|p| *p > 0),
            _ => None,
        }
    }

    pub(crate) fn as_seq(&self) -> Option<&[YamlNode]> {
        match self {
            Self::Seq(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub(crate) fn as_map(&self) -> Option<&[(String, YamlNode)]> {
        match self {
            Self::Map(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn get(&self, key: &str) -> Option<&YamlNode> {
        let entries = self.as_map()?;
        entries
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    pub(crate) fn to_scalar_string(&self) -> Option<String> {
        match self {
            Self::Str(s) => Some(s.clone()),
            Self::Int(n) => Some(n.to_string()),
            Self::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct ParsedYamlDoc {
    pub root: Vec<(String, YamlNode)>,
    pub had_limits_or_errors: bool,
    pub saw_unresolved_alias: bool,
    pub saw_flow_map_at_dns_or_tun: bool,
    pub saw_alias_at_dns: bool,
}

impl ParsedYamlDoc {
    pub(crate) fn get(&self, key: &str) -> Option<&YamlNode> {
        self.root
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

struct Line<'a> {
    indent: usize,
    raw: &'a str,
    text: &'a str,
}

struct Parser<'a> {
    lines: Vec<Line<'a>>,
    pos: usize,
    anchors: BTreeMap<String, YamlNode>,
    node_count: usize,
    alias_expansions: usize,
    had_error: bool,
    saw_unresolved_alias: bool,
    saw_flow_map_at_dns_or_tun: bool,
    saw_alias_at_dns: bool,
    in_dns_section: bool,
}

fn is_ignored_secret_root_key(key: &str) -> bool {
    matches!(
        key,
        "proxies" | "proxy-providers" | "authentication" | "secret" | "hosts"
    )
}

pub(crate) fn strip_yaml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                prev = ch;
                continue;
            }
            if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            prev = ch;
            continue;
        }
        if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            prev = ch;
            continue;
        }
        if ch == '#' && prev.is_whitespace() {
            return &line[..i];
        }
        prev = ch;
    }
    line
}

fn find_mapping_colon(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut flow_depth = 0usize;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '[' | '{' => flow_depth += 1,
            ']' | '}' => flow_depth = flow_depth.saturating_sub(1),
            ':' if flow_depth == 0 => {
                let next = bytes.get(i + 1).copied();
                if next.is_none() || matches!(next, Some(b' ' | b'\t')) {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn unquote_scalar(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        let inner = &s[1..s.len() - 1];
        return Some(inner.replace("''", "'"));
    }
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('/') => out.push('/'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        return Some(out);
    }
    None
}

fn is_valid_anchor_char(b: u8) -> bool {
    !b.is_ascii_whitespace() && !matches!(b, b',' | b'[' | b']' | b'{' | b'}')
}

/// Extract leading `&anchor` token if present at the very start of a value expression.
/// Does NOT misclassify `#Group&h3=true` or `?a=1&b=2` inside URLs because `&` must be at index 0.
fn peel_leading_anchor(raw: &str) -> (Option<&str>, &str) {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix('&') {
        let end = rest
            .as_bytes()
            .iter()
            .position(|&b| !is_valid_anchor_char(b))
            .unwrap_or(rest.len());
        if end > 0 {
            let name = &rest[..end];
            let tail = rest[end..].trim_start();
            return (Some(name), tail);
        }
    }
    (None, trimmed)
}

fn parse_alias_name(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix('*')?;
    if rest.is_empty() || !rest.as_bytes().iter().all(|&b| is_valid_anchor_char(b)) {
        return None;
    }
    Some(rest)
}

fn is_block_scalar_header(raw: &str) -> Option<char> {
    let trimmed = raw.trim();
    let first = trimmed.chars().next()?;
    if !matches!(first, '|' | '>') {
        return None;
    }
    let rest = &trimmed[1..];
    if rest
        .chars()
        .all(|c| matches!(c, '+' | '-' | '0'..='9'))
    {
        Some(first)
    } else {
        None
    }
}

fn is_seq_item(text: &str) -> Option<&str> {
    if text == "-" {
        Some("")
    } else {
        text.strip_prefix("- ")
            .or_else(|| text.strip_prefix("-\t"))
            .map(str::trim_start)
    }
}

fn parse_scalar_node(raw: &str) -> YamlNode {
    let s = raw.trim();
    if s.is_empty() || s == "~" || s.eq_ignore_ascii_case("null") {
        return YamlNode::Null;
    }
    if let Some(unquoted) = unquote_scalar(s) {
        return YamlNode::Str(unquoted);
    }
    if s.eq_ignore_ascii_case("true") {
        return YamlNode::Bool(true);
    }
    if s.eq_ignore_ascii_case("false") {
        return YamlNode::Bool(false);
    }
    if let Ok(n) = s.parse::<i64>() {
        return YamlNode::Int(n);
    }
    YamlNode::Str(s.to_string())
}

fn count_nodes(node: &YamlNode) -> usize {
    match node {
        YamlNode::Null | YamlNode::Bool(_) | YamlNode::Int(_) | YamlNode::Str(_) => 1,
        YamlNode::Seq(items) => 1 + items.iter().map(count_nodes).sum::<usize>(),
        YamlNode::Map(entries) => 1 + entries.iter().map(|(_, v)| count_nodes(v)).sum::<usize>(),
    }
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        let mut lines = Vec::new();
        for raw_line in input.lines() {
            let no_comment = strip_yaml_comment(raw_line).trim_end();
            let trimmed = no_comment.trim();
            if trimmed.is_empty() || trimmed == "---" || trimmed == "..." {
                continue;
            }
            let indent = no_comment.len() - no_comment.trim_start_matches(' ').len();
            lines.push(Line {
                indent,
                raw: raw_line,
                text: trimmed,
            });
        }
        Self {
            lines,
            pos: 0,
            anchors: BTreeMap::new(),
            node_count: 0,
            alias_expansions: 0,
            had_error: false,
            saw_unresolved_alias: false,
            saw_flow_map_at_dns_or_tun: false,
            saw_alias_at_dns: false,
            in_dns_section: false,
        }
    }

    fn bump_nodes(&mut self, delta: usize) -> bool {
        self.node_count = self.node_count.saturating_add(delta);
        if self.node_count > MAX_YAML_NODES {
            self.had_error = true;
            return false;
        }
        true
    }

    fn resolve_alias(&mut self, name: &str) -> YamlNode {
        self.alias_expansions = self.alias_expansions.saturating_add(1);
        if self.alias_expansions > MAX_ALIAS_EXPANSIONS {
            self.had_error = true;
            return YamlNode::Null;
        }
        let Some(node) = self.anchors.get(name).cloned() else {
            self.saw_unresolved_alias = true;
            self.had_error = true;
            if self.in_dns_section {
                self.saw_alias_at_dns = true;
            }
            return YamlNode::Null;
        };
        let extra = count_nodes(&node);
        if !self.bump_nodes(extra) {
            return YamlNode::Null;
        }
        node
    }

    fn parse_root(&mut self) -> Vec<(String, YamlNode)> {
        let mut entries = Vec::new();
        while self.pos < self.lines.len() && !self.had_error {
            let indent = self.lines[self.pos].indent;
            let text = self.lines[self.pos].text;
            if indent > 0 {
                // Skip orphaned top-level indented lines safely
                self.pos += 1;
                continue;
            }
            let Some(colon) = find_mapping_colon(text) else {
                self.pos += 1;
                continue;
            };
            let raw_key = text[..colon].trim();
            let key = unquote_scalar(raw_key).unwrap_or_else(|| raw_key.to_string());
            let rest = text[colon + 1..].trim();

            // Zero-allocation skip for secret top-level sections (`proxies`, `secret`, `authentication`, etc.).
            if is_ignored_secret_root_key(&key) {
                self.pos += 1;
                while self.pos < self.lines.len() && self.lines[self.pos].indent > 0 {
                    self.pos += 1;
                }
                continue;
            }

            self.pos += 1;
            let prev_dns = self.in_dns_section;
            self.in_dns_section = key == "dns";
            if matches!(key.as_str(), "dns" | "tun") && rest.starts_with('{') {
                self.saw_flow_map_at_dns_or_tun = true;
            }
            let val = self.parse_value_after_colon(indent, rest, 1);
            self.in_dns_section = prev_dns;

            if key == "<<" {
                Self::merge_into_map(&mut entries, val);
            } else {
                entries.push((key, val));
            }
        }
        entries
    }

    fn merge_into_map(target: &mut Vec<(String, YamlNode)>, val: YamlNode) {
        let mut apply_one = |m: Vec<(String, YamlNode)>| {
            for (k, v) in m {
                if !target.iter().any(|(ek, _)| ek == &k) {
                    target.push((k, v));
                }
            }
        };
        match val {
            YamlNode::Map(m) => apply_one(m),
            YamlNode::Seq(seq) => {
                for item in seq {
                    if let YamlNode::Map(m) = item {
                        apply_one(m);
                    }
                }
            }
            _ => {}
        }
    }

    fn parse_block_scalar(&mut self, parent_indent: usize, style: char) -> YamlNode {
        let mut collected = Vec::new();
        let mut content_indent: Option<usize> = None;
        while self.pos < self.lines.len() {
            let raw = self.lines[self.pos].raw;
            let leading = raw.len() - raw.trim_start_matches(' ').len();
            if leading <= parent_indent {
                break;
            }
            let base = *content_indent.get_or_insert(leading);
            let slice = if raw.len() >= base {
                &raw[base..]
            } else {
                raw.trim_start()
            };
            collected.push(slice.trim_end());
            self.pos += 1;
        }
        let joined = if style == '>' {
            collected.join(" ")
        } else {
            collected.join("\n")
        };
        if !self.bump_nodes(1) {
            return YamlNode::Null;
        }
        YamlNode::Str(joined)
    }

    fn parse_value_after_colon(
        &mut self,
        parent_indent: usize,
        rest: &str,
        depth: usize,
    ) -> YamlNode {
        if depth > MAX_YAML_DEPTH {
            self.had_error = true;
            return YamlNode::Null;
        }
        let (anchor, body) = peel_leading_anchor(rest);
        let node = if body.is_empty() {
            if self.pos < self.lines.len() {
                let next_indent = self.lines[self.pos].indent;
                let next_text = self.lines[self.pos].text;
                if next_indent > parent_indent
                    || (next_indent == parent_indent && is_seq_item(next_text).is_some())
                {
                    self.parse_block(next_indent, parent_indent, depth + 1)
                } else {
                    if !self.bump_nodes(1) {
                        return YamlNode::Null;
                    }
                    YamlNode::Null
                }
            } else {
                if !self.bump_nodes(1) {
                    return YamlNode::Null;
                }
                YamlNode::Null
            }
        } else if let Some(style) = is_block_scalar_header(body) {
            self.parse_block_scalar(parent_indent, style)
        } else if let Some(alias) = parse_alias_name(body) {
            self.resolve_alias(alias)
        } else if body.starts_with('[') || body.starts_with('{') {
            self.parse_flow_collection(body, depth + 1)
        } else {
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            parse_scalar_node(body)
        };
        if let Some(name) = anchor {
            self.anchors.insert(name.to_string(), node.clone());
        }
        node
    }

    fn parse_block(&mut self, block_indent: usize, parent_indent: usize, depth: usize) -> YamlNode {
        if depth > MAX_YAML_DEPTH || self.had_error {
            self.had_error = true;
            return YamlNode::Null;
        }
        if self.pos >= self.lines.len() {
            return YamlNode::Null;
        }
        if is_seq_item(self.lines[self.pos].text).is_some() {
            self.parse_block_seq(block_indent, parent_indent, depth)
        } else {
            self.parse_block_map(block_indent, depth)
        }
    }

    fn parse_block_seq(
        &mut self,
        seq_indent: usize,
        parent_indent: usize,
        depth: usize,
    ) -> YamlNode {
        let mut items = Vec::new();
        let mut effective_indent = seq_indent;
        while self.pos < self.lines.len() && !self.had_error {
            let indent = self.lines[self.pos].indent;
            let text = self.lines[self.pos].text;
            if indent < effective_indent {
                if indent > parent_indent && is_seq_item(text).is_some() {
                    effective_indent = indent;
                } else {
                    break;
                }
            }
            if indent > effective_indent {
                // Malformed extra indent inside sequence; skip safely
                self.pos += 1;
                continue;
            }
            let Some(after_dash) = is_seq_item(text) else {
                break;
            };
            self.pos += 1;
            let item = self.parse_seq_item_body(effective_indent, after_dash, depth + 1);
            items.push(item);
        }
        if !self.bump_nodes(1) {
            return YamlNode::Null;
        }
        YamlNode::Seq(items)
    }

    fn parse_seq_item_body(&mut self, seq_indent: usize, after_dash: &str, depth: usize) -> YamlNode {
        if depth > MAX_YAML_DEPTH || self.had_error {
            self.had_error = true;
            return YamlNode::Null;
        }
        let (anchor, body) = peel_leading_anchor(after_dash);
        let node = if body.is_empty() {
            if self.pos < self.lines.len() && self.lines[self.pos].indent > seq_indent {
                let child_indent = self.lines[self.pos].indent;
                self.parse_block(child_indent, seq_indent, depth + 1)
            } else {
                if !self.bump_nodes(1) {
                    return YamlNode::Null;
                }
                YamlNode::Null
            }
        } else if let Some(alias) = parse_alias_name(body) {
            self.resolve_alias(alias)
        } else if body.starts_with('[') || body.starts_with('{') {
            self.parse_flow_collection(body, depth + 1)
        } else if let Some(colon) = find_mapping_colon(body) {
            // Inline map starting on the same line as `- `, e.g. `- name: foo\n  port: 7899`
            let mut entries = Vec::new();
            let raw_key = body[..colon].trim();
            let key = unquote_scalar(raw_key).unwrap_or_else(|| raw_key.to_string());
            let rest = body[colon + 1..].trim();
            let item_map_indent = seq_indent + 2;
            let val = self.parse_value_after_colon(item_map_indent, rest, depth + 1);
            if key == "<<" {
                Self::merge_into_map(&mut entries, val);
            } else {
                entries.push((key, val));
            }
            if self.pos < self.lines.len() && self.lines[self.pos].indent > seq_indent {
                let map_indent = self.lines[self.pos].indent;
                self.parse_block_map_entries(map_indent, depth + 1, &mut entries);
            }
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            YamlNode::Map(entries)
        } else {
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            parse_scalar_node(body)
        };
        if let Some(name) = anchor {
            self.anchors.insert(name.to_string(), node.clone());
        }
        node
    }

    fn parse_block_map(&mut self, map_indent: usize, depth: usize) -> YamlNode {
        let mut entries = Vec::new();
        self.parse_block_map_entries(map_indent, depth, &mut entries);
        if !self.bump_nodes(1) {
            return YamlNode::Null;
        }
        YamlNode::Map(entries)
    }

    fn parse_block_map_entries(
        &mut self,
        map_indent: usize,
        depth: usize,
        entries: &mut Vec<(String, YamlNode)>,
    ) {
        while self.pos < self.lines.len() && !self.had_error {
            let indent = self.lines[self.pos].indent;
            let text = self.lines[self.pos].text;
            if indent < map_indent {
                break;
            }
            if indent > map_indent || is_seq_item(text).is_some() {
                break;
            }
            let Some(colon) = find_mapping_colon(text) else {
                self.pos += 1;
                continue;
            };
            let raw_key = text[..colon].trim();
            let key = unquote_scalar(raw_key).unwrap_or_else(|| raw_key.to_string());
            let rest = text[colon + 1..].trim();
            self.pos += 1;
            let val = self.parse_value_after_colon(map_indent, rest, depth + 1);
            if key == "<<" {
                Self::merge_into_map(entries, val);
            } else {
                entries.push((key, val));
            }
        }
    }

    fn parse_flow_collection(&mut self, first_line: &str, depth: usize) -> YamlNode {
        let mut combined = first_line.to_string();
        // Support multi-line flow collections until brackets balance (bounded to 256 lines).
        let mut lines_added = 0usize;
        while !flow_balanced(&combined) && self.pos < self.lines.len() && lines_added < 256 {
            combined.push(' ');
            combined.push_str(self.lines[self.pos].text);
            self.pos += 1;
            lines_added += 1;
        }
        if !flow_balanced(&combined) {
            self.had_error = true;
            return YamlNode::Null;
        }
        self.parse_flow_expr(combined.trim(), depth)
    }

    fn parse_flow_expr(&mut self, raw: &str, depth: usize) -> YamlNode {
        if depth > MAX_YAML_DEPTH || self.had_error {
            self.had_error = true;
            return YamlNode::Null;
        }
        let (anchor, body) = peel_leading_anchor(raw);
        let node = if let Some(alias) = parse_alias_name(body) {
            self.resolve_alias(alias)
        } else if let Some(inner) = body.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let mut items = Vec::new();
            for part in split_flow_top_level(inner) {
                items.push(self.parse_flow_expr(part, depth + 1));
            }
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            YamlNode::Seq(items)
        } else if let Some(inner) = body.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            let mut entries = Vec::new();
            for pair in split_flow_top_level(inner) {
                let Some(colon) = find_mapping_colon(pair) else {
                    self.had_error = true;
                    continue;
                };
                let raw_key = pair[..colon].trim();
                let key = unquote_scalar(raw_key).unwrap_or_else(|| raw_key.to_string());
                let val_raw = pair[colon + 1..].trim();
                let val = self.parse_flow_expr(val_raw, depth + 1);
                if key == "<<" {
                    Self::merge_into_map(&mut entries, val);
                } else {
                    entries.push((key, val));
                }
            }
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            YamlNode::Map(entries)
        } else {
            if !self.bump_nodes(1) {
                return YamlNode::Null;
            }
            parse_scalar_node(body)
        };
        if let Some(name) = anchor {
            self.anchors.insert(name.to_string(), node.clone());
        }
        node
    }
}

fn flow_balanced(s: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut depth = 0i32;
    for ch in s.chars() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '[' | '{' => depth += 1,
            ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    quote.is_none() && depth == 0
}

fn split_flow_top_level(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut nesting = 0usize;
    for (i, ch) in inner.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '[' | '{' => nesting += 1,
            ']' | '}' => nesting = nesting.saturating_sub(1),
            ',' if nesting == 0 => {
                let slice = inner[start..i].trim();
                if !slice.is_empty() {
                    parts.push(slice);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

pub(crate) fn parse_yaml_document(content: &str) -> ParsedYamlDoc {
    if content.len() > MAX_YAML_BYTES {
        return ParsedYamlDoc {
            root: Vec::new(),
            had_limits_or_errors: true,
            ..Default::default()
        };
    }
    let mut parser = Parser::new(content);
    let root = parser.parse_root();
    ParsedYamlDoc {
        root,
        had_limits_or_errors: parser.had_error,
        saw_unresolved_alias: parser.saw_unresolved_alias,
        saw_flow_map_at_dns_or_tun: parser.saw_flow_map_at_dns_or_tun,
        saw_alias_at_dns: parser.saw_alias_at_dns,
    }
}
