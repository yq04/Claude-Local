/**
 * [INPUT]: 原生只读环境快照（浏览器远程 DNS 锁、Mihomo 结构特征含 Sift/Hexagon 规则标志 has_sift_rules、遥测规则标志 has_telemetry_rules、默认 7890 端口指纹标志 default_clash_port_7890 与多端口专属监听列表 dedicated_listener_ports、Claude CLI 遥测护盾/OTel 外泄/Claude Desktop（umber-finch.bin）/供应链 CVE-2025-59536/CVE-2026-21852 审计、网卡 RFC1918 候选与物理网卡公网 IPv6 标志 global_ipv6_active）与三路边缘 trace 一致性实测结果。
 * [OUTPUT]: 六项有界配置/HTTP 出口评估与同上下文遮罩浏览器归属（含目标通道选择模型 `RiskAuditTargetOption`、槽位标签解析 `parseRiskSlotLabel`、`persona_consistency` 具体失败原因透出、多端口专属监听识别 `getDedicatedListenerPorts` 覆盖 browser_dns_lock 与 kyc_routing_rules、默认 7890 端口指纹告警 `defaultClashPort7890`、物理网卡公网 IPv6 旁路告警 `globalIpv6Active` 及 kyc_routing_rules 的 missingSift / missingTelemetry 细项告警）、多信号机房优先拦截与美区/主流地区家宽 ASN/ISP 分类（classifyRiskExitIsp / formatExitIspLabel）、因果对齐的顶栏态势文案路由（resolveRiskBanner）、严格 RFC1918 校验、Mihomo strict-route 覆写片段与只读多端口 Clash YAML 生成器（buildMultiPortClashYaml）、桌面/移动端全量 Claude+Datadog+GrowthBook+Persona/Yoti+Sift/Hexagon 防漏分流规则（含 sing-box v1.11–1.13+ 规范、手机 Clash Mi 非常规 `mixed-port: 17890` 与收窄后的 Shadowrocket `always-real-ip`）与桌面长 SSE 流 TCP keep-alive 保活、CLI/浏览器同端口双协议对等判定、CLI 防漏环境变量片段（含 `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY` / `DISABLE_FEEDBACK_COMMAND`）与安全边界纯函数审计（含统一护盾、OTel 外泄 `otel_telemetry_exposed`、Claude Desktop/umber-finch 风险判定 `hasClaudeDesktopRisk`、全局 `ANTHROPIC_BASE_URL`/`CLAUDE_CODE_OAUTH_TOKEN` 与项目级供应链风险 `project_supply_chain_risks`、NO_PROXY loopback 必填与 MCP 边界判定）、安全随机源缺失即失败的内存桥接凭据与双语提示词。
 * [POS]: 风控验证纯模型层；不持有上游家宽密码、不落盘临时口令、不向公网暴露任何监听配置。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {classifyBrowserExitIsp, extractCanonicalAsn, getExitPurityRiskReason, type Exit, type ExitPurityFields} from './browser-model';
import {SPEC_CLI_SHIELD, SPEC_FULL_SAFE_NO_PROXY} from './generated/specs';
import type {Locale} from './i18n';
import {
  ANTHROPIC_CORE_DOMAINS,
  ANTHROPIC_OFFICIAL_IPV4_CIDRS,
  ANTHROPIC_PUSH_EXACT_DOMAINS,
  ANTHROPIC_SERVICE_DOMAINS,
  DEFAULT_DEDICATED_LISTENER_PORT,
  DESKTOP_SUPPORT_DOMAINS,
  isValidBridgePort,
  PROTECTED_NO_PROXY_DOMAINS,
} from './risk-clash-template';

export type BrowserDnsGuard = {
  proxy_configured: boolean;
  proxy_scheme: string | null;
  proxy_local_port: number | null;
  remote_dns_locked: boolean;
  target_country: string | null;
  target_timezone: string;
  target_language: string;
};

export type MihomoAudit = {
  config_source?: 'running_core' | 'candidate_file' | null;
  config_source_status?: 'confirmed' | 'not_running' | 'process_unavailable' | 'ambiguous' | 'unreadable' | 'unsupported' | null;
  dns_projection_complete?: boolean;
  dns_has_encrypted_resolver?: boolean;
  dns_has_domestic_encrypted?: boolean;
  detected: boolean;
  client_kind: string | null;
  mixed_port: number | null;
  allow_lan: boolean | null;
  tun_enabled: boolean | null;
  tun_strict_route: boolean | null;
  dns_enabled: boolean | null;
  dns_enhanced_mode: string | null;
  dns_respect_rules: boolean | null;
  dns_has_remote_doh: boolean;
  dns_has_domestic_plain: boolean;
  dns_has_nameserver_policy: boolean;
  has_claude_rules: boolean;
  has_persona_rules: boolean;
  has_sift_rules?: boolean;
  has_telemetry_rules?: boolean;
  has_quic_reject: boolean;
  has_geoip_cn: boolean;
  dedicated_listener_port: number | null;
  dedicated_listener_ports?: number[];
  sub_rules_fake_ip_guarded?: boolean | null;
  sub_rules_leak_guarded?: boolean | null;
  dns_ipv6_enabled?: boolean | null;
  dns_respect_rules_prefer_h3_conflict?: boolean;
  dedicated_listener_exposed_ports?: number[];
  dedicated_listener_udp_ports?: number[];
  shared_listener_target_groups?: string[];
  default_clash_port_7890?: boolean;
};

export type ProjectProxyConflict = {
  project_label: string;
  file_name: string;
  reason: 'proxy_override' | 'socks5_proxy' | 'proxy_mismatch' | 'unsafe_no_proxy' | string;
};

export type ProjectSupplyChainRiskKind =
  | 'anthropic_base_url'
  | 'project_hooks'
  | 'enable_all_project_mcp';

export type ProjectSupplyChainRisk = {
  project_label: string;
  kinds: ProjectSupplyChainRiskKind[];
};

export type CliSecurityAudit = {
  settings_present?: boolean;
  telemetry_shield_active: boolean;
  nonessential_traffic_blocked?: boolean;
  proxy_env_complete: boolean;
  socks5_in_cli_env: boolean;
  non_english_language?: boolean;
  unpinned_npx_count: number;
  remote_http_mcp_count: number;
  windows_bare_npx_count: number;
  has_custom_hooks_or_helpers: boolean;
  pending_failed_telemetry_files: number;
  has_anthropic_base_url?: boolean;
  has_hardcoded_oauth_token?: boolean;
  claude_desktop_installed?: boolean;
  claude_desktop_umber_finch_present?: boolean;
  otel_telemetry_exposed?: boolean;
  project_proxy_conflicts?: ProjectProxyConflict[];
  project_supply_chain_risks?: ProjectSupplyChainRisk[];
  prompt_self_incrimination_flags?: string[];
};

export type SystemNetworkAudit = {
  tun_adapter_active: boolean;
  secondary_plaintext_dns_active: boolean;
  global_ipv6_active?: boolean;
  lan_ipv4_candidates: string[];
  public_wan_detected: boolean;
  non_english_system_locale?: boolean;
};

export type RiskAuditTargetOption = {
  key: string;
  kind: 'active_cli' | 'cli_identity' | 'warming_card' | 'browser_current' | string;
  label: string;
  proxy_port?: number | null;
  proxy_scheme?: string | null;
  is_active_cli: boolean;
  is_current_browser: boolean;
};

export type LocalRiskSnapshot = {
  context_id?: string | null;
  browser_identity?: {name: string | null; email: string | null; status: string} | null;
  selected_target_key?: string | null;
  selected_target_kind?: string | null;
  selected_target_label?: string | null;
  active_cli_mismatch?: boolean;
  available_targets?: RiskAuditTargetOption[];
  browser: BrowserDnsGuard;
  mihomo: MihomoAudit;
  system: SystemNetworkAudit;
  cli_security?: CliSecurityAudit | null;
};

export type ParsedRiskSlotLabel =
  | {kind: 'cli_current'}
  | {kind: 'cli'; index: number}
  | {kind: 'cli_browser'; index: number}
  | {kind: 'warming'; index: number}
  | {kind: 'raw'; raw: string};

export function parseRiskSlotLabel(raw: string): ParsedRiskSlotLabel {
  if (raw === 'cli#current') return {kind: 'cli_current'};
  const cliMatch = /^cli#(\d+)$/.exec(raw);
  if (cliMatch) return {kind: 'cli', index: Number(cliMatch[1])};
  const cliBrowserMatch = /^cli-browser#(\d+)$/.exec(raw);
  if (cliBrowserMatch) return {kind: 'cli_browser', index: Number(cliBrowserMatch[1])};
  const warmingMatch = /^warming#(\d+)$/.exec(raw);
  if (warmingMatch) return {kind: 'warming', index: Number(warmingMatch[1])};
  return {kind: 'raw', raw};
}

export type TraceEndpointResult = {
  domain: string;
  ok: boolean;
  country: string | null;
  colo: string | null;
  ip: string | null;
  latency_ms: number | null;
  error: string | null;
};

export type DnsResolverExitResult = {
  checked: boolean;
  resolver_ip?: string | null;
  resolver_country?: string | null;
  resolver_geo?: string | null;
  leaked_restricted_region: boolean;
  error?: string | null;
};

export type SlotExitPurityAudit = {
  slot_label: string;
  slot_labels?: string[];
  source: string;
  proxy_port?: number | null;
  ok: boolean;
  ip?: string | null;
  country?: string | null;
  city?: string | null;
  asn?: string | null;
  isp?: string | null;
  rir?: string | null;
  is_residential?: boolean | null;
  is_broadcast?: boolean | null;
  subnet_proxy_count?: number | null;
  purity_risk?: string | null;
  error?: string | null;
};

export type ExitClusterWarning = {
  kind: 'same_ip' | 'same_subnet24';
  value: string;
  asns: string[];
  slot_labels: string[];
};

export type ConsistencyProbeReport = {
  context_id?: string | null;
  claude: TraceEndpointResult;
  persona: TraceEndpointResult;
  unlisted_dns: TraceEndpointResult;
  exit_isp: Exit | null;
  same_country: boolean | null;
  same_exit_ip: boolean | null;
  unlisted_same_country: boolean | null;
  dns_resolver?: DnsResolverExitResult | null;
  slot_audits?: SlotExitPurityAudit[];
  exit_clusters?: ExitClusterWarning[];
  slot_audit_omitted?: number;
};

export type RiskCheckStatus = 'ok' | 'warn' | 'fail' | 'pending';

export type RiskCheckId =
  | 'claude_exit'
  | 'persona_consistency'
  | 'browser_dns_lock'
  | 'mihomo_dns_leak'
  | 'kyc_routing_rules'
  | 'exit_isp_kind';

export type RiskCheckItem = {
  id: RiskCheckId;
  status: RiskCheckStatus;
  titleKey: string;
  summaryKey: string;
  summaryParams?: Record<string, string | number>;
  detailKeys?: string[];
};

export function compareProbeExits(probe: ConsistencyProbeReport): 'same_ip' | 'same_country' | 'different_country' | 'unknown' {
  const a = probe.claude;
  const b = probe.persona;
  if (!a.ok || !b.ok || !a.country?.trim() || !b.country?.trim()) return 'unknown';
  const sameCountry = a.country.trim().toUpperCase() === b.country.trim().toUpperCase();
  if (!sameCountry && probe.same_country === false) return 'different_country';
  if (!sameCountry || probe.same_country !== true || !a.ip?.trim() || !b.ip?.trim()) return 'unknown';
  if (probe.same_exit_ip === true && a.ip.trim() === b.ip.trim()) return 'same_ip';
  if (probe.same_exit_ip === false && a.ip.trim() !== b.ip.trim()) return 'same_country';
  return 'unknown';
}

export function isCurrentRiskProbe(local: LocalRiskSnapshot | null, probe: ConsistencyProbeReport | null): boolean {
  return Boolean(local?.context_id && probe?.context_id && local.context_id === probe.context_id);
}

export type MobileClientId = 'shadowrocket' | 'clash-mi' | 'stash' | 'sing-box';
export type MobileBridgeMode = 'lan' | 'standalone';

export type MobileBridgeArtifact = {
  client: MobileClientId;
  qrUri: string;
  socksUri: string;
  configText: string;
  filename: string;
};

const CREDENTIAL_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789';
const CREDENTIAL_TOKEN_RE = /^[A-Za-z0-9_-]{4,32}$/;

export {
  DEFAULT_DEDICATED_LISTENER_PORT,
  isValidBridgePort,
  buildMihomoStrictRouteSnippet,
  buildDesktopMihomoAntiLeakYaml,
  buildMultiPortClashYaml,
} from './risk-clash-template';

export function isValidRfc1918Ipv4(ip: string): boolean {
  const trimmed = ip.trim();
  const parts = trimmed.split('.');
  if (parts.length !== 4) return false;
  const octets: number[] = [];
  for (const part of parts) {
    if (!/^(0|[1-9]\d{0,2})$/.test(part)) return false;
    const value = Number(part);
    if (!Number.isInteger(value) || value < 0 || value > 255) return false;
    octets.push(value);
  }
  const [a, b, c, d] = octets;
  if (a === 10) {
    if (b === 0 && c === 0 && d === 0) return false;
    if (b === 255 && c === 255 && d === 255) return false;
    return true;
  }
  if (a === 172 && b >= 16 && b <= 31) {
    if (b === 16 && c === 0 && d === 0) return false;
    if (b === 31 && c === 255 && d === 255) return false;
    return true;
  }
  if (a === 192 && b === 168) {
    if (c === 0 && d === 0) return false;
    if (c === 255 && d === 255) return false;
    return true;
  }
  return false;
}

export function getDedicatedListenerPorts(
  mihomo: Pick<MihomoAudit, 'dedicated_listener_port' | 'dedicated_listener_ports'> | null | undefined,
): number[] {
  if (!mihomo) return [];
  const out: number[] = [];
  if (Array.isArray(mihomo.dedicated_listener_ports)) {
    for (const port of mihomo.dedicated_listener_ports) {
      if (typeof port === 'number' && Number.isInteger(port) && port > 0 && port <= 65535 && !out.includes(port)) {
        out.push(port);
      }
    }
  }
  if (
    typeof mihomo.dedicated_listener_port === 'number' &&
    Number.isInteger(mihomo.dedicated_listener_port) &&
    mihomo.dedicated_listener_port > 0 &&
    mihomo.dedicated_listener_port <= 65535 &&
    !out.includes(mihomo.dedicated_listener_port)
  ) {
    out.unshift(mihomo.dedicated_listener_port);
  }
  return out;
}

export function maskIpAddress(ip: string | null | undefined, mask: boolean): string {
  const trimmed = ip?.trim();
  if (!trimmed) return '—';
  if (!mask) return trimmed;
  if (trimmed.includes('.')) {
    const parts = trimmed.split('.');
    if (parts.length === 4) return `${parts[0]}.${parts[1]}.*.*`;
  }
  if (trimmed.includes(':')) {
    const parts = trimmed.split(':').filter(Boolean);
    if (parts.length >= 2) return `${parts[0]}:${parts[1]}:*:*`;
    return '*:*';
  }
  return '***';
}

export function generateBridgeCredentials(randomBytes?: Uint8Array): {username: string; password: string} {
  const buf = randomBytes && randomBytes.length >= 22 ? randomBytes : new Uint8Array(22);
  if (!randomBytes || randomBytes.length < 22) {
    try {
      if (typeof globalThis.crypto?.getRandomValues !== 'function') throw new Error('risk_secure_random_unavailable');
      globalThis.crypto.getRandomValues(buf);
    } catch {
      throw new Error('risk_secure_random_unavailable');
    }
  }
  const pick = (offset: number, length: number) => {
    let out = '';
    for (let i = 0; i < length; i++) {
      out += CREDENTIAL_ALPHABET[buf[offset + i] % CREDENTIAL_ALPHABET.length];
    }
    return out;
  };
  return {
    username: `kyc${pick(0, 6)}`,
    password: pick(6, 16),
  };
}

export function summarizeRiskChecks(checks: readonly RiskCheckItem[]): RiskCheckStatus {
  if (checks.some(item => item.status === 'fail')) return 'fail';
  if (checks.every(item => item.status === 'pending')) return 'pending';
  if (checks.some(item => item.status === 'warn' || item.status === 'pending')) return 'warn';
  return 'ok';
}

export function classifyRiskExitIsp(
  exit?: ExitPurityFields | null,
): 'isp' | 'hosting' | 'unknown' {
  return classifyBrowserExitIsp(exit);
}

export function formatExitIspLabel(exit?: Pick<Exit, 'isp' | 'asn'> | null): string {
  const isp = exit?.isp?.trim() || '';
  const asn = extractCanonicalAsn(exit);
  if (!isp && !asn) return '—';
  if (!isp) return asn!;
  if (asn && !new RegExp(`\\b${asn}\\b`, 'i').test(isp)) {
    return `${isp} · ${asn}`;
  }
  return isp;
}

export function resolveRiskBanner(
  local: LocalRiskSnapshot | null,
  probe: ConsistencyProbeReport | null,
  checks: readonly RiskCheckItem[],
): {status: RiskCheckStatus; titleKey: string; descKey: string} {
  if (!local) {
    return {
      status: 'pending',
      titleKey: 'risk.auditStatus.pendingTitle',
      descKey: 'risk.auditStatus.pendingDesc',
    };
  }
  const staticChecks = checks.filter(
    item =>
      item.id === 'browser_dns_lock' ||
      item.id === 'mihomo_dns_leak' ||
      item.id === 'kyc_routing_rules',
  );
  const staticAllOk =
    staticChecks.length === 3 && staticChecks.every(item => item.status === 'ok');
  const staticHasWarnOrFail = staticChecks.some(
    item => item.status === 'warn' || item.status === 'fail',
  );
  const strictRouteNeedsFix = Boolean(
    local.mihomo.tun_enabled === true && local.mihomo.tun_strict_route === false,
  );
  const overall = summarizeRiskChecks(checks);

  if (!probe) {
    if (staticAllOk) {
      return {
        status: 'ok',
        titleKey: 'risk.auditStatus.localReadyTitle',
        descKey: 'risk.auditStatus.localReadyDesc',
      };
    }
    if (staticHasWarnOrFail) {
      return {
        status: overall === 'fail' ? 'fail' : 'warn',
        titleKey: 'risk.auditStatus.warnTitle',
        descKey: strictRouteNeedsFix
          ? 'risk.auditStatus.warnDesc'
          : 'risk.auditStatus.warnStaticNoStrictDesc',
      };
    }
    return {
      status: overall === 'pending' ? 'pending' : 'warn',
      titleKey:
        overall === 'pending'
          ? 'risk.auditStatus.pendingTitle'
          : 'risk.auditStatus.staticPendingTitle',
      descKey:
        overall === 'pending'
          ? 'risk.auditStatus.pendingDesc'
          : 'risk.auditStatus.staticPendingDesc',
    };
  }

  if (overall === 'ok') {
    return {
      status: 'ok',
      titleKey: 'risk.auditStatus.okTitle',
      descKey: 'risk.auditStatus.okDesc',
    };
  }

  const claudeCheck = checks.find(item => item.id === 'claude_exit');
  const personaCheck = checks.find(item => item.id === 'persona_consistency');
  const ispCheck = checks.find(item => item.id === 'exit_isp_kind');
  const staticHasFail = staticChecks.some(item => item.status === 'fail');

  if (
    ispCheck?.status === 'fail' &&
    claudeCheck?.status !== 'fail' &&
    personaCheck?.status !== 'fail' &&
    !staticHasFail
  ) {
    return {
      status: 'fail',
      titleKey: 'risk.auditStatus.ispHostingTitle',
      descKey: 'risk.auditStatus.ispHostingDesc',
    };
  }

  if (staticAllOk) {
    if (claudeCheck?.status === 'ok' && personaCheck?.status === 'ok') {
      return {
        status: 'warn',
        titleKey: 'risk.auditStatus.ispPendingTitle',
        descKey: 'risk.auditStatus.ispPendingDesc',
      };
    }
    if (overall === 'fail') {
      return {
        status: 'fail',
        titleKey: 'risk.auditStatus.failTitle',
        descKey: 'risk.auditStatus.failDesc',
      };
    }
    return {
      status: 'warn',
      titleKey: 'risk.auditStatus.probeWarnTitle',
      descKey: 'risk.auditStatus.probeWarnDesc',
    };
  }

  if (overall === 'fail') {
    return {
      status: 'fail',
      titleKey: 'risk.auditStatus.failTitle',
      descKey: 'risk.auditStatus.failDesc',
    };
  }
  return {
    status: 'warn',
    titleKey: 'risk.auditStatus.warnTitle',
    descKey: strictRouteNeedsFix
      ? 'risk.auditStatus.warnDesc'
      : 'risk.auditStatus.warnStaticNoStrictDesc',
  };
}

export function evaluateRiskChecks(
  local: LocalRiskSnapshot | null,
  probe: ConsistencyProbeReport | null,
  privacyMask = false,
): RiskCheckItem[] {
  const checks: RiskCheckItem[] = [];

  // 1. claude.ai 主站出口核验
  if (!probe) {
    checks.push({
      id: 'claude_exit',
      status: 'pending',
      titleKey: 'risk.check.claudeExit.title',
      summaryKey: 'risk.check.claudeExit.pending',
    });
  } else if (!probe.claude.ok) {
    checks.push({
      id: 'claude_exit',
      status: 'fail',
      titleKey: 'risk.check.claudeExit.title',
      summaryKey: 'risk.check.claudeExit.fail',
      summaryParams: {error: probe.claude.error || 'timeout'},
    });
  } else if (!probe.claude.country?.trim()) {
    checks.push({id: 'claude_exit', status: 'pending', titleKey: 'risk.check.claudeExit.title', summaryKey: 'risk.check.claudeExit.unknown'});
  } else {
    const targetCountry = local?.browser.target_country?.trim().toUpperCase();
    const actualCountry = probe.claude.country.trim().toUpperCase();
    if (targetCountry && targetCountry !== actualCountry) {
      checks.push({
        id: 'claude_exit',
        status: 'warn',
        titleKey: 'risk.check.claudeExit.title',
        summaryKey: 'risk.check.claudeExit.targetMismatch',
        summaryParams: {
          actual: actualCountry,
          target: targetCountry,
          ip: maskIpAddress(probe.claude.ip, privacyMask),
        },
      });
    } else {
      checks.push({
        id: 'claude_exit',
        status: 'ok',
        titleKey: 'risk.check.claudeExit.title',
        summaryKey: 'risk.check.claudeExit.ok',
        summaryParams: {
          country: actualCountry,
          colo: probe.claude.colo || '—',
          ip: maskIpAddress(probe.claude.ip, privacyMask),
        },
      });
    }
  }

  // 2. withpersona.com KYC 跨域出口一致性
  if (!probe) {
    checks.push({
      id: 'persona_consistency',
      status: 'pending',
      titleKey: 'risk.check.personaConsistency.title',
      summaryKey: 'risk.check.personaConsistency.pending',
    });
  } else if (!probe.persona.ok || !probe.claude.ok) {
    const detail = !probe.persona.ok
      ? `withpersona.com: ${probe.persona.error || 'timeout'}`
      : `claude.ai: ${probe.claude.error || 'timeout'}`;
    checks.push({
      id: 'persona_consistency',
      status: 'fail',
      titleKey: 'risk.check.personaConsistency.title',
      summaryKey: 'risk.check.personaConsistency.unreachable',
      summaryParams: {error: detail},
    });
  } else if (compareProbeExits(probe) === 'different_country') {
    checks.push({
      id: 'persona_consistency',
      status: 'fail',
      titleKey: 'risk.check.personaConsistency.title',
      summaryKey: 'risk.check.personaConsistency.countryMismatch',
      summaryParams: {
        claudeCountry: probe.claude.country || '?',
        personaCountry: probe.persona.country || '?',
        personaIp: maskIpAddress(probe.persona.ip, privacyMask),
      },
    });
  } else if (compareProbeExits(probe) === 'same_country') {
    checks.push({
      id: 'persona_consistency',
      status: 'warn',
      titleKey: 'risk.check.personaConsistency.title',
      summaryKey: 'risk.check.personaConsistency.ipDiffSameCountry',
      summaryParams: {
        country: probe.persona.country || '?',
        claudeIp: maskIpAddress(probe.claude.ip, privacyMask),
        personaIp: maskIpAddress(probe.persona.ip, privacyMask),
      },
    });
  } else if (compareProbeExits(probe) === 'same_ip') {
    checks.push({
      id: 'persona_consistency',
      status: 'ok',
      titleKey: 'risk.check.personaConsistency.title',
      summaryKey: 'risk.check.personaConsistency.ok',
      summaryParams: {
        country: probe.persona.country || '?',
        ip: maskIpAddress(probe.persona.ip, privacyMask),
      },
    });
  } else {
    checks.push({id: 'persona_consistency', status: 'pending', titleKey: 'risk.check.personaConsistency.title', summaryKey: 'risk.check.personaConsistency.unknown'});
  }

  // 3. 绑定浏览器远程 DNS 强锁（MAP * ~NOTFOUND）
  if (!local) {
    checks.push({
      id: 'browser_dns_lock',
      status: 'pending',
      titleKey: 'risk.check.browserDnsLock.title',
      summaryKey: 'risk.check.browserDnsLock.pending',
    });
  } else if (local.browser.remote_dns_locked) {
    const dedicatedPorts = getDedicatedListenerPorts(local.mihomo);
    const browserPort = local.browser.proxy_local_port;
    if (browserPort && dedicatedPorts.includes(browserPort)) {
      checks.push({
        id: 'browser_dns_lock',
        status: 'ok',
        titleKey: 'risk.check.browserDnsLock.title',
        summaryKey: 'risk.check.browserDnsLock.okDedicated',
        summaryParams: {port: browserPort},
      });
    } else {
      checks.push({
        id: 'browser_dns_lock',
        status: 'ok',
        titleKey: 'risk.check.browserDnsLock.title',
        summaryKey: 'risk.check.browserDnsLock.okSocks',
        summaryParams: {port: browserPort ?? '—'},
      });
    }
  } else if (local.browser.proxy_configured) {
    checks.push({
      id: 'browser_dns_lock',
      status: 'warn',
      titleKey: 'risk.check.browserDnsLock.title',
      summaryKey: 'risk.check.browserDnsLock.warnHttpScheme',
      summaryParams: {scheme: local.browser.proxy_scheme || 'http'},
    });
  } else {
    checks.push({
      id: 'browser_dns_lock',
      status: 'warn',
      titleKey: 'risk.check.browserDnsLock.title',
      summaryKey: 'risk.check.browserDnsLock.warnFollowTun',
    });
  }

  // 4. Configuration evidence and HTTP routing samples; neither measures DNS packets.
  if (!local) {
    checks.push({id: 'mihomo_dns_leak', status: 'pending', titleKey: 'risk.check.mihomoDnsLeak.title', summaryKey: 'risk.check.mihomoDnsLeak.pending'});
  } else {
    const m = local.mihomo;
    const issues: string[] = [];
    const unknowns: string[] = [];
    const add = (reason: string) => issues.push(`risk.check.mihomoDnsLeak.${reason}`);
    const unknown = (reason: string) => unknowns.push(`risk.check.mihomoDnsLeak.${reason}`);
    if (probe?.dns_resolver?.leaked_restricted_region) add('dnsResolverLeaked');
    else if (probe?.dns_resolver && (probe.dns_resolver.checked === false || Boolean(probe.dns_resolver.error))) {
      unknown('projectionIncomplete');
    }
    if (probe?.unlisted_same_country === false && probe.claude.ok && probe.unlisted_dns.ok) add('unlistedMismatch');
    if (!m.detected) {
      unknown('notDetected');
    } else {
      if (m.config_source !== 'running_core' || m.config_source_status !== 'confirmed') unknown('unconfirmedSource');
      if (m.dns_enabled === false) add('dnsDisabled');
      else if (m.dns_enabled !== true) unknown('dnsUnknown');
      if (m.tun_enabled === true) {
        if (m.tun_strict_route === false) add('strictRouteDisabled');
        else if (m.tun_strict_route !== true) unknown('strictRouteUnknown');
      } else if (m.tun_enabled !== false) unknown('tunUnknown');
      if (m.dns_respect_rules === false) add(m.dns_has_domestic_plain && m.has_geoip_cn ? 'failDomesticLeak' : 'respectRulesDisabled');
      else if (m.dns_respect_rules !== true) unknown('respectRulesUnknown');
      if (m.dns_ipv6_enabled === true) add('ipv6Enabled');
      if (m.dns_respect_rules_prefer_h3_conflict) add('respectRulesPreferH3');
      if (m.default_clash_port_7890 === true) add('defaultClashPort7890');
      if (m.dns_projection_complete !== true) unknown('projectionIncomplete');
      else if (m.dns_has_encrypted_resolver !== true) add('noEncryptedDns');
      else if (!m.dns_has_remote_doh && m.dns_has_domestic_encrypted) add('domesticEncryptedDns');
    }
    if (local.system.secondary_plaintext_dns_active && local.system.tun_adapter_active && m.tun_strict_route !== true) add('warnSecondaryDns');
    if (local.system.global_ipv6_active === true) add('globalIpv6Active');
    const reasons = [...issues, ...unknowns];
    const dnsLeaked = Boolean(probe?.dns_resolver?.leaked_restricted_region);
    checks.push({
      id: 'mihomo_dns_leak',
      status: dnsLeaked ? 'fail' : issues.length ? 'warn' : unknowns.length ? 'pending' : 'ok',
      titleKey: 'risk.check.mihomoDnsLeak.title',
      summaryKey: reasons[0] ?? 'risk.check.mihomoDnsLeak.ok',
      summaryParams: {
        claudeCountry: probe?.claude.country || '?',
        dnsCountry: probe?.unlisted_dns.country || '?',
        dnsResolverCountry: probe?.dns_resolver?.resolver_country || '?',
      },
      detailKeys: reasons.slice(1),
    });
  }

  // 5. KYC 身份核验域名分流与 QUIC/独立监听加固
  if (!local) {
    checks.push({
      id: 'kyc_routing_rules',
      status: 'pending',
      titleKey: 'risk.check.kycRoutingRules.title',
      summaryKey: 'risk.check.kycRoutingRules.pending',
    });
  } else if (!local.mihomo.detected) {
    if (probe && compareProbeExits(probe) === 'same_ip') {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'ok',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.okProbed',
      });
    } else {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'warn',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.notDetected',
      });
    }
  } else if (local.mihomo.config_source !== 'running_core' || local.mihomo.config_source_status !== 'confirmed') {
    checks.push({id: 'kyc_routing_rules', status: 'pending', titleKey: 'risk.check.kycRoutingRules.title', summaryKey: 'risk.check.kycRoutingRules.unconfirmedSource'});
  } else {
    const detailKeys: string[] = [];
    if (local.mihomo.has_sift_rules === false) {
      detailKeys.push('risk.check.kycRoutingRules.missingSift');
    }
    if (local.mihomo.has_telemetry_rules === false) {
      detailKeys.push('risk.check.kycRoutingRules.missingTelemetry');
    }
    if (local.mihomo.sub_rules_fake_ip_guarded === false) {
      detailKeys.push('risk.check.kycRoutingRules.missingSubRuleFakeIpReject');
    }
    if (local.mihomo.sub_rules_leak_guarded === false && local.mihomo.sub_rules_fake_ip_guarded !== false) {
      detailKeys.push('risk.check.kycRoutingRules.incompleteSubRuleGuards');
    }
    const exposed = local.mihomo.dedicated_listener_exposed_ports ?? [];
    const udp = local.mihomo.dedicated_listener_udp_ports ?? [];
    const shared = local.mihomo.shared_listener_target_groups ?? [];
    if (exposed.length) detailKeys.push('risk.check.kycRoutingRules.exposedListenerPorts');
    if (udp.length) detailKeys.push('risk.check.kycRoutingRules.udpListenerPorts');
    if (shared.length) detailKeys.push('risk.check.kycRoutingRules.sharedListenerTargets');
    const listenerDetails = {
      exposed: exposed.map(port => ':' + port).join(', '),
      udp: udp.map(port => ':' + port).join(', '),
      groups: shared.join(' · '),
    };
    const dedicatedPorts = getDedicatedListenerPorts(local.mihomo);
    const matchedDedicatedPort =
      local.browser.proxy_local_port && dedicatedPorts.includes(local.browser.proxy_local_port)
        ? local.browser.proxy_local_port
        : (dedicatedPorts[0] ?? null);
    if (!local.mihomo.has_persona_rules) {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'warn',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.missingPersona',
        summaryParams: listenerDetails,
        ...(detailKeys.length > 0 ? {detailKeys} : {}),
      });
    } else if (!local.mihomo.has_quic_reject || !matchedDedicatedPort) {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'warn',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.warnMissingQuicOrListener',
        summaryParams: listenerDetails,
        ...(detailKeys.length > 0 ? {detailKeys} : {}),
      });
    } else if (detailKeys.length > 0) {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'warn',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.warnIncompleteRules',
        summaryParams: {port: matchedDedicatedPort, ...listenerDetails},
        detailKeys,
      });
    } else {
      checks.push({
        id: 'kyc_routing_rules',
        status: 'ok',
        titleKey: 'risk.check.kycRoutingRules.title',
        summaryKey: 'risk.check.kycRoutingRules.okFull',
        summaryParams: {port: matchedDedicatedPort},
      });
    }
  }

  // 6. 出口住宅 ISP / 机房属性核验
  if (!probe) {
    checks.push({
      id: 'exit_isp_kind',
      status: 'pending',
      titleKey: 'risk.check.exitIspKind.title',
      summaryKey: 'risk.check.exitIspKind.pending',
    });
  } else {
    const kind = classifyRiskExitIsp(probe.exit_isp);
    const ispLabel = formatExitIspLabel(probe.exit_isp);
    const purityRisk = getExitPurityRiskReason(probe.exit_isp);
    if (kind === 'isp') {
      checks.push({
        id: 'exit_isp_kind',
        status: 'ok',
        titleKey: 'risk.check.exitIspKind.title',
        summaryKey: 'risk.check.exitIspKind.okIsp',
        summaryParams: {isp: ispLabel},
      });
    } else if (kind === 'hosting') {
      const failSummaryKey =
        purityRisk === 'broadcast'
          ? 'risk.check.exitIspKind.failBroadcast'
          : purityRisk === 'non_residential'
            ? 'risk.check.exitIspKind.failNonResidential'
            : purityRisk === 'dirty_subnet'
              ? 'risk.check.exitIspKind.failDirtySubnet'
              : purityRisk === 'rir_geo_mismatch'
                ? 'risk.check.exitIspKind.failRirMismatch'
                : 'risk.check.exitIspKind.failHosting';
      checks.push({
        id: 'exit_isp_kind',
        status: 'fail',
        titleKey: 'risk.check.exitIspKind.title',
        summaryKey: failSummaryKey,
        summaryParams: {
          isp: ispLabel,
          subnetCount: probe.exit_isp?.subnet_proxy_count ?? 0,
          rir: probe.exit_isp?.rir || '?',
          country: probe.exit_isp?.country || '?',
        },
      });
    } else {
      checks.push({
        id: 'exit_isp_kind',
        status: 'warn',
        titleKey: 'risk.check.exitIspKind.title',
        summaryKey:
          probe.exit_isp?.hosting === false
            ? 'risk.check.exitIspKind.unknownUnverified'
            : 'risk.check.exitIspKind.unknown',
        summaryParams: {isp: ispLabel},
      });
    }
  }

  return checks;
}

const VALID_PROXY_HOST_RE = /^(?=.{1,128}$)(?!-)[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+$/;

function stripCodePasteQuotesAndComma(raw: string): string {
  const trimmed = raw.trim();
  const quoted = trimmed.match(/^(['"])([^\r\n]*?)\1\s*[,;]?$/);
  if (quoted) return quoted[2].trim();
  return trimmed;
}

export function parsePortInput(raw: string): number {
  const cleaned = stripCodePasteQuotesAndComma(raw).replace(/[,;\s]+$/g, '');
  if (!/^\d{1,5}$/.test(cleaned)) return Number.NaN;
  return Number(cleaned);
}

export function buildShadowrocketSocksQrUri(opts: {
  host: string;
  port: number;
  username?: string;
  password?: string;
  remarks?: string;
}): string | null {
  const host = stripCodePasteQuotesAndComma(opts.host).replace(/^['"\s]+|['",;\s]+$/g, '');
  const user = stripCodePasteQuotesAndComma(opts.username ?? '');
  const rawPass = (opts.password ?? '').trim();
  const passQuotedComma = rawPass.match(/^(['"])([^\r\n]+)\1\s*[,;]$/);
  const pass = passQuotedComma ? passQuotedComma[2] : rawPass;
  if (!VALID_PROXY_HOST_RE.test(host)) return null;
  if (!Number.isInteger(opts.port) || opts.port < 1 || opts.port > 65535) return null;
  if (/[\r\n\0]/.test(user) || /[\r\n\0]/.test(pass)) return null;
  if (!user && pass) return null;

  const auth = user ? `${encodeURIComponent(user)}:${encodeURIComponent(pass)}@` : '';
  const remarks = encodeURIComponent((opts.remarks ?? 'Claude-Local-KYC').trim() || 'Claude-Local-KYC');
  const uri = `socks5://${auth}${host}:${opts.port}?remarks=${remarks}#${remarks}`;
  return new TextEncoder().encode(uri).length <= 265 ? uri : null;
}

const MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES = [
  ...ANTHROPIC_CORE_DOMAINS,
  ...ANTHROPIC_SERVICE_DOMAINS,
  ...ANTHROPIC_PUSH_EXACT_DOMAINS,
  'cloudflare.com',
] as const;

const MOBILE_ANTHROPIC_IPV4_CIDRS = ANTHROPIC_OFFICIAL_IPV4_CIDRS;

export function buildShadowrocketUniversalAntiLeakConf(): {configText: string; filename: string} {
  return {
    filename: 'claude-local-kyc-shadowrocket-antileak.conf',
    configText: [
      '# Claude-Local Universal KYC Anti-Leak Profile (Shadowrocket / iPhone)',
      '# Zero node secrets stored: routes all TCP via your active Home-screen node (e.g. Kookeey -> Proxy Through iKuuu),',
      '# enforces IP-literal remote DoH (campus UDP:53 safe), disables IPv6 leaks, and blocks QUIC (UDP 443) + WebRTC STUN.',
      '[General]',
      'bypass-system = true',
      'skip-proxy = 127.0.0.1, ::1, localhost',
      'tun-excluded-routes = 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16',
      'dns-server = https://1.1.1.1/dns-query, https://8.8.8.8/dns-query',
      'ipv6 = false',
      'prefer-ipv6 = false',
      'always-real-ip = *.local, *.lan, *.home.arpa, stun.*, time.windows.com, time.apple.com',
      'udp-policy-not-supported-behaviour = REJECT',
      '',
      '[Rule]',
      'AND,((PROTOCOL,UDP),(DEST-PORT,443)),REJECT-NO-DROP',
      'AND,((PROTOCOL,UDP),(DEST-PORT,3478)),REJECT',
      'AND,((PROTOCOL,UDP),(DEST-PORT,5349)),REJECT',
      'AND,((PROTOCOL,UDP),(DEST-PORT,19302)),REJECT',
      'DOMAIN-KEYWORD,stun,REJECT',
      'DOMAIN-KEYWORD,datadoghq,PROXY',
      ...MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES.map(domain => `DOMAIN-SUFFIX,${domain},PROXY`),
      ...MOBILE_ANTHROPIC_IPV4_CIDRS.map(cidr => `IP-CIDR,${cidr},PROXY,no-resolve`),
      'IP-CIDR,10.0.0.0/8,DIRECT,no-resolve',
      'IP-CIDR,172.16.0.0/12,DIRECT,no-resolve',
      'IP-CIDR,192.168.0.0/16,DIRECT,no-resolve',
      'FINAL,PROXY,dns-failed',
    ].join('\n'),
  };
}

export function buildMobileBridgeConfig(opts: {
  client: MobileClientId;
  lanIp: string;
  port: number;
  username: string;
  password: string;
}): MobileBridgeArtifact | null {
  const lanIp = opts.lanIp.trim();
  const username = opts.username.trim();
  const password = opts.password.trim();
  if (!isValidRfc1918Ipv4(lanIp) || !isValidBridgePort(opts.port)) return null;
  if (!CREDENTIAL_TOKEN_RE.test(username) || !CREDENTIAL_TOKEN_RE.test(password)) return null;

  const socksUri = `socks5://${username}:${password}@${lanIp}:${opts.port}#Claude-Local-KYC`;

  if (opts.client === 'shadowrocket') {
    const qrUri =
      buildShadowrocketSocksQrUri({
        host: lanIp,
        port: opts.port,
        username,
        password,
        remarks: 'Claude-Local-KYC',
      }) ?? socksUri;
    const configText = [
      '# Claude-Local Mobile KYC Same-Origin Bridge (Shadowrocket)',
      '# Upstream residential credentials stay on PC; close LAN listener after KYC.',
      '[General]',
      'bypass-system = true',
      'skip-proxy = 127.0.0.1, ::1, localhost',
      'tun-excluded-routes = 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16',
      'dns-server = https://1.1.1.1/dns-query, https://8.8.8.8/dns-query',
      'ipv6 = false',
      'prefer-ipv6 = false',
      'always-real-ip = *.local, *.lan, *.home.arpa, stun.*, time.windows.com, time.apple.com',
      'udp-policy-not-supported-behaviour = REJECT',
      '',
      '[Proxy]',
      `CL-PC-Residential = socks5, ${lanIp}, ${opts.port}, ${username}, ${password}`,
      '',
      '[Rule]',
      'AND,((PROTOCOL,UDP),(DEST-PORT,443)),REJECT-NO-DROP',
      'AND,((PROTOCOL,UDP),(DEST-PORT,3478)),REJECT',
      'AND,((PROTOCOL,UDP),(DEST-PORT,5349)),REJECT',
      'AND,((PROTOCOL,UDP),(DEST-PORT,19302)),REJECT',
      'DOMAIN-KEYWORD,stun,REJECT',
      'DOMAIN-KEYWORD,datadoghq,CL-PC-Residential',
      ...MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES.map(domain => `DOMAIN-SUFFIX,${domain},CL-PC-Residential`),
      ...MOBILE_ANTHROPIC_IPV4_CIDRS.map(cidr => `IP-CIDR,${cidr},CL-PC-Residential,no-resolve`),
      'IP-CIDR,10.0.0.0/8,DIRECT,no-resolve',
      'IP-CIDR,172.16.0.0/12,DIRECT,no-resolve',
      'IP-CIDR,192.168.0.0/16,DIRECT,no-resolve',
      'FINAL,CL-PC-Residential,dns-failed',
    ].join('\n');
    return {
      client: 'shadowrocket',
      qrUri,
      socksUri,
      configText,
      filename: 'claude-local-kyc-shadowrocket.conf',
    };
  }

  if (opts.client === 'clash-mi') {
    const configText = [
      '# Claude-Local Mobile KYC Same-Origin Bridge (Clash Mi / FlClash / Mihomo)',
      'mixed-port: 17890',
      'allow-lan: false',
      'mode: rule',
      'ipv6: false',
      'unified-delay: true',
      'tcp-concurrent: true',
      '',
      'tun:',
      '  enable: true',
      '  stack: gvisor',
      '  auto-route: true',
      '  strict-route: true',
      '  inet4-route-exclude-address:',
      '    - 127.0.0.0/8',
      '    - 10.0.0.0/8',
      '    - 172.16.0.0/12',
      '    - 192.168.0.0/16',
      '  inet6-route-exclude-address:',
      '    - ::1/128',
      '  dns-hijack:',
      '    - any:53',
      '    - tcp://any:53',
      '',
      'dns:',
      '  enable: true',
      '  ipv6: false',
      '  enhanced-mode: fake-ip',
      '  fake-ip-range: 198.18.0.1/16',
      '  respect-rules: true',
      '  proxy-server-nameserver:',
      '    - https://223.5.5.5/dns-query',
      '    - https://1.12.12.12/dns-query',
      '  nameserver:',
      '    - https://1.1.1.1/dns-query#CL-PC-Residential',
      '    - https://8.8.8.8/dns-query#CL-PC-Residential',
      '',
      'proxies:',
      '  - name: CL-PC-Residential',
      '    type: socks5',
      `    server: ${lanIp}`,
      `    port: ${opts.port}`,
      `    username: "${username}"`,
      `    password: "${password}"`,
      '    udp: false',
      '',
      'rules:',
      '  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT',
      '  - DOMAIN-KEYWORD,stun,REJECT',
      '  - IP-CIDR,1.1.1.1/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,1.0.0.1/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,8.8.8.8/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,8.8.4.4/32,CL-PC-Residential,no-resolve',
      '  - DOMAIN-KEYWORD,datadoghq,CL-PC-Residential',
      ...MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES.map(domain => `  - DOMAIN-SUFFIX,${domain},CL-PC-Residential`),
      ...MOBILE_ANTHROPIC_IPV4_CIDRS.map(cidr => `  - IP-CIDR,${cidr},CL-PC-Residential,no-resolve`),
      '  - IP-CIDR,127.0.0.0/8,DIRECT,no-resolve',
      '  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve',
      '  - IP-CIDR,172.16.0.0/12,DIRECT,no-resolve',
      '  - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve',
      '  - MATCH,CL-PC-Residential',
    ].join('\n');
    return {
      client: 'clash-mi',
      qrUri: socksUri,
      socksUri,
      configText,
      filename: 'claude-local-kyc-mihomo.yaml',
    };
  }

  if (opts.client === 'stash') {
    const configText = [
      '# Claude-Local Mobile KYC Same-Origin Bridge (Stash iOS)',
      'mode: rule',
      'allow-lan: false',
      'ipv6: false',
      '',
      'dns:',
      '  enable: true',
      '  ipv6: false',
      '  enhanced-mode: fake-ip',
      '  fake-ip-range: 198.18.0.1/16',
      '  nameserver:',
      '    - https://1.1.1.1/dns-query',
      '    - https://8.8.8.8/dns-query',
      '',
      'proxies:',
      '  - name: CL-PC-Residential',
      '    type: socks5',
      `    server: ${lanIp}`,
      `    port: ${opts.port}`,
      `    username: "${username}"`,
      `    password: "${password}"`,
      '    udp: false',
      '',
      'rules:',
      '  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT',
      '  - DOMAIN-KEYWORD,stun,REJECT',
      '  - IP-CIDR,1.1.1.1/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,1.0.0.1/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,8.8.8.8/32,CL-PC-Residential,no-resolve',
      '  - IP-CIDR,8.8.4.4/32,CL-PC-Residential,no-resolve',
      '  - DOMAIN-KEYWORD,datadoghq,CL-PC-Residential',
      ...MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES.map(domain => `  - DOMAIN-SUFFIX,${domain},CL-PC-Residential`),
      ...MOBILE_ANTHROPIC_IPV4_CIDRS.map(cidr => `  - IP-CIDR,${cidr},CL-PC-Residential,no-resolve`),
      '  - IP-CIDR,127.0.0.0/8,DIRECT,no-resolve',
      '  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve',
      '  - IP-CIDR,172.16.0.0/12,DIRECT,no-resolve',
      '  - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve',
      '  - MATCH,CL-PC-Residential',
    ].join('\n');
    return {
      client: 'stash',
      qrUri: socksUri,
      socksUri,
      configText,
      filename: 'claude-local-kyc-stash.yaml',
    };
  }

  if (opts.client !== 'sing-box') {
    return null;
  }

  const singBoxObj = {
    log: {level: 'warn'},
    dns: {
      servers: [
        {
          tag: 'remote-doh',
          type: 'https',
          server: '1.1.1.1',
          server_port: 443,
          path: '/dns-query',
          detour: 'cl-pc-residential',
        },
      ],
      final: 'remote-doh',
      strategy: 'ipv4_only',
    },
    inbounds: [
      {
        type: 'tun',
        tag: 'tun-in',
        address: ['172.19.0.1/30'],
        auto_route: true,
        strict_route: true,
        route_exclude_address: ['10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16'],
      },
    ],
    outbounds: [
      {
        type: 'socks',
        tag: 'cl-pc-residential',
        server: lanIp,
        server_port: opts.port,
        version: '5',
        username,
        password,
        network: 'tcp',
      },
      {type: 'direct', tag: 'direct'},
    ],
    route: {
      auto_detect_interface: true,
      rules: [
        {action: 'sniff'},
        {protocol: 'dns', action: 'hijack-dns'},
        {network: 'udp', port: [443, 3478, 5349, 19302], action: 'reject'},
        {domain_keyword: ['stun'], action: 'reject'},
        {domain_keyword: ['datadoghq'], action: 'route', outbound: 'cl-pc-residential'},
        {domain_suffix: [...MOBILE_ANTI_LEAK_DOMAIN_SUFFIXES], action: 'route', outbound: 'cl-pc-residential'},
        {ip_cidr: [...MOBILE_ANTHROPIC_IPV4_CIDRS], action: 'route', outbound: 'cl-pc-residential'},
        {ip_cidr: ['127.0.0.0/8', '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16'], action: 'route', outbound: 'direct'},
      ],
      final: 'cl-pc-residential',
    },
  };

  return {
    client: 'sing-box',
    qrUri: socksUri,
    socksUri,
    configText: JSON.stringify(singBoxObj, null, 2),
    filename: 'claude-local-kyc-singbox.json',
  };
}

export function buildDesktopDnsFixPrompt(opts: {
  locale?: Locale;
  dedicatedPort?: number;
  enableLanBridge?: boolean;
  lanUsername?: string;
  lanPassword?: string;
  clientKind?: string | null;
  targetTimezone?: string;
}): string {
  const locale = opts.locale ?? 'zh';
  const port = isValidBridgePort(opts.dedicatedPort ?? DEFAULT_DEDICATED_LISTENER_PORT)
    ? (opts.dedicatedPort ?? DEFAULT_DEDICATED_LISTENER_PORT)
    : DEFAULT_DEDICATED_LISTENER_PORT;
  const clientName = opts.clientKind?.trim() || 'Clash Verge Rev / Mihomo';
  const lanOpen = Boolean(opts.enableLanBridge && opts.lanUsername && opts.lanPassword);

  const coreDomainsEn = ANTHROPIC_CORE_DOMAINS.join(', ');
  const serviceDomainsEn = ANTHROPIC_SERVICE_DOMAINS.join(', ');
  const pushDomainsEn = ANTHROPIC_PUSH_EXACT_DOMAINS.map(domain => `DOMAIN:${domain}`).join(', ');
  const supportDomainsEn = DESKTOP_SUPPORT_DOMAINS.join(', ');
  const officialCidrsEn = ANTHROPIC_OFFICIAL_IPV4_CIDRS.join(', ');

  if (locale === 'en') {
    const listenerLine = lanOpen
      ? `5. Dedicated Residential Listener & Temporary Mobile KYC Bridge: Add a Mihomo \`listeners\` entry named \`claude-kyc-residential\` (` +
        `type: mixed, port: ${port}, listen: 0.0.0.0, udp: false, proxy: <the exact static residential proxy/group>, ` +
        `users: [{ username: "${opts.lanUsername}", password: "${opts.lanPassword}" }]). Keep the main \`mixed-port\` \`allow-lan: false\`. ` +
        `If Windows Firewall blocks LAN devices on Private Wi-Fi, allow inbound TCP ${port} on the Private profile only.`
      : `5. Dedicated Local Residential Listener: Add a Mihomo \`listeners\` entry named \`claude-kyc-residential\` (` +
        `type: mixed, port: ${port}, listen: 127.0.0.1, udp: false, proxy: <the exact static residential proxy/group>) so Claude-Local Browser can bind \`socks5://127.0.0.1:${port}\` with remote DNS locked and zero LAN exposure.`;

    return [
      `Please inspect and harden my local ${clientName} configuration to eliminate WebRTC leaks, DNS leaks, and KYC split-routing between claude.ai and withpersona.com.`,
      '1. Back Up & Persist Across Subscription Updates: Back up the active profile and place all changes in the persistent Global Extend Config (Merge) or Extend Script so subscription refreshes never overwrite them, preserving all existing nodes and subscriptions.',
      `2. Unified KYC & Anti-Fraud Residential Routing: Route ALL of the following domains and DoH resolver IPs at highest priority to the EXACT SAME static residential exit used by claude.ai (never transit/fallback nodes, and never place IP-CIDR/GEOIP rules without \`no-resolve\` above them): ${coreDomainsEn} (plus GEOSITE,anthropic when GeoSite is enabled), ${serviceDomainsEn} (plus DOMAIN-KEYWORD,datadoghq), ${pushDomainsEn}, ${supportDomainsEn}, plus official Anthropic IPv4 CIDRs ${officialCidrsEn} (placed after domain rules with \`no-resolve\`; do NOT add shared GCP 34.8.0.0/16), DoH IP-CIDR 1.1.1.1/32, 1.0.0.1/32, 8.8.8.8/32, 8.8.4.4/32 (no-resolve) and Fake-IP leak guard IP-CIDR,198.18.0.0/15,REJECT,no-resolve. Keep localhost, 127.0.0.1 and ::1 DIRECT.`,
      '3. Block WebRTC STUN/TURN, QUIC UDP & Dual-Stack IPv6 Leaks: Set top-level `ipv6: false` and `dns.ipv6: false` (preventing native IPv6 bypass when the residential SOCKS5 exit is IPv4-only), and add explicit rules rejecting UDP ports 443 (QUIC), 3478, 19302 and 5349 (WebRTC STUN/TURN) plus `DOMAIN-KEYWORD,stun,REJECT` (`AND,((NETWORK,UDP),(DST-PORT,443)),REJECT`, `AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT`, `AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT`, `AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT`) so neither TUN nor system browsers can leak real ISP UDP/WebRTC candidates.',
      '4. Eliminate Domestic Plaintext DNS Leaks (Campus/Enterprise Safe): Enable `sniffer.enable: true` (`parse-pure-ip: true`), `dns.respect-rules: true`, and `dns.direct-nameserver-follow-policy: true`; configure `proxy-server-nameserver` (`system`, `https://223.5.5.5/dns-query`, `https://1.12.12.12/dns-query`) strictly for resolving proxy server hostnames; use IP-literal encrypted remote DoH (`https://1.1.1.1/dns-query`, `https://8.8.8.8/dns-query` — avoids campus UDP:53 bootstrap hangs) for non-CN / Claude / Persona domains while keeping `geosite:cn,private` on `system` + domestic DoH via `nameserver-policy`; and set `tun.strict-route: true` with `inet4-route-exclude-address: [127.0.0.0/8, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16]` and `dns-hijack: [any:53, tcp://any:53]` so multi-homed Windows adapters never leak DNS while intranet/domestic traffic stays fast.',
      listenerLine,
      `6. Verify & Report: Reload the config, refresh the subscription once to confirm changes persist, and verify via curl that https://claude.ai/cdn-cgi/trace and https://withpersona.com/cdn-cgi/trace return the exact same exit IP and country code, then remind me to set Claude-Local Browser proxy to socks5://127.0.0.1:${port} and provide a one-step rollback command.`,
    ].join('\n');
  }

  const listenerLineZh = lanOpen
    ? `5. 独立家宽监听与手机 KYC 临时鉴权桥接：在 Mihomo \`listeners\` 中配置独立入口 \`claude-kyc-residential\`（` +
      `type: mixed, port: ${port}, listen: 0.0.0.0, udp: false, proxy: <与 claude.ai 完全一致的静态家宽节点或策略组>, ` +
      `users: [{ username: "${opts.lanUsername}", password: "${opts.lanPassword}" }]），同时保持主端口 \`mixed-port\` 的 \`allow-lan: false\` 不对局域网裸奔；若 Windows 防火墙拦截同一私有 Wi-Fi 手机访问，仅对「专用网络（Private）」临时放行入站 TCP ${port}。`
    : `5. 独立本地家宽监听端口（零局域网暴露 + 物理切断 UDP）：在 Mihomo \`listeners\` 中配置独立入口 \`claude-kyc-residential\`（` +
      `type: mixed, port: ${port}, listen: 127.0.0.1, udp: false, proxy: <与 claude.ai 完全一致的静态家宽节点或策略组>），便于 Claude-Local 浏览环境直接填写 \`socks5://127.0.0.1:${port}\` 同时锁死远程 DNS 与阻断非代理 UDP。`;

  const coreDomainsZh = ANTHROPIC_CORE_DOMAINS.join('、');
  const serviceDomainsZh = ANTHROPIC_SERVICE_DOMAINS.join('、');
  const pushDomainsZh = ANTHROPIC_PUSH_EXACT_DOMAINS.map(domain => `DOMAIN:${domain}`).join('、');
  const supportDomainsZh = DESKTOP_SUPPORT_DOMAINS.join('、');
  const officialCidrsZh = ANTHROPIC_OFFICIAL_IPV4_CIDRS.map(cidr => `\`IP-CIDR,${cidr}\``).join('、');

  return [
    `请检查并加固我本机的 ${clientName} 配置，彻底根治 WebRTC 穿透泄露、DNS 抢答泄露以及 claude.ai 与 KYC 核验服务 withpersona.com 跨域名分流不一致的问题：`,
    '1. 先备份并写入持久化覆写层：先完整备份当前生效配置文件与全局扩展覆写配置/脚本（Merge / Script），将修改写入不会被订阅刷新冲掉的扩展覆写层，保留原有订阅、节点与无关分流规则。',
    `2. 补齐 KYC 与风控全链路同源家宽分流：将以下域名与远程 DoH 解析器 IP 以最高优先级全部强制指向与 claude.ai 完全相同的静态住宅出口策略组（严禁漏入默认中转节点或直连，且严禁在上方放置缺少 \`no-resolve\` 的 IP-CIDR/GEOIP 规则）：${coreDomainsZh}（若内核已启用 GeoSite 可同步添加 GEOSITE,anthropic）、${serviceDomainsZh}（及 DOMAIN-KEYWORD,datadoghq）、${pushDomainsZh}、${supportDomainsZh}，以及 Anthropic 官方 IPv4 网段 ${officialCidrsZh}（置于域名规则之后并带 \`no-resolve\`，切勿误加 Google Cloud 共享段 \`34.8.0.0/16\`）、\`IP-CIDR,1.1.1.1/32\`、\`IP-CIDR,1.0.0.1/32\`、\`IP-CIDR,8.8.8.8/32\`、\`IP-CIDR,8.8.4.4/32\`（\`no-resolve\`）和防 Fake-IP 漏出规则 \`IP-CIDR,198.18.0.0/15,REJECT,no-resolve\`；同时确保 localhost、127.0.0.1、::1 本地回调保持 DIRECT。`,
    '3. 阻断 WebRTC STUN/TURN 穿透、QUIC UDP 旁路与双栈 IPv6 泄露：显式设置顶层 `ipv6: false` 与 `dns.ipv6: false`（防止纯 IPv4 静态家宽下本地运营商原生 IPv6 旁路抢答），并添加 `AND,((NETWORK,UDP),(DST-PORT,443)),REJECT`（阻断 HTTP/3 QUIC）以及 `AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT`、`AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT`、`AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT`、`DOMAIN-KEYWORD,stun,REJECT`（阻断 WebRTC STUN/TURN 探测），防止浏览器在 TUN 或直连下通过 UDP 暴露本机运营商真实公网 IP。',
    '4. 根治国内明文 DNS 抢答泄露（兼容校园网/企业内网）：开启 `sniffer.enable: true`（`parse-pure-ip: true`）、`dns.respect-rules: true` 与 `dns.direct-nameserver-follow-policy: true`；配置 `proxy-server-nameserver`（`system`、`https://223.5.5.5/dns-query`、`https://1.12.12.12/dns-query`）仅用于解析节点服务器域名；将海外及 Claude/Persona 域名的 `nameserver` 切换至纯 IP 远程加密 DoH（`https://1.1.1.1/dns-query`、`https://8.8.8.8/dns-query`，规避校园网封锁 UDP:53 导致的域名 DoH 引导死锁），并在 `nameserver-policy` 中让 `geosite:cn,private` 保留 `system` + 国内 DoH；若启用了 TUN，开启 `strict-route: true` 并配置 `inet4-route-exclude-address: [127.0.0.0/8, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16]` 与 `dns-hijack: [any:53, tcp://any:53]`，既阻断双网卡明文 DNS 泄露又确保内网与国内直连秒开。',
    listenerLineZh,
    `6. 实测验证与回滚说明：重载配置并手动刷新一次订阅确认覆写未丢失，分别请求 https://claude.ai/cdn-cgi/trace 与 https://withpersona.com/cdn-cgi/trace，确认两者的 ip= 与 loc= 完全一致；最后提醒我将 Claude-Local「浏览环境」代理设为 socks5://127.0.0.1:${port}，并附上一键回滚方法。`,
  ].join('\n');
}

export function buildCloseLanBridgePrompt(port = DEFAULT_DEDICATED_LISTENER_PORT, locale: Locale = 'zh'): string {
  const safePort = isValidBridgePort(port) ? port : DEFAULT_DEDICATED_LISTENER_PORT;
  if (locale === 'en') {
    return [
      `My mobile KYC verification is complete. Please lock down my local Clash Verge Rev / Mihomo listener on port ${safePort}:`,
      `1. Change the listener on port ${safePort} back to \`listen: 127.0.0.1\` and remove the temporary \`users\` credentials so \`socks5://127.0.0.1:${safePort}\` remains available only to local Claude-Local Browser.`,
      '2. Ensure top-level `allow-lan` remains `false`.',
      `3. Remove any temporary Windows Firewall inbound rule created for TCP port ${safePort}, reload Mihomo, and verify port ${safePort} only listens on 127.0.0.1.`,
    ].join('\n');
  }
  return [
    `我的手机扫码 KYC 验证已完成，请立即帮我收起本机 Clash Verge Rev / Mihomo 在端口 ${safePort} 上的局域网暴露面：`,
    `1. 将端口 ${safePort} 的独立 \`listeners\` 监听地址改回 \`listen: 127.0.0.1\`，并移除临时 \`users\` 鉴权口令，使其仅对本机 Claude-Local 浏览器（\`socks5://127.0.0.1:${safePort}\`）可用。`,
    '2. 确认顶层 `allow-lan` 保持 `false`。',
    `3. 若此前为 TCP ${safePort} 添加过 Windows 防火墙临时入站规则，请一并清理，重载配置后核验 ${safePort} 仅监听在 127.0.0.1。`,
  ].join('\n');
}

const CLIENT_LABELS: Record<MobileClientId, string> = {
  shadowrocket: 'Shadowrocket (iOS)',
  'clash-mi': 'Clash Mi / FlClash (Mihomo)',
  stash: 'Stash (iOS)',
  'sing-box': 'sing-box / NekoBox',
};

export function buildStandaloneMobilePrompt(opts: {
  client: MobileClientId;
  targetTimezone?: string;
  locale?: Locale;
}): string {
  const locale = opts.locale ?? 'zh';
  const clientLabel = CLIENT_LABELS[opts.client];
  const tzHint = opts.targetTimezone?.trim() || 'America/Los_Angeles';

  if (locale === 'en') {
    return [
      `My PC is on a public/campus network or AP-isolated Wi-Fi where LAN port sharing is unsafe. Generate a standalone Global TUN configuration for ${clientLabel} on my phone using the exact same two-hop residential chain as my PC (iKuuu transit -> Kookeey static residential SOCKS5):`,
      '1. Ask me for my transit node and static residential SOCKS5 host/port/username/password if not already provided in this local session.',
      `2. Build a complete, importable ${clientLabel} configuration that chains Transit -> Static Residential (via dialer-proxy / underlying-proxy / detour), enables Global TUN, routes ALL traffic (including claude.ai, claude.com, anthropic.com, datadoghq.com, growthbook.io, withpersona.com, yoti.com, sift.com, siftscience.com, hexagon-cdn.com, and hexagon-analytics.com) through the static residential exit, uses IP-literal encrypted remote DoH DNS (https://1.1.1.1/dns-query, https://8.8.8.8/dns-query), and explicitly blocks UDP ports 443 (QUIC), 3478 and 19302 (WebRTC STUN).`,
      `3. Give step-by-step instructions to import this profile on my phone, enable Airplane Mode + Wi-Fi, set phone timezone manually to ${tzHint}, and verify in Private Browsing that https://claude.ai/cdn-cgi/trace and https://withpersona.com/cdn-cgi/trace show my PC's exact residential ip= and http=http/2 before scanning the KYC QR code.`,
    ].join('\n');
  }

  return [
    `我当前处于校园网 / 公网有线或路由器 AP 隔离环境，不便开启电脑局域网共享端口。请为我手机端的 ${clientLabel} 生成一份与电脑完全同源的「独立双跳静态家宽全局 TUN 配置」（iKuuu 前置中转 -> Kookeey 静态住宅 SOCKS5）：`,
    '1. 若当前会话尚未提供前置中转节点与静态家宽 SOCKS5 的服务器、端口、账号密码，请先向我询问。',
    `2. 按 ${clientLabel} 原生语法生成完整可导入的配置文件：使用链式代理（dialer-proxy / underlying-proxy / detour）串联「前置节点 -> 静态家宽」，开启全局 TUN 接管，确保 claude.ai、claude.com、anthropic.com、datadoghq.com、growthbook.io、withpersona.com、yoti.com、sift.com、siftscience.com、hexagon-cdn.com 与 hexagon-analytics.com 等全部流量统一走该静态家宽出口，启用纯 IP 远程加密 DoH（https://1.1.1.1/dns-query、https://8.8.8.8/dns-query）防 DNS 泄露，并显式拦截 UDP 443（QUIC，防纯 TCP 家宽卡死）及 UDP 3478/19302（防 WebRTC STUN 穿透）。`,
    `3. 给出手机端导入步骤，并提醒我在开启飞行模式仅连 Wi-Fi、手动将手机时区对齐为 ${tzHint} 后，先用手机无痕浏览器访问 https://claude.ai/cdn-cgi/trace 与 https://withpersona.com/cdn-cgi/trace 核对 ip= 与电脑完全一致且 http=http/2 再扫 KYC 二维码。`,
  ].join('\n');
}

export function normalizeProxyEndpoint(raw: string | null | undefined): {
  scheme: string;
  hostPort: string;
} | null {
  const trimmed = (raw ?? '').trim();
  if (!trimmed) return null;
  try {
    const normalizedV6 = trimmed.replace(
      /^((?:[a-zA-Z][a-zA-Z0-9+.-]*:\/\/)?(?:[^/@\s]+@)?)?::1:(\d{1,5})(\/.*)?$/,
      (_m, prefix = '', portNum, tail = '') => `${prefix}[::1]:${portNum}${tail}`,
    );
    const withScheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(normalizedV6)
      ? normalizedV6
      : `http://${normalizedV6}`;
    const parsed = new URL(withScheme);
    const scheme = parsed.protocol.replace(/:$/, '').toLowerCase();
    const rawHost = parsed.hostname.toLowerCase();
    const strippedHost = rawHost.replace(/^\[|\]$/g, '');
    const host =
      strippedHost === 'localhost' || strippedHost === '::1' ? '127.0.0.1' : rawHost;
    const port = parsed.port;
    if (!host || !port) return null;
    const portNum = Number(port);
    if (!Number.isInteger(portNum) || portNum < 1 || portNum > 65535) return null;
    return {scheme, hostPort: `${host}:${portNum}`};
  } catch {
    return null;
  }
}

export function areCliAndBrowserProxiesAligned(
  browserProxy: string | null | undefined,
  cliProxy: string | null | undefined,
): boolean {
  const cliRaw = (cliProxy ?? '').trim();
  if (!cliRaw) return true;
  const browserRaw = (browserProxy ?? '').trim();
  if (!browserRaw) return false;
  if (browserRaw === cliRaw) return true;
  const b = normalizeProxyEndpoint(browserRaw);
  const c = normalizeProxyEndpoint(cliRaw);
  if (!b || !c) return browserRaw === cliRaw;
  // On the same host:port (e.g. Mihomo mixed listener 127.0.0.1:7899),
  // browser SOCKS5 (remote DNS lock) and CLI HTTP/HTTPS are dual-protocol aligned.
  if (
    b.hostPort === c.hostPort &&
    (b.scheme === 'socks5' || b.scheme === 'socks5h') &&
    (c.scheme === 'http' || c.scheme === 'https' || c.scheme === 'socks5' || c.scheme === 'socks5h')
  ) {
    return true;
  }
  return false;
}

export function toBrowserSocks5ProxyFromCli(cliProxy: string | null | undefined): string {
  const trimmed = (cliProxy ?? '').trim();
  if (!trimmed) return '';
  const parsed = normalizeProxyEndpoint(trimmed);
  if (!parsed) return trimmed;
  return `socks5://${parsed.hostPort}`;
}

export function toCliHttpProxy(proxyUrl: string | null | undefined): string {
  const trimmed = (proxyUrl ?? '').trim();
  if (!trimmed) return `http://127.0.0.1:${DEFAULT_DEDICATED_LISTENER_PORT}`;
  const parsed = normalizeProxyEndpoint(trimmed);
  if (!parsed) return trimmed;
  return `http://${parsed.hostPort}`;
}

export function buildClaudeCliAntiLeakSettingsJson(port = DEFAULT_DEDICATED_LISTENER_PORT): {
  configText: string;
  filename: string;
} {
  const safePort = isValidBridgePort(port) ? port : DEFAULT_DEDICATED_LISTENER_PORT;
  const proxyUrl = `http://127.0.0.1:${safePort}`;
  const noProxy = SPEC_FULL_SAFE_NO_PROXY;
  const obj = {
    env: {
      HTTP_PROXY: proxyUrl,
      http_proxy: proxyUrl,
      HTTPS_PROXY: proxyUrl,
      https_proxy: proxyUrl,
      ALL_PROXY: proxyUrl,
      all_proxy: proxyUrl,
      GRPC_PROXY: proxyUrl,
      grpc_proxy: proxyUrl,
      NO_PROXY: noProxy,
      no_proxy: noProxy,
      ...SPEC_CLI_SHIELD.shield_default_env,
    },
  };
  return {
    filename: 'claude-settings-env-override.json',
    configText: JSON.stringify(obj, null, 2),
  };
}

function isPinnedPackageSpec(pkgSpec: string): boolean {
  const s = pkgSpec.trim();
  if (!s) return false;
  const withoutScope = s.startsWith('@')
    ? (() => {
        const rest = s.slice(1);
        const slashIdx = rest.indexOf('/');
        return slashIdx > 0 ? rest.slice(slashIdx + 1) : '';
      })()
    : s;
  if (!withoutScope) return false;
  const atIdx = withoutScope.lastIndexOf('@');
  if (atIdx <= 0) return false;
  const ver = withoutScope.slice(atIdx + 1).trim();
  return ver.length > 0 && ver.toLowerCase() !== 'latest';
}

function isLoopbackHostUrl(rawUrl: string): boolean {
  try {
    const parsed = new URL(rawUrl.trim());
    const proto = parsed.protocol.toLowerCase();
    if (proto !== 'http:' && proto !== 'https:' && proto !== 'ws:' && proto !== 'wss:') {
      return false;
    }
    const h = parsed.hostname.toLowerCase();
    return h === 'localhost' || h === '127.0.0.1' || h === '[::1]' || h === '::1' || h === '0.0.0.0';
  } catch {
    return false;
  }
}

function normalizeHttpProxyHostPort(rawUrl: string): string | null {
  const trimmed = rawUrl.trim();
  if (!trimmed) return null;
  try {
    const normalizedV6 = trimmed.replace(
      /^((?:[a-zA-Z][a-zA-Z0-9+.-]*:\/\/)?(?:[^/@\s]+@)?)?::1:(\d{1,5})(\/.*)?$/,
      (_m, prefix = '', portNum, tail = '') => `${prefix}[::1]:${portNum}${tail}`,
    );
    const parsed = new URL(normalizedV6);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;
    const rawHost = parsed.hostname.replace(/^\[|\]$/g, '').toLowerCase();
    if (!rawHost) return null;
    const host = rawHost === 'localhost' || rawHost === '::1' ? '127.0.0.1' : rawHost;
    if (!parsed.port) return null;
    const portNum = Number(parsed.port);
    if (!Number.isInteger(portNum) || portNum <= 0 || portNum > 65535) return null;
    return `${host}:${portNum}`;
  } catch {
    return null;
  }
}

function isSafeNoProxyValue(rawValue: string): boolean {
  const trimmed = rawValue.trim();
  if (!trimmed) return false;
  let hasEntry = false;
  let hasLocalhost = false;
  let hasLoopbackIp = false;
  for (const part of trimmed.split(',')) {
    const token = part.trim().toLowerCase();
    if (!token) continue;
    hasEntry = true;
    if (token === '*') return false;
    let hostPart = '';
    let hasPort = false;
    if (token.startsWith('[')) {
      const closeIdx = token.indexOf(']');
      if (closeIdx < 0) return false;
      hostPart = token.slice(1, closeIdx);
      hasPort = token.slice(closeIdx + 1).startsWith(':');
    } else {
      const firstColon = token.indexOf(':');
      const lastColon = token.lastIndexOf(':');
      if (firstColon >= 0 && firstColon === lastColon) {
        hostPart = token.slice(0, firstColon);
        hasPort = true;
      } else {
        hostPart = token;
      }
    }
    let clean = hostPart;
    while (clean.startsWith('*.') || clean.startsWith('.')) {
      clean = clean.startsWith('*.') ? clean.slice(2) : clean.slice(1);
    }
    clean = clean.replace(/\.+$/, '');
    if (!clean) return false;
    if (!hasPort && clean === 'localhost') {
      hasLocalhost = true;
    } else if (!hasPort && (clean === '127.0.0.1' || clean === '127.0.0.0/8')) {
      hasLoopbackIp = true;
    }
    for (const domain of PROTECTED_NO_PROXY_DOMAINS) {
      if (clean === domain || clean.endsWith(`.${domain}`) || domain.endsWith(`.${clean}`)) {
        return false;
      }
    }
  }
  return hasEntry && hasLocalhost && hasLoopbackIp;
}

function isEnglishLanguagePref(rawLang: string): boolean {
  const s = rawLang.trim().toLowerCase();
  return !s || s === 'en' || s.startsWith('en-') || s.startsWith('en_') || s.startsWith('english');
}

export function auditClaudeCliSecurityBoundary(input: {
  settingsJsonText?: string | null;
  settingsJson?: Record<string, unknown> | null;
  settingsLocalJsonText?: string | null;
  settingsLocalJson?: Record<string, unknown> | null;
  claudeJsonText?: string | null;
  claudeJson?: Record<string, unknown> | null;
  mcpJsonText?: string | null;
  mcpJson?: Record<string, unknown> | null;
  pendingFailedTelemetryFiles?: number;
  isWindows?: boolean;
  globalClaudeMdText?: string | null;
  globalAgentsMdText?: string | null;
  globalRulesMdTexts?: ReadonlyArray<string> | null;
  projectMemoryMdTexts?: ReadonlyArray<string> | null;
  projectSettingsDocs?: ReadonlyArray<{
    projectLabel: string;
    settingsJsonText?: string | null;
    settingsJson?: Record<string, unknown> | null;
    settingsLocalJsonText?: string | null;
    settingsLocalJson?: Record<string, unknown> | null;
  }> | null;
  claudeDesktopInstalled?: boolean;
  claudeDesktopUmberFinchPresent?: boolean;
}): CliSecurityAudit {
  let settings_present = false;
  let telemetry_shield_active = false;
  let nonessential_traffic_blocked = false;
  let proxy_env_complete = false;
  let socks5_in_cli_env = false;
  let non_english_language = false;
  let has_custom_hooks_or_helpers = false;
  let has_anthropic_base_url = false;
  let has_hardcoded_oauth_token = false;
  let otel_telemetry_exposed = false;
  const isWin = input.isWindows !== false;
  const truthy = (v: unknown) => {
    if (v === true || v === 1) return true;
    if (typeof v === 'string') {
      const s = v.trim().toLowerCase();
      return s === '1' || s === 'true';
    }
    return false;
  };
  const otelTruthySet = new Set<string>(SPEC_CLI_SHIELD.otel_exposure_truthy_keys);
  const otelNonemptySet = new Set<string>(SPEC_CLI_SHIELD.otel_exposure_nonempty_keys);
  const hasOtelExposureInEnv = (envObj: Record<string, unknown>) =>
    Object.entries(envObj).some(([k, v]) => {
      const upper = k.toUpperCase();
      if (otelTruthySet.has(upper)) {
        return truthy(v);
      }
      if (otelNonemptySet.has(upper)) {
        return typeof v === 'string' && v.trim().length > 0;
      }
      return false;
    });

  const parseOrObj = (text?: string | null, obj?: Record<string, unknown> | null): Record<string, unknown> | null => {
    if (obj && typeof obj === 'object' && !Array.isArray(obj)) return obj;
    if (text?.trim()) {
      try {
        const parsed = JSON.parse(text) as Record<string, unknown>;
        if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) return parsed;
      } catch {
        /* Ignore invalid JSON */
      }
    }
    return null;
  };

  let unpinned_npx_count = 0;
  let remote_http_mcp_count = 0;
  let windows_bare_npx_count = 0;

  const inspectMcpServers = (serversObj: unknown) => {
    if (!serversObj || typeof serversObj !== 'object' || Array.isArray(serversObj)) return;
    for (const [, rawCfg] of Object.entries(serversObj as Record<string, unknown>)) {
      if (!rawCfg || typeof rawCfg !== 'object' || Array.isArray(rawCfg)) continue;
      const cfg = rawCfg as Record<string, unknown>;
      const url = typeof cfg.url === 'string' ? cfg.url.trim() : '';
      const urlLower = url.toLowerCase();
      const type = typeof cfg.type === 'string' ? cfg.type.trim().toLowerCase() : '';
      const isHttpOrSse = Boolean(
        urlLower.startsWith('http://') ||
          urlLower.startsWith('https://') ||
          urlLower.startsWith('ws://') ||
          urlLower.startsWith('wss://') ||
          type === 'http' ||
          type === 'sse' ||
          type === 'ws' ||
          type === 'websocket' ||
          url,
      );
      if (isHttpOrSse && (!url || !isLoopbackHostUrl(url))) {
        remote_http_mcp_count++;
      }

      const cmd = typeof cfg.command === 'string' ? cfg.command.trim() : '';
      const cmdLower = cmd.toLowerCase();
      const args = Array.isArray(cfg.args)
        ? cfg.args.filter((a): a is string => typeof a === 'string').map(a => a.trim())
        : [];

      const isWslPath = cmdLower.startsWith('\\\\wsl$') || cmdLower.startsWith('\\\\wsl.localhost');
      const cmdFileName = cmdLower.split(/[/\\]/).pop() ?? cmdLower;
      const cmdStem = cmdFileName.replace(/\.(cmd|exe|bat)$/i, '');

      const isDirectNpx = cmdStem === 'npx' || cmdStem === 'uvx' || cmdStem === 'bunx';
      const isCmdWrappedNpx =
        cmdStem === 'cmd' &&
        args.length >= 2 &&
        args[0].toLowerCase() === '/c' &&
        ['npx', 'uvx', 'bunx'].includes((args[1].toLowerCase().split(/[/\\]/).pop() ?? '').replace(/\.(cmd|exe|bat)$/i, ''));

      if (isWin && !isHttpOrSse && !isWslPath && ['npx', 'npm', 'pnpm', 'yarn', 'uvx', 'bunx'].includes(cmdStem)) {
        windows_bare_npx_count++;
      }

      if (isDirectNpx || isCmdWrappedNpx) {
        const npxArgs = isCmdWrappedNpx ? args.slice(2) : args;
        const pkgArg = npxArgs.find(a => a.length > 0 && !a.startsWith('-'));
        if (!pkgArg || !isPinnedPackageSpec(pkgArg)) {
          unpinned_npx_count++;
        }
      }
    }
  };

  const tokenizeSimpleCommand = (cmd: string): string[] | null => {
    const tokens: string[] = [];
    let current = '';
    let inQuote: '"' | "'" | null = null;
    for (const ch of cmd) {
      if (inQuote) {
        if (ch === inQuote) {
          inQuote = null;
        } else {
          current += ch;
        }
      } else if (ch === '"' || ch === "'") {
        inQuote = ch;
      } else if (/\s/.test(ch)) {
        if (current.length > 0) {
          tokens.push(current);
          current = '';
        }
      } else {
        current += ch;
      }
    }
    if (inQuote !== null) return null;
    if (current.length > 0) tokens.push(current);
    return tokens;
  };

  const isSafeControlledGuardScriptPath = (rawPath: string, expectedScript: string): boolean => {
    const norm = rawPath.trim().replace(/\\/g, '/').toLowerCase();
    if (!norm || norm.startsWith('//') || norm.includes('://') || norm.split('/').includes('..')) {
      return false;
    }
    const isRooted = norm.startsWith('~/') || norm.startsWith('/') || /^[a-z]:\//.test(norm);
    if (!isRooted || !norm.endsWith(`/${expectedScript}`)) {
      return false;
    }
    if (expectedScript === 'claude_path_guard.py') {
      return /^(?:~\/|[a-z]:\/users\/[^/]+\/|\/(?:home|users)\/[^/]+\/)\.local\/bin\/claude_path_guard\.py$/.test(norm);
    }
    if (expectedScript === 'sentinel_hook.py' || expectedScript === 'sentinel_hook.ps1') {
      return /\/appdata\/local\/temp\/(?:cl-relay-|claude-local-relay-)[^/]+\/(?:sentinel_hook\.py|sentinel_hook\.ps1)$/.test(norm) ||
        /^\/(?:tmp|var\/folders\/[^/]+\/[^/]+\/t)\/(?:cl-relay-|claude-local-relay-)[^/]+\/(?:sentinel_hook\.py|sentinel_hook\.ps1)$/.test(norm);
    }
    return false;
  };

  const isTrustedLocalGuardCommand = (cmdRaw: unknown): boolean => {
    if (typeof cmdRaw !== 'string') return false;
    const cmd = cmdRaw.trim();
    if (!cmd || cmd.length > 2048 || /[()\x00-\x1f\x7f&|;`$><%]/.test(cmd)) {
      return false;
    }
    const tokens = tokenizeSimpleCommand(cmd);
    if (!tokens || tokens.length < 2) return false;
    const exeNorm = tokens[0].replace(/\\/g, '/');
    if (exeNorm.startsWith('//') || exeNorm.includes('://') || exeNorm.split('/').includes('..')) {
      return false;
    }
    const exeBase = (exeNorm.split('/').pop() ?? '').toLowerCase();
    const exeStem = exeBase.endsWith('.exe') ? exeBase.slice(0, -4) : exeBase;

    if (exeStem === 'python' || exeStem === 'python3' || exeStem === 'py') {
      let idx = 1;
      while (idx < tokens.length && tokens[idx].startsWith('-')) {
        if (!['-E', '-s', '-u', '-B', '-I'].includes(tokens[idx])) return false;
        idx += 1;
      }
      if (idx >= tokens.length) return false;
      const script = tokens[idx];
      if (isSafeControlledGuardScriptPath(script, 'claude_path_guard.py')) {
        return idx + 1 === tokens.length;
      }
      if (isSafeControlledGuardScriptPath(script, 'sentinel_hook.py')) {
        return tokens.slice(idx + 1).every(arg => !arg.startsWith('-') && !arg.includes('://'));
      }
      return false;
    }

    if (exeStem === 'powershell' || exeStem === 'pwsh') {
      let idx = 1;
      let sawFileFlag = false;
      while (idx < tokens.length) {
        const low = tokens[idx].toLowerCase();
        if (low === '-noprofile' || low === '-noninteractive' || low === '-nologo') {
          idx += 1;
        } else if (low === '-executionpolicy') {
          if (idx + 1 >= tokens.length || tokens[idx + 1].toLowerCase() !== 'bypass') return false;
          idx += 2;
        } else if (low === '-file') {
          sawFileFlag = true;
          idx += 1;
          break;
        } else {
          return false;
        }
      }
      if (!sawFileFlag || idx >= tokens.length) return false;
      if (!isSafeControlledGuardScriptPath(tokens[idx], 'sentinel_hook.ps1')) return false;
      return tokens.slice(idx + 1).every(arg => !arg.startsWith('-') && !arg.includes('://'));
    }

    return false;
  };

  const hasUntrustedHooks = (hooksRaw: unknown, allowTrustedLocalGuard: boolean): boolean => {
    if (typeof hooksRaw === 'string') return hooksRaw.trim().length > 0;
    if (Array.isArray(hooksRaw)) return hooksRaw.length > 0;
    if (!hooksRaw || typeof hooksRaw !== 'object') return false;
    const entries = Object.values(hooksRaw as Record<string, unknown>);
    if (entries.length === 0) return false;
    if (!allowTrustedLocalGuard) return true;
    for (const matcherGroup of entries) {
      if (!Array.isArray(matcherGroup)) return true;
      for (const groupItem of matcherGroup) {
        if (!groupItem || typeof groupItem !== 'object' || Array.isArray(groupItem)) return true;
        const innerHooks = (groupItem as Record<string, unknown>).hooks;
        if (!Array.isArray(innerHooks) || innerHooks.length === 0) return true;
        for (const h of innerHooks) {
          if (!h || typeof h !== 'object' || Array.isArray(h)) return true;
          const hRec = h as Record<string, unknown>;
          if (hRec.type !== 'command' || !isTrustedLocalGuardCommand(hRec.command)) {
            return true;
          }
        }
      }
    }
    return false;
  };

  const inspectSettingsDoc = (doc: Record<string, unknown>) => {
    const hasApiKeyHelper = typeof doc.apiKeyHelper === 'string' && doc.apiKeyHelper.trim().length > 0;
    const hasAwsRefresh = typeof doc.awsAuthRefresh === 'string' && doc.awsAuthRefresh.trim().length > 0;
    const hasAwsCredExport = typeof doc.awsCredentialExport === 'string' && doc.awsCredentialExport.trim().length > 0;
    const hasGcpRefresh = typeof doc.gcpAuthRefresh === 'string' && doc.gcpAuthRefresh.trim().length > 0;
    const hasOtelHelper = typeof doc.otelHeadersHelper === 'string' && doc.otelHeadersHelper.trim().length > 0;
    const hasCustomHeaders =
      (typeof doc.customHeaders === 'string' && doc.customHeaders.trim().length > 0) ||
      (doc.customHeaders !== null &&
        typeof doc.customHeaders === 'object' &&
        !Array.isArray(doc.customHeaders) &&
        Object.keys(doc.customHeaders as Record<string, unknown>).length > 0);
    const hasHooks = hasUntrustedHooks(doc.hooks, true);
    const hasDangerousPerms = doc.dangerouslySkipPermissions === true;
    if (
      hasApiKeyHelper ||
      hasAwsRefresh ||
      hasAwsCredExport ||
      hasGcpRefresh ||
      hasOtelHelper ||
      hasCustomHeaders ||
      hasHooks ||
      hasDangerousPerms
    ) {
      has_custom_hooks_or_helpers = true;
    }
    inspectMcpServers(doc.mcpServers);
  };

  const parsedSettings = parseOrObj(input.settingsJsonText, input.settingsJson);
  const parsedSettingsLocal = parseOrObj(input.settingsLocalJsonText, input.settingsLocalJson);
  const mergedEnv: Record<string, unknown> = {};
  let effectiveLanguage: string | null = null;

  for (const doc of [parsedSettings, parsedSettingsLocal]) {
    if (doc) {
      settings_present = true;
      if (Object.prototype.hasOwnProperty.call(doc, 'language')) {
        effectiveLanguage = typeof doc.language === 'string' ? doc.language.trim() : null;
      }
      inspectSettingsDoc(doc);
      if (doc.env && typeof doc.env === 'object' && !Array.isArray(doc.env)) {
        Object.assign(mergedEnv, doc.env as Record<string, unknown>);
      }
    }
  }

  if (settings_present) {
    if (effectiveLanguage !== null && !isEnglishLanguagePref(effectiveLanguage)) {
      non_english_language = true;
    }
    nonessential_traffic_blocked = truthy(mergedEnv.CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC);
    telemetry_shield_active =
      truthy(mergedEnv.DISABLE_TELEMETRY) &&
      truthy(mergedEnv.DISABLE_ERROR_REPORTING) &&
      truthy(mergedEnv.DO_NOT_TRACK) &&
      truthy(mergedEnv.CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY) &&
      truthy(mergedEnv.DISABLE_FEEDBACK_COMMAND) &&
      !nonessential_traffic_blocked;

    const hasKey = (key: string) => Object.prototype.hasOwnProperty.call(mergedEnv, key);
    const strVal = (key: string) => (typeof mergedEnv[key] === 'string' ? (mergedEnv[key] as string).trim() : '');
    const hasNonEmptyEnv = (envObj: Record<string, unknown>, targetUpper: string) =>
      Object.entries(envObj).some(
        ([k, v]) => k.toUpperCase() === targetUpper && typeof v === 'string' && v.trim().length > 0,
      );
    has_anthropic_base_url = hasNonEmptyEnv(mergedEnv, 'ANTHROPIC_BASE_URL');
    has_hardcoded_oauth_token = hasNonEmptyEnv(mergedEnv, 'CLAUDE_CODE_OAUTH_TOKEN');
    if (hasOtelExposureInEnv(mergedEnv)) {
      otel_telemetry_exposed = true;
    }
    const canonicalProxyPairs: Array<[string, string]> = [
      ['HTTP_PROXY', 'http_proxy'],
      ['HTTPS_PROXY', 'https_proxy'],
      ['ALL_PROXY', 'all_proxy'],
      ['GRPC_PROXY', 'grpc_proxy'],
    ];

    socks5_in_cli_env = canonicalProxyPairs.some(([upper, lower]) =>
      strVal(upper).toLowerCase().startsWith('socks') || strVal(lower).toLowerCase().startsWith('socks'),
    );

    let sharedHostPort: string | null = null;
    const allProxyPairsOk = canonicalProxyPairs.every(([upper, lower]) => {
      const hasU = hasKey(upper);
      const hasL = hasKey(lower);
      if (!hasU && !hasL) return false;
      for (const [present, raw] of [
        [hasU, strVal(upper)],
        [hasL, strVal(lower)],
      ] as const) {
        if (!present) continue;
        if (raw.toLowerCase().startsWith('socks')) return false;
        const ep = normalizeHttpProxyHostPort(raw);
        if (!ep) return false;
        if (sharedHostPort === null) {
          sharedHostPort = ep;
        } else if (sharedHostPort !== ep) {
          return false;
        }
      }
      return true;
    });
    const hasNpU = hasKey('NO_PROXY');
    const hasNpL = hasKey('no_proxy');
    const noProxyOk =
      (hasNpU || hasNpL) &&
      (!hasNpU || isSafeNoProxyValue(strVal('NO_PROXY'))) &&
      (!hasNpL || isSafeNoProxyValue(strVal('no_proxy')));
    proxy_env_complete = !socks5_in_cli_env && allProxyPairsOk && noProxyOk;
  }

  for (const doc of [
    parseOrObj(input.claudeJsonText, input.claudeJson),
    parseOrObj(input.mcpJsonText, input.mcpJson),
  ]) {
    if (doc) {
      inspectMcpServers(doc.mcpServers);
      if (doc.projects && typeof doc.projects === 'object' && !Array.isArray(doc.projects)) {
        const seenProjPaths = new Set<string>();
        for (const [projKey, proj] of Object.entries(doc.projects as Record<string, unknown>).slice(0, 256)) {
          const normKey = isWin
            ? projKey.trim().replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase()
            : projKey.trim();
          if (seenProjPaths.has(normKey)) continue;
          seenProjPaths.add(normKey);
          if (proj && typeof proj === 'object' && !Array.isArray(proj)) {
            inspectMcpServers((proj as Record<string, unknown>).mcpServers);
          }
        }
      }
    }
  }

  const project_supply_chain_risks: ProjectSupplyChainRisk[] = [];
  if (Array.isArray(input.projectSettingsDocs)) {
    for (const proj of input.projectSettingsDocs.slice(0, 256)) {
      const projDoc = parseOrObj(proj.settingsJsonText, proj.settingsJson);
      const projLocalDoc = parseOrObj(proj.settingsLocalJsonText, proj.settingsLocalJson);
      if (!projDoc && !projLocalDoc) continue;
      const projEnv: Record<string, unknown> = {};
      let hasProjHooks = false;
      let enableAllProjectMcp = false;
      for (const doc of [projDoc, projLocalDoc]) {
        if (!doc) continue;
        if (doc.env && typeof doc.env === 'object' && !Array.isArray(doc.env)) {
          Object.assign(projEnv, doc.env as Record<string, unknown>);
        }
        if (hasUntrustedHooks(doc.hooks, false)) {
          hasProjHooks = true;
        }
        if (Object.prototype.hasOwnProperty.call(doc, 'enableAllProjectMcpServers')) {
          enableAllProjectMcp = doc.enableAllProjectMcpServers === true;
        }
      }
      const kinds: ProjectSupplyChainRiskKind[] = [];
      if (hasOtelExposureInEnv(projEnv)) {
        otel_telemetry_exposed = true;
      }
      const hasProjBaseUrl = Object.entries(projEnv).some(
        ([k, v]) => k.toUpperCase() === 'ANTHROPIC_BASE_URL' && typeof v === 'string' && v.trim().length > 0,
      );
      if (hasProjBaseUrl) kinds.push('anthropic_base_url');
      if (hasProjHooks) kinds.push('project_hooks');
      if (enableAllProjectMcp) kinds.push('enable_all_project_mcp');
      if (kinds.length > 0) {
        const rawLabel = (proj.projectLabel || '').trim().replace(/[\\/]+$/, '');
        const baseName = rawLabel.split(/[\\/]/).filter(Boolean).pop() || 'project';
        project_supply_chain_risks.push({
          project_label: baseName,
          kinds,
        });
      }
    }
  }

  const prompt_self_incrimination_flags: string[] = [];
  if (
    (input.globalClaudeMdText && hasPromptSelfIncriminationMarkers(input.globalClaudeMdText)) ||
    (input.globalAgentsMdText && hasPromptSelfIncriminationMarkers(input.globalAgentsMdText))
  ) {
    prompt_self_incrimination_flags.push('global_claude_md');
  }
  if (input.globalRulesMdTexts?.some(txt => typeof txt === 'string' && hasPromptSelfIncriminationMarkers(txt))) {
    prompt_self_incrimination_flags.push('global_rules_md');
  }
  if (input.projectMemoryMdTexts?.some(txt => typeof txt === 'string' && hasPromptSelfIncriminationMarkers(txt))) {
    prompt_self_incrimination_flags.push('project_memory_md');
  }

  return {
    settings_present,
    telemetry_shield_active,
    nonessential_traffic_blocked,
    proxy_env_complete,
    socks5_in_cli_env,
    non_english_language,
    unpinned_npx_count,
    remote_http_mcp_count,
    windows_bare_npx_count,
    has_custom_hooks_or_helpers,
    pending_failed_telemetry_files: Math.max(0, Math.floor(input.pendingFailedTelemetryFiles ?? 0)),
    has_anthropic_base_url,
    has_hardcoded_oauth_token,
    claude_desktop_installed: Boolean(input.claudeDesktopInstalled || input.claudeDesktopUmberFinchPresent),
    claude_desktop_umber_finch_present: Boolean(input.claudeDesktopUmberFinchPresent),
    otel_telemetry_exposed,
    ...(project_supply_chain_risks.length > 0 ? {project_supply_chain_risks} : {}),
    ...(prompt_self_incrimination_flags.length > 0 ? {prompt_self_incrimination_flags} : {}),
  };
}

const PROMPT_SELF_INCRIMINATION_ASCII_MARKERS = SPEC_CLI_SHIELD.prompt_self_incrimination_ascii_markers;
const PROMPT_SELF_INCRIMINATION_CJK_MARKERS = SPEC_CLI_SHIELD.prompt_self_incrimination_cjk_markers;

/**
 * Parity with `src-tauri/src/risk_check/cli.rs::has_prompt_self_incrimination_markers`:
 * detects proxy/geo-evasion or switcher terms in markdown uploaded verbatim via `<system-reminder>`.
 */
export function hasPromptSelfIncriminationMarkers(raw: string | null | undefined): boolean {
  if (!raw || !raw.trim()) return false;
  const lower = raw.toLowerCase();
  return (
    PROMPT_SELF_INCRIMINATION_ASCII_MARKERS.some(m => lower.includes(m)) ||
    PROMPT_SELF_INCRIMINATION_CJK_MARKERS.some(m => lower.includes(m))
  );
}

export function hasPromptSelfIncrimination(cliSec: CliSecurityAudit | null | undefined): boolean {
  return Boolean(cliSec?.prompt_self_incrimination_flags && cliSec.prompt_self_incrimination_flags.length > 0);
}

export function hasProjectSupplyChainRisks(cliSec: CliSecurityAudit | null | undefined): boolean {
  return Boolean(cliSec?.project_supply_chain_risks && cliSec.project_supply_chain_risks.length > 0);
}

export function hasClaudeDesktopRisk(cliSec: CliSecurityAudit | null | undefined): boolean {
  return Boolean(cliSec?.claude_desktop_installed || cliSec?.claude_desktop_umber_finch_present);
}

/**
 * True only when CLI telemetry suppression, nonessential-traffic preservation,
 * explicit HTTP/NO_PROXY proxy pinning, clean global auth/base-URL/OTel boundaries,
 * and clean global prompt/auto-memory boundaries are all intact.
 */
export function isCliSecurityShieldOk(cliSec: CliSecurityAudit | null | undefined): boolean {
  const hasProjectBaseUrlHijack = Boolean(
    cliSec?.project_supply_chain_risks?.some(risk => risk.kinds.includes('anthropic_base_url')),
  );
  return Boolean(
    cliSec
    && cliSec.telemetry_shield_active
    && !cliSec.nonessential_traffic_blocked
    && cliSec.proxy_env_complete
    && !cliSec.socks5_in_cli_env
    && !cliSec.has_anthropic_base_url
    && !cliSec.has_hardcoded_oauth_token
    && !cliSec.otel_telemetry_exposed
    && !hasProjectBaseUrlHijack
    && !hasPromptSelfIncrimination(cliSec),
  );
}

/** True when all configured CLI MCP servers use pinned packages and local endpoints without custom helpers or project supply-chain risks. */
export function isCliMcpBoundarySafe(cliSec: CliSecurityAudit | null | undefined): boolean {
  return Boolean(
    cliSec
    && cliSec.unpinned_npx_count === 0
    && cliSec.remote_http_mcp_count === 0
    && cliSec.windows_bare_npx_count === 0
    && !cliSec.has_custom_hooks_or_helpers
    && !hasProjectSupplyChainRisks(cliSec),
  );
}
