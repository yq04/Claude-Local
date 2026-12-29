// [INPUT]: 当前绑定浏览器快照、本机网卡、当前用户已知代理内核的只读配置投影、Claude CLI 只读遥测/MCP 安全边界与手动触发的三路 trace。
// [OUTPUT]: 带配置来源/解析不确定性的 DNS、Mihomo 规则分段优先级（prepend/main/append-rules + sub-rules + RFC1918 免误报）、多端口专属监听识别（`dedicated_listener_ports: Vec<u16>`，兼容 `dedicated_listener_port`，同时支持 `proxy:`、`listeners[].rule` + `sub-rules:` 与 `IN-NAME`/`AND((IN-NAME,...))` 路由并校验 `198.18.0.0/15,REJECT`）与 Persona/Yoti KYC 及 Sift+Hexagon 组合分流规则一致性结构诊断、本机 TUN/明文 DNS（含非 TUN 公网 IPv6 DNS）与双栈公网 IPv6（`global_ipv6_active`）布尔状态、CLI 遥测护盾/代理回环与 NO_PROXY 一致性/全局与项目级供应链安全审计（`has_anthropic_base_url`/`has_hardcoded_oauth_token`/`project_supply_chain_risks`）/项目级代理冲突（`project_proxy_conflicts`）/MCP 供应链计数（与 src/risk-model.ts 语义对齐）、同上下文的遮罩浏览器归属、安全内网候选与绑定上下文一致（socks5h 远程 DNS + 远端 DNS 解析器防 CN/HK/JP 泄露 + 覆盖显式 `slot_proxies`/全局基线继承非排除接力账号/绑定与养号浏览器的多槽位出口批量验纯 `slot_audits` + 多源纯净度识别）的跨域出口结果。
// [POS]: 风控验证原生只读边界门面；保持 `crate::risk_check::*` 公开类型/函数与 `#[tauri::command]` 宏路径不变，绝不读取或输出任何代理密码、节点域名、订阅地址或账号凭据。
// [PROTOCOL]: 变更时更新此头部，然后检查 ../CLAUDE.md 与 ./CLAUDE.md
use serde::{Deserialize, Serialize};

mod cli;
#[path = "../risk_config_source.rs"]
mod config_source;
mod mihomo;
mod probe;
mod system_net;
mod yaml_ast;
#[cfg(test)]
mod tests;

pub use cli::audit_claude_cli_security_dir;
pub(crate) use cli::has_prompt_self_incrimination_markers;
#[cfg_attr(not(test), allow(unused_imports))]
pub use mihomo::audit_mihomo_yaml_structure;
pub use probe::parse_browser_dns_guard;
#[allow(unused_imports)]
pub use probe::parse_cloudflare_trace;
pub(crate) use probe::probe_consistency_urls;
pub use system_net::is_valid_rfc1918_lan_ipv4;
#[cfg_attr(not(test), allow(unused_imports))]
pub use system_net::parse_windows_ipconfig_utf8;
pub(crate) use system_net::system_tun_and_dns_status;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct BrowserDnsGuard {
    pub proxy_configured: bool,
    pub proxy_scheme: Option<String>,
    pub proxy_local_port: Option<u16>,
    pub remote_dns_locked: bool,
    pub target_country: Option<String>,
    pub target_timezone: String,
    pub target_language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct MihomoAudit {
    pub detected: bool,
    pub config_source: Option<String>,
    pub config_source_status: Option<String>,
    pub dns_projection_complete: bool,
    pub dns_has_encrypted_resolver: bool,
    pub dns_has_domestic_encrypted: bool,
    pub client_kind: Option<String>,
    pub mixed_port: Option<u16>,
    pub allow_lan: Option<bool>,
    pub tun_enabled: Option<bool>,
    pub tun_strict_route: Option<bool>,
    pub dns_enabled: Option<bool>,
    pub dns_enhanced_mode: Option<String>,
    pub dns_respect_rules: Option<bool>,
    #[serde(default)]
    pub dns_ipv6_enabled: Option<bool>,
    #[serde(default)]
    pub dns_respect_rules_prefer_h3_conflict: bool,
    pub dns_has_remote_doh: bool,
    pub dns_has_domestic_plain: bool,
    pub dns_has_nameserver_policy: bool,
    pub has_claude_rules: bool,
    pub has_persona_rules: bool,
    #[serde(default)]
    pub has_sift_rules: bool,
    #[serde(default)]
    pub has_telemetry_rules: bool,
    pub has_quic_reject: bool,
    pub has_geoip_cn: bool,
    pub dedicated_listener_port: Option<u16>,
    #[serde(default)]
    pub dedicated_listener_ports: Vec<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_rules_fake_ip_guarded: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_rules_leak_guarded: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dedicated_listener_exposed_ports: Vec<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dedicated_listener_udp_ports: Vec<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_listener_target_groups: Vec<String>,
    #[serde(default)]
    pub default_clash_port_7890: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectProxyConflict {
    pub project_label: String,
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectSupplyChainRisk {
    pub project_label: String,
    pub kinds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CliSecurityAudit {
    pub settings_present: bool,
    pub telemetry_shield_active: bool,
    #[serde(default)]
    pub nonessential_traffic_blocked: bool,
    pub proxy_env_complete: bool,
    pub socks5_in_cli_env: bool,
    pub has_custom_hooks_or_helpers: bool,
    #[serde(default)]
    pub non_english_language: bool,
    #[serde(default)]
    pub has_anthropic_base_url: bool,
    #[serde(default)]
    pub has_hardcoded_oauth_token: bool,
    #[serde(default)]
    pub claude_desktop_installed: bool,
    #[serde(default)]
    pub claude_desktop_umber_finch_present: bool,
    #[serde(default)]
    pub otel_telemetry_exposed: bool,
    pub unpinned_npx_count: usize,
    pub remote_http_mcp_count: usize,
    pub windows_bare_npx_count: usize,
    pub pending_failed_telemetry_files: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_proxy_conflicts: Vec<ProjectProxyConflict>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_supply_chain_risks: Vec<ProjectSupplyChainRisk>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt_self_incrimination_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SystemNetworkAudit {
    pub tun_adapter_active: bool,
    pub secondary_plaintext_dns_active: bool,
    pub lan_ipv4_candidates: Vec<String>,
    pub public_wan_detected: bool,
    #[serde(default)]
    pub global_ipv6_active: bool,
    #[serde(default)]
    pub non_english_system_locale: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smhnr_disabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpapi_claude_credential_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RiskBrowserIdentity {
    pub name: Option<String>,
    pub email: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RiskAuditTargetOption {
    pub key: String,
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_scheme: Option<String>,
    #[serde(default)]
    pub is_active_cli: bool,
    #[serde(default)]
    pub is_current_browser: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct LocalRiskSnapshot {
    pub context_id: Option<String>,
    #[serde(default)]
    pub browser_identity: Option<RiskBrowserIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_target_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_target_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_target_label: Option<String>,
    #[serde(default)]
    pub active_cli_mismatch: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub available_targets: Vec<RiskAuditTargetOption>,
    pub browser: BrowserDnsGuard,
    pub mihomo: MihomoAudit,
    pub system: SystemNetworkAudit,
    #[serde(default)]
    pub cli_security: Option<CliSecurityAudit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TraceEndpointResult {
    pub domain: String,
    pub ok: bool,
    pub country: Option<String>,
    pub colo: Option<String>,
    pub ip: Option<String>,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct DnsResolverExitResult {
    pub checked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolver_ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolver_country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolver_geo: Option<String>,
    pub leaked_restricted_region: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotExitPurityAudit {
    pub slot_label: String,
    #[serde(default)]
    pub slot_labels: Vec<String>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_port: Option<u16>,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_residential: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_broadcast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet_proxy_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purity_risk: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Internal logical account owners (`acct:<record_id>` or `browser:<slot>`) used strictly
    /// in-memory for exact cross-account same-IP cluster detection; never serialized across IPC.
    #[serde(skip)]
    pub(crate) owner_keys: Vec<String>,
    /// True when at least one grouped target (e.g. unbound `legacy` browser) had no owner attribution.
    /// Prevents mixed attributed + unattributed groups from falsely suppressing `/24` or multi-port alerts.
    #[serde(skip)]
    pub(crate) has_unattributed: bool,
    /// In-memory per-role counts decoupled from display label prefixes so cluster detection
    /// remains accurate regardless of localized/human-readable slot labels.
    #[serde(skip)]
    pub(crate) browser_count: usize,
    #[serde(skip)]
    pub(crate) relay_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExitClusterWarning {
    pub kind: String,
    pub value: String,
    pub asns: Vec<String>,
    pub slot_labels: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ConsistencyProbeReport {
    pub context_id: Option<String>,
    pub claude: TraceEndpointResult,
    pub persona: TraceEndpointResult,
    pub unlisted_dns: TraceEndpointResult,
    pub exit_isp: Option<crate::browser::network::Exit>,
    pub same_country: Option<bool>,
    pub same_exit_ip: Option<bool>,
    pub unlisted_same_country: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_resolver: Option<DnsResolverExitResult>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slot_audits: Vec<SlotExitPurityAudit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exit_clusters: Vec<ExitClusterWarning>,
    #[serde(default)]
    pub slot_audit_omitted: usize,
}

fn mask_risk_label(name: Option<&str>, email: Option<&str>, mask: bool) -> String {
    let raw = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| email.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("");
    if raw.is_empty() {
        return String::new();
    }
    if !mask {
        return raw.to_string();
    }
    if let Some((local, domain)) = raw.split_once('@') {
        let head: String = local.chars().take(1).collect();
        let dom_head: String = domain.chars().take(1).collect();
        return format!("{head}***@{dom_head}***");
    }
    let head: String = raw.chars().take(1).collect();
    format!("{head}***")
}

fn read_identity_names_and_active_slot_readonly(
    vault: &std::path::Path,
) -> (std::collections::HashMap<String, String>, Option<String>) {
    let mut names = std::collections::HashMap::new();
    let mut active_browser_slot = None;
    let db_path = vault.join("identities.sqlite");
    let Ok(meta) = std::fs::symlink_metadata(&db_path) else {
        return (names, active_browser_slot);
    };
    if crate::cleaner::linked(&meta) || !meta.is_file() {
        return (names, active_browser_slot);
    }
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return (names, active_browser_slot);
    };
    let _ = conn.busy_timeout(std::time::Duration::from_millis(100));
    if let Ok(mut stmt) = conn.prepare("SELECT id, name FROM identities WHERE empty = 0") {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }) {
            for (id, name) in rows.flatten() {
                names.insert(id, name);
            }
        }
    }
    active_browser_slot = conn
        .query_row(
            "SELECT value FROM state WHERE key = 'browser.active'",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (names, active_browser_slot)
}

fn parse_proxy_scheme_and_port(raw: &str) -> (Option<String>, Option<u16>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let Ok(url) = reqwest::Url::parse(trimmed) else {
        return (None, None);
    };
    let scheme = Some(url.scheme().to_ascii_lowercase());
    let local_host = url.host_str().is_some_and(|host| {
        let clean = host.trim_matches(['[', ']']);
        clean.eq_ignore_ascii_case("localhost")
            || clean == "127.0.0.1"
            || clean == "::1"
            || clean
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(is_valid_rfc1918_lan_ipv4)
    });
    let port = if local_host {
        url.port_or_known_default()
    } else {
        None
    };
    (scheme, port)
}

fn risk_target_context_id(
    target_key: &str,
    configured_proxy: &str,
    effective_proxy: &str,
    target_country: Option<&str>,
    target_timezone: &str,
    target_language: &str,
) -> String {
    let payload = serde_json::to_vec(&(
        "Claude-Local/risk-target-context/v1",
        target_key,
        configured_proxy,
        effective_proxy,
        target_country,
        target_timezone,
        target_language,
    ))
    .unwrap_or_default();
    let digest = ring::digest::digest(&ring::digest::SHA256, &payload);
    let mut id = String::from("rtc1-");
    for byte in &digest.as_ref()[..12] {
        use std::fmt::Write;
        let _ = write!(id, "{byte:02x}");
    }
    id
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResolvedRiskTarget {
    context_id: Option<String>,
    selected_target_key: String,
    selected_target_kind: String,
    selected_target_label: String,
    active_cli_mismatch: bool,
    available_targets: Vec<RiskAuditTargetOption>,
    browser_identity: Option<RiskBrowserIdentity>,
    configured_proxy: String,
    effective_proxy: String,
    target_country: Option<String>,
    target_timezone: String,
    target_language: String,
}

fn resolve_risk_audit_target(
    app: &tauri::AppHandle,
    requested_key: Option<&str>,
) -> ResolvedRiskTarget {
    use tauri::Manager;
    let browser_ctx = crate::browser::current_risk_browser_context(app);
    let browser_identity = crate::browser::risk_browser_identity(app, &browser_ctx.context_id)
        .map(|identity| RiskBrowserIdentity {
            name: identity.name,
            email: identity.email,
            status: identity.status.to_string(),
        });
    let Ok(app_data_dir) = app.path().app_data_dir() else {
        return ResolvedRiskTarget {
            context_id: browser_ctx.context_id,
            selected_target_key: "browser_current".into(),
            selected_target_kind: "browser_current".into(),
            selected_target_label: browser_identity
                .as_ref()
                .and_then(|i| i.name.clone().or_else(|| i.email.clone()))
                .unwrap_or_default(),
            active_cli_mismatch: false,
            available_targets: Vec::new(),
            browser_identity,
            configured_proxy: browser_ctx.configured_proxy,
            effective_proxy: browser_ctx.effective_proxy,
            target_country: browser_ctx.target_country,
            target_timezone: browser_ctx.target_timezone,
            target_language: browser_ctx.target_language,
        };
    };

    let privacy_mask = crate::ui_privacy::effective_privacy_mask(app);
    let vault = app_data_dir.join("identity-vault");
    let browser_root = app_data_dir.join("browser");
    let home = crate::cleaner::identity::root().ok();
    let machine = crate::browser::config::machine().ok();
    let vault_snap = crate::identities::database::read_risk_audit_vault_readonly(&vault);
    let banned_ids: std::collections::HashSet<String> =
        crate::identities::banned::read_store(&vault)
            .by_id
            .into_keys()
            .collect();
    let (id_names, active_browser_slot) = read_identity_names_and_active_slot_readonly(&vault);
    let mut warming_cards = crate::identities::warming::read_cards(&vault).unwrap_or_default();
    warming_cards.sort_by(|a, b| a.id.cmp(&b.id));
    let relay_cfg = crate::identities::orchestrator::load_config(&app_data_dir);

    let owner_to_slot: std::collections::HashMap<&str, &str> = vault_snap
        .slot_owners
        .iter()
        .map(|(slot, owner)| (owner.as_str(), slot.as_str()))
        .collect();

    let load_slot_meta = |slot: &str| -> Option<(String, Option<String>, String, String)> {
        let scope = crate::browser::managed_slot_scope(&browser_root, slot).ok()?;
        let cfg = crate::browser::config::load(&scope).ok()?;
        let target_country = machine
            .as_ref()
            .and_then(|m| cfg.region(m))
            .map(|r| r.country.to_string());
        let target_timezone = machine
            .as_ref()
            .map(|m| cfg.timezone(m))
            .unwrap_or_else(|| cfg.timezone.clone());
        let target_language = machine
            .as_ref()
            .map(|m| cfg.language(m))
            .unwrap_or_else(|| cfg.language.clone());
        Some((cfg.proxy, target_country, target_timezone, target_language))
    };

    let global_baseline_proxy = match vault_snap
        .proxy_baseline_raw
        .as_deref()
        .and_then(crate::identities::store::parse_proxy_baseline_http)
    {
        Some(baseline) => baseline,
        None => home.as_deref().and_then(|h| {
            crate::identities::orchestrator::config::read_claude_dir_http_proxy(&h.join(".claude"))
        }),
    };

    // Resolve active CLI live identity & proxy without touching claude.exe or browser.active.
    let live_cli = home.as_deref().map(crate::identities::profile::read);
    let live_cli_proxy = home.as_deref().and_then(|h| {
        crate::identities::orchestrator::config::read_claude_dir_http_proxy(&h.join(".claude"))
    });
    let matched_active_cli_id: Option<String> = live_cli
        .as_ref()
        .filter(|l| l.present)
        .and_then(|live| {
            vault_snap.saved_identities.iter().find(|saved| {
                !banned_ids.contains(&saved.id)
                    && match (live.quota_identity.as_deref(), saved.quota_identity.as_deref()) {
                        (Some(lqi), Some(sqi)) => lqi == sqi,
                        _ => match (live.email.as_deref(), saved.email.as_deref()) {
                            (Some(le), Some(se)) => le.eq_ignore_ascii_case(se),
                            _ => false,
                        },
                    }
            })
        })
        .map(|s| s.id.clone())
        .or_else(|| {
            vault_snap
                .active_id
                .as_ref()
                .filter(|id| !banned_ids.contains(*id))
                .cloned()
        });

    let active_cli_slot = matched_active_cli_id
        .as_deref()
        .and_then(|id| owner_to_slot.get(id).copied());
    let active_cli_slot_meta = active_cli_slot.and_then(load_slot_meta);
    let active_cli_effective_proxy = {
        let cli_p = live_cli_proxy
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                matched_active_cli_id
                    .as_deref()
                    .and_then(|id| relay_cfg.slot_proxies.get(id))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| {
                global_baseline_proxy
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });
        match (cli_p, active_cli_slot_meta.as_ref().map(|m| m.0.as_str())) {
            (Some(cp), Some(bp)) if !bp.trim().is_empty() => {
                let (_, cport) = parse_proxy_scheme_and_port(&cp);
                let (_, bport) = parse_proxy_scheme_and_port(bp);
                if cport.is_some() && cport == bport {
                    bp.trim().to_string()
                } else {
                    cp
                }
            }
            (Some(cp), _) => cp,
            (None, Some(bp)) if !bp.trim().is_empty() => bp.trim().to_string(),
            _ => String::new(),
        }
    };

    let (_, cli_port) = parse_proxy_scheme_and_port(&active_cli_effective_proxy);
    let (_, browser_port) = parse_proxy_scheme_and_port(&browser_ctx.configured_proxy);
    let browser_is_warming = browser_identity
        .as_ref()
        .is_some_and(|i| i.status == "warming");
    let has_active_cli_target =
        !active_cli_effective_proxy.is_empty() || live_cli.as_ref().is_some_and(|l| l.present);
    let active_cli_mismatch = has_active_cli_target
        && (browser_is_warming
            || (active_cli_slot.is_some()
                && active_browser_slot.as_deref() != active_cli_slot)
            || (cli_port.is_some() && browser_port.is_some() && cli_port != browser_port));

    // Candidate targets registry (read-only, max 12 items)
    struct Candidate {
        option: RiskAuditTargetOption,
        configured_proxy: String,
        effective_proxy: String,
        target_country: Option<String>,
        target_timezone: String,
        target_language: String,
        identity: Option<RiskBrowserIdentity>,
        use_native_browser_ctx: bool,
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    let system_proxy = machine
        .as_ref()
        .map(|m| m.system_proxy.clone())
        .unwrap_or_default();

    if has_active_cli_target {
        let cli_name = matched_active_cli_id
            .as_deref()
            .and_then(|id| id_names.get(id).map(String::as_str))
            .or_else(|| {
                live_cli
                    .as_ref()
                    .and_then(|l| l.email.as_deref())
            });
        let cli_email = matched_active_cli_id
            .as_deref()
            .and_then(|id| {
                vault_snap
                    .saved_identities
                    .iter()
                    .find(|s| s.id == id)
                    .and_then(|s| s.email.as_deref())
            })
            .or_else(|| live_cli.as_ref().and_then(|l| l.email.as_deref()));
        let label = {
            let masked = mask_risk_label(cli_name, cli_email, privacy_mask);
            if masked.is_empty() {
                "CLI".to_string()
            } else {
                masked
            }
        };
        let (scheme, port) = parse_proxy_scheme_and_port(&active_cli_effective_proxy);
        let eff = if active_cli_effective_proxy.is_empty() {
            system_proxy.clone()
        } else {
            active_cli_effective_proxy.clone()
        };
        let (tc, tz, lang) = active_cli_slot_meta
            .as_ref()
            .map(|(_, c, tz, l)| (c.clone(), tz.clone(), l.clone()))
            .unwrap_or_else(|| {
                (
                    browser_ctx.target_country.clone().or_else(|| Some("US".into())),
                    if browser_ctx.target_timezone.is_empty() {
                        "America/New_York".into()
                    } else {
                        browser_ctx.target_timezone.clone()
                    },
                    if browser_ctx.target_language.is_empty() {
                        "en-US".into()
                    } else {
                        browser_ctx.target_language.clone()
                    },
                )
            });
        candidates.push(Candidate {
            option: RiskAuditTargetOption {
                key: "active_cli".into(),
                kind: "active_cli".into(),
                label: label.clone(),
                proxy_port: port,
                proxy_scheme: scheme,
                is_active_cli: true,
                is_current_browser: !active_cli_mismatch,
            },
            configured_proxy: active_cli_effective_proxy.clone(),
            effective_proxy: eff,
            target_country: tc,
            target_timezone: tz,
            target_language: lang,
            identity: if !active_cli_mismatch && browser_identity.is_some() {
                browser_identity.clone()
            } else {
                Some(RiskBrowserIdentity {
                    name: Some(label),
                    email: None,
                    status: "active_cli".into(),
                })
            },
            use_native_browser_ctx: !active_cli_mismatch,
        });
    }

    if !has_active_cli_target || active_cli_mismatch {
        let (scheme, port) = parse_proxy_scheme_and_port(&browser_ctx.configured_proxy);
        let b_label = browser_identity
            .as_ref()
            .and_then(|i| {
                i.name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or(i.email.as_deref().filter(|s| !s.trim().is_empty()))
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "Browser".into());
        candidates.push(Candidate {
            option: RiskAuditTargetOption {
                key: "browser_current".into(),
                kind: if browser_is_warming {
                    "warming_card".into()
                } else {
                    "browser_current".into()
                },
                label: b_label,
                proxy_port: port,
                proxy_scheme: scheme,
                is_active_cli: false,
                is_current_browser: true,
            },
            configured_proxy: browser_ctx.configured_proxy.clone(),
            effective_proxy: browser_ctx.effective_proxy.clone(),
            target_country: browser_ctx.target_country.clone(),
            target_timezone: browser_ctx.target_timezone.clone(),
            target_language: browser_ctx.target_language.clone(),
            identity: browser_identity.clone(),
            use_native_browser_ctx: true,
        });
    }

    // Add remaining active (non-banned) saved CLI identities
    for saved in &vault_snap.saved_identities {
        if candidates.len() >= 12 || banned_ids.contains(&saved.id) {
            continue;
        }
        if matched_active_cli_id.as_deref() == Some(saved.id.as_str()) {
            continue;
        }
        let slot = owner_to_slot.get(saved.id.as_str()).copied();
        if active_cli_mismatch && slot.is_some() && active_browser_slot.as_deref() == slot {
            continue;
        }
        let slot_meta = slot.and_then(load_slot_meta);
        let cli_p = relay_cfg
            .slot_proxies
            .get(&saved.id)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                global_baseline_proxy
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });
        let proxy = match (cli_p, slot_meta.as_ref().map(|m| m.0.as_str())) {
            (Some(cp), Some(bp)) if !bp.trim().is_empty() => {
                let (_, cport) = parse_proxy_scheme_and_port(&cp);
                let (_, bport) = parse_proxy_scheme_and_port(bp);
                if cport.is_some() && cport == bport {
                    bp.trim().to_string()
                } else {
                    cp
                }
            }
            (Some(cp), _) => cp,
            (None, Some(bp)) if !bp.trim().is_empty() => bp.trim().to_string(),
            _ => String::new(),
        };
        let (scheme, port) = parse_proxy_scheme_and_port(&proxy);
        let label = {
            let masked = mask_risk_label(
                id_names.get(&saved.id).map(String::as_str),
                saved.email.as_deref(),
                privacy_mask,
            );
            if masked.is_empty() {
                saved.id.chars().take(6).collect()
            } else {
                masked
            }
        };
        let eff = if proxy.is_empty() {
            system_proxy.clone()
        } else {
            proxy.clone()
        };
        let (tc, tz, lang) = slot_meta
            .as_ref()
            .map(|(_, c, tz, l)| (c.clone(), tz.clone(), l.clone()))
            .unwrap_or_else(|| (Some("US".into()), "America/New_York".into(), "en-US".into()));
        candidates.push(Candidate {
            option: RiskAuditTargetOption {
                key: format!("cli:{}", saved.id),
                kind: "cli_identity".into(),
                label: label.clone(),
                proxy_port: port,
                proxy_scheme: scheme,
                is_active_cli: false,
                is_current_browser: false,
            },
            configured_proxy: proxy,
            effective_proxy: eff,
            target_country: tc,
            target_timezone: tz,
            target_language: lang,
            identity: Some(RiskBrowserIdentity {
                name: Some(label),
                email: None,
                status: "bound".into(),
            }),
            use_native_browser_ctx: false,
        });
    }

    // Add remaining active warming cards
    for card in &warming_cards {
        if candidates.len() >= 12 {
            break;
        }
        let Some(slot) = owner_to_slot.get(card.id.as_str()).copied() else {
            continue;
        };
        if active_browser_slot.as_deref() == Some(slot) {
            continue;
        }
        let Some((proxy, tc, tz, lang)) = load_slot_meta(slot) else {
            continue;
        };
        let (scheme, port) = parse_proxy_scheme_and_port(&proxy);
        let label = {
            let masked = mask_risk_label(Some(&card.name), card.email.as_deref(), privacy_mask);
            if masked.is_empty() {
                card.id.chars().take(6).collect()
            } else {
                masked
            }
        };
        let eff = if proxy.is_empty() {
            system_proxy.clone()
        } else {
            proxy.clone()
        };
        candidates.push(Candidate {
            option: RiskAuditTargetOption {
                key: format!("warming:{}", card.id),
                kind: "warming_card".into(),
                label: label.clone(),
                proxy_port: port,
                proxy_scheme: scheme,
                is_active_cli: false,
                is_current_browser: false,
            },
            configured_proxy: proxy,
            effective_proxy: eff,
            target_country: tc,
            target_timezone: tz,
            target_language: lang,
            identity: Some(RiskBrowserIdentity {
                name: Some(label),
                email: None,
                status: "warming".into(),
            }),
            use_native_browser_ctx: false,
        });
    }

    let chosen_idx = requested_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|req| candidates.iter().position(|c| c.option.key == req))
        .unwrap_or(0);
    let available_targets: Vec<RiskAuditTargetOption> =
        candidates.iter().map(|c| c.option.clone()).collect();
    let chosen = candidates.swap_remove(chosen_idx);

    let context_id = if chosen.use_native_browser_ctx {
        browser_ctx.context_id.or_else(|| {
            Some(risk_target_context_id(
                &chosen.option.key,
                &chosen.configured_proxy,
                &chosen.effective_proxy,
                chosen.target_country.as_deref(),
                &chosen.target_timezone,
                &chosen.target_language,
            ))
        })
    } else {
        Some(risk_target_context_id(
            &chosen.option.key,
            &chosen.configured_proxy,
            &chosen.effective_proxy,
            chosen.target_country.as_deref(),
            &chosen.target_timezone,
            &chosen.target_language,
        ))
    };

    ResolvedRiskTarget {
        context_id,
        selected_target_key: chosen.option.key,
        selected_target_kind: chosen.option.kind,
        selected_target_label: chosen.option.label,
        active_cli_mismatch,
        available_targets,
        browser_identity: chosen.identity,
        configured_proxy: chosen.configured_proxy,
        effective_proxy: chosen.effective_proxy,
        target_country: chosen.target_country,
        target_timezone: chosen.target_timezone,
        target_language: chosen.target_language,
    }
}

#[tauri::command]
pub async fn risk_inspect_local_env(
    app: tauri::AppHandle,
    target_key: Option<String>,
) -> Result<LocalRiskSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resolved = resolve_risk_audit_target(&app, target_key.as_deref());
        let expected_ctx_id = resolved.context_id.clone();
        let expected_key = resolved.selected_target_key.clone();
        let browser = parse_browser_dns_guard(
            &resolved.configured_proxy,
            resolved.target_country.clone(),
            resolved.target_timezone.clone(),
            resolved.target_language.clone(),
        );
        let mihomo = mihomo::inspect_local_mihomo();
        let system = system_net::inspect_system_network();
        let cli_security = cli::inspect_local_cli_security();
        let after = resolve_risk_audit_target(&app, Some(&expected_key));
        if expected_ctx_id != after.context_id {
            return Err("risk_context_changed".to_string());
        }
        Ok(LocalRiskSnapshot {
            context_id: resolved.context_id,
            browser_identity: resolved.browser_identity,
            selected_target_key: Some(resolved.selected_target_key),
            selected_target_kind: Some(resolved.selected_target_kind),
            selected_target_label: Some(resolved.selected_target_label),
            active_cli_mismatch: resolved.active_cli_mismatch,
            available_targets: resolved.available_targets,
            browser,
            mihomo,
            system,
            cli_security,
        })
    })
    .await
    .map_err(|_| "风控环境读取被中断。".to_string())?
}

fn collect_slot_audit_targets(app: &tauri::AppHandle) -> Vec<probe::SlotProbeTarget> {
    use tauri::Manager;
    let Ok(app_data_dir) = app.path().app_data_dir() else {
        return Vec::new();
    };
    let home = crate::cleaner::identity::root().ok();
    collect_slot_audit_targets_in(&app_data_dir, home.as_deref())
}

pub(crate) fn collect_slot_audit_targets_in(
    app_data_dir: &std::path::Path,
    home: Option<&std::path::Path>,
) -> Vec<probe::SlotProbeTarget> {
    let vault = app_data_dir.join("identity-vault");
    let vault_snap = crate::identities::database::read_risk_audit_vault_readonly(&vault);
    let banned_ids: std::collections::HashSet<String> =
        crate::identities::banned::read_store(&vault)
            .by_id
            .into_keys()
            .collect();
    let active_saved: Vec<&crate::identities::database::SavedIdentityAuditRef> = vault_snap
        .saved_identities
        .iter()
        .filter(|s| !banned_ids.contains(&s.id))
        .collect();
    let active_saved_index: std::collections::HashMap<&str, usize> = active_saved
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i + 1))
        .collect();
    let mut warming_cards = crate::identities::warming::read_cards(&vault).unwrap_or_default();
    warming_cards.sort_by(|a, b| a.id.cmp(&b.id));
    let warming_index: std::collections::HashMap<String, usize> = warming_cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.clone(), i + 1))
        .collect();

    let slot_owners = vault_snap.slot_owners;
    let mut targets: Vec<probe::SlotProbeTarget> = Vec::new();
    let relay_cfg = crate::identities::orchestrator::load_config(app_data_dir);
    let excluded_ids: std::collections::HashSet<String> =
        relay_cfg.excluded_account_ids.into_iter().collect();

    // Include explicit slotProxies ONLY for real, non-banned saved identities (excluding
    // deleted/archived/banned leftovers in smart_relay_v1.json).
    let mut relay_map: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for (id, raw_proxy) in relay_cfg.slot_proxies {
        let trimmed = raw_proxy.trim();
        if !trimmed.is_empty() && active_saved_index.contains_key(id.as_str()) {
            relay_map.insert(id, trimmed.to_string());
        }
    }
    // Include active (non-banned, non-excluded) saved identities inheriting the global CLI proxy baseline.
    let global_baseline_proxy = match vault_snap
        .proxy_baseline_raw
        .as_deref()
        .and_then(crate::identities::store::parse_proxy_baseline_http)
    {
        Some(baseline) => baseline,
        None => home.and_then(|h| {
            crate::identities::orchestrator::config::read_claude_dir_http_proxy(&h.join(".claude"))
        }),
    };
    if let Some(baseline) = global_baseline_proxy
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        for saved in &active_saved {
            if excluded_ids.contains(&saved.id) || relay_map.contains_key(&saved.id) {
                continue;
            }
            relay_map.insert(saved.id.clone(), baseline.to_string());
        }
    }
    for (id, proxy) in relay_map {
        let idx = active_saved_index.get(id.as_str()).copied().unwrap_or(0);
        targets.push(probe::SlotProbeTarget {
            label: format!("cli#{idx}"),
            source: "relay".to_string(),
            proxy,
            owner_key: Some(format!("acct:{id}")),
        });
    }
    // Include an unsaved live `"current"` CLI account (distinct from all saved identities) when not excluded.
    if let Some(h) = home {
        if !excluded_ids.contains("current") {
            let live = crate::identities::profile::read(h);
            if live.present {
                let live_matches_saved = vault_snap.saved_identities.iter().any(|saved| {
                    match (live.quota_identity.as_deref(), saved.quota_identity.as_deref()) {
                        (Some(lqi), Some(sqi)) => lqi == sqi,
                        _ => match (live.email.as_deref(), saved.email.as_deref()) {
                            (Some(le), Some(se)) => le.eq_ignore_ascii_case(se),
                            _ => false,
                        },
                    }
                }) || vault_snap.active_id.as_deref().is_some_and(|aid| {
                    vault_snap.saved_identities.iter().any(|s| {
                        s.id == aid && s.quota_identity.is_none() && s.email.is_none()
                    })
                });
                if !live_matches_saved {
                    let live_proxy = crate::identities::orchestrator::config::read_claude_dir_http_proxy(
                        &h.join(".claude"),
                    )
                    .or_else(|| global_baseline_proxy.clone());
                    if let Some(proxy) = live_proxy
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        targets.push(probe::SlotProbeTarget {
                            label: "cli#current".to_string(),
                            source: "relay".to_string(),
                            proxy: proxy.to_string(),
                            owner_key: Some("acct:current".to_string()),
                        });
                    }
                }
            }
        }
    }

    // Browser slots: strictly audit ONLY slots bound to active (non-banned) saved CLI identities
    // or active warming cards in warming_cards.json (eliminating deleted/orphan contexts/* dirs,
    // banned identities' leftover slots, and stale unbound legacy configs on multi-slot vaults).
    let browser_root = app_data_dir.join("browser");
    let mut active_browser_entries: Vec<(String, String, Option<String>)> = Vec::new();
    let mut sorted_bindings: Vec<(&String, &String)> = slot_owners.iter().collect();
    sorted_bindings.sort_by(|a, b| a.0.cmp(b.0));

    for (slot, owner_id) in sorted_bindings {
        if !crate::identities::browser_link::valid_slot(slot) {
            continue;
        }
        if let Some(&cli_idx) = active_saved_index.get(owner_id.as_str()) {
            active_browser_entries.push((
                slot.clone(),
                format!("cli-browser#{cli_idx}"),
                Some(format!("acct:{owner_id}")),
            ));
        } else if let Some(&warm_idx) = warming_index.get(owner_id.as_str()) {
            active_browser_entries.push((
                slot.clone(),
                format!("warming#{warm_idx}"),
                Some(format!("warming:{owner_id}")),
            ));
        }
    }

    let mut loaded_browser_count = 0usize;
    for (slot, label, owner_key) in active_browser_entries {
        if let Some(proxy) = crate::browser::workspaces::read_slot_proxy(&browser_root, &slot) {
            loaded_browser_count += 1;
            targets.push(probe::SlotProbeTarget {
                label,
                source: "browser".into(),
                proxy,
                owner_key,
            });
        }
    }

    // Legacy single-account fallback: only include unbound `legacy` browser/config.json when no
    // active bound browser slot loaded and the vault is still single-account with no warming cards
    // (avoiding stale legacy residue in multi-account/warming vaults).
    if loaded_browser_count == 0
        && !slot_owners.contains_key("legacy")
        && active_saved.len() <= 1
        && warming_cards.is_empty()
    {
        if let Some(proxy) = crate::browser::workspaces::read_slot_proxy(&browser_root, "legacy") {
            targets.push(probe::SlotProbeTarget {
                label: "browser:legacy".to_string(),
                source: "browser".into(),
                proxy,
                owner_key: None,
            });
        }
    }
    targets
}

#[tauri::command]
pub async fn risk_probe_consistency(
    app: tauri::AppHandle,
    target_key: Option<String>,
) -> Result<ConsistencyProbeReport, String> {
    let before_app = app.clone();
    let requested = target_key.clone();
    let (resolved, slot_targets) = tauri::async_runtime::spawn_blocking(move || {
        (
            resolve_risk_audit_target(&before_app, requested.as_deref()),
            collect_slot_audit_targets(&before_app),
        )
    })
    .await
    .map_err(|_| "risk_context_unavailable".to_string())?;
    if resolved.context_id.is_none() {
        return Err("risk_context_unavailable".into());
    }

    let proxy_for_trace = resolved.effective_proxy.clone();
    let primary_group_key = (!proxy_for_trace.trim().is_empty())
        .then(|| probe::batch_probe_group_key(&proxy_for_trace).0);
    // Run primary 3-way trace + ISP + EDNS FIRST on an uncontested proxy channel so dual-hop
    // residential proxies are not starved by concurrent multi-slot batch probes.
    let mut report = probe_consistency_urls(
        &proxy_for_trace,
        "https://claude.ai/cdn-cgi/trace",
        "https://withpersona.com/cdn-cgi/trace",
        "https://cloudflare-dns.com/cdn-cgi/trace",
        true,
    )
    .await;

    let preprobed = primary_group_key.zip(report.exit_isp.clone());
    let (slot_audits, omitted) = probe::probe_slot_proxies_batch(slot_targets, preprobed).await;
    report.exit_clusters = probe::exit_cluster_warnings(&slot_audits);
    report.slot_audit_omitted = omitted;
    report.slot_audits = slot_audits;

    let selected_key = resolved.selected_target_key.clone();
    let after = tauri::async_runtime::spawn_blocking(move || {
        resolve_risk_audit_target(&app, Some(&selected_key))
    })
    .await
    .map_err(|_| "risk_context_unavailable".to_string())?;
    if resolved.context_id != after.context_id {
        return Err("risk_context_changed".into());
    }
    report.context_id = resolved.context_id;
    Ok(report)
}
