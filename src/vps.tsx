/**
 * [INPUT]: Claude 四个固定服务域名、用户触发的原生只读诊断、发行者固定的 iKuuu/Kookeey 推广链接、AI 配置提示词、多端口 Clash YAML 生成器（buildMultiPortClashYaml）、隐私遮罩偏好、Pika 图标、env-pages.css 与双语文案。
 * [OUTPUT]: 定高占位防跳动的顶部内联复制状态胶囊、四栏链式拓扑发丝遥测条、三列紧凑代理配置卡（徽章 + 角色标签 + 步骤脚注与单复制按钮）、带独立分组标头的只读多端口 Clash 配置生成入口及 Portaled `AppDialog` 弹窗（2-12 端口、起始端口、代理组名、`listeners[].rule` + `sub-rules:` + TUN `REJECT-DROP` fail-closed 开关、支持合并导入绑定浏览器/未绑定 SmartRelay `slotProxies`/养号卡回环端口的 `collectImportedLocalPorts` 与纯复制 YAML）、支持隐私遮罩与实际探测通道（CLI/浏览器/系统/直连）展示的 2×2 边线四域名连通性矩阵及由 `risk-clash-template.ts` 单一真源派生的双语 AI 配置提示词。
 * [POS]: 固定链接随软件分享，不接受本机自定义覆盖或外部自动导航；仅在点击检测后发起连通性探测；多端口生成器仅只读复制 YAML，不写入任何磁盘配置。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {Button, Checkbox, Input, Select} from 'cromma-ui';
import {Refresh, CheckTickCircle, Share01, Server, Settings01, Globe, ShieldCheck} from 'cromma-ui/pika';
import {useEffect, useRef, useState} from 'react';
import {invokeCommand, safeIgnoreIpc} from './ipc/client';
import {AppDialog} from './dialog';
import {useI18n, tNativeError, type I18nKeyNoParams, type Locale} from './i18n';
import {maskIpAddress, normalizeProxyEndpoint} from './risk-model';
import {
  ANTHROPIC_CORE_DOMAINS,
  ANTHROPIC_OFFICIAL_IPV4_CIDRS,
  ANTHROPIC_PUSH_EXACT_DOMAINS,
  ANTHROPIC_SERVICE_DOMAINS,
  buildMultiPortClashYaml,
  DEFAULT_DEDICATED_LISTENER_PORT,
  DESKTOP_SUPPORT_DOMAINS,
  isValidBridgePort,
} from './risk-clash-template';
import type {IdentityState} from './identity-model';
import {getSmartRelayConfig, type SmartRelayConfig} from './smart-relay-model';
import type {WarmingCard} from './warming-model';
import {usePreferences} from './settings-model';
import './env-pages.css';

export type DomainDiagnosis = {
  domain: string;
  ok: boolean;
  status_code: number | null;
  latency_ms: number | null;
  ip: string | null;
  message: string;
  proxy_source?: 'cli' | 'browser' | 'system' | 'direct' | string | null;
  proxy_endpoint?: string | null;
};

export function formatDiagnosticEndpoint(endpoint: string | null | undefined, privacyMask: boolean): string {
  const trimmed = endpoint?.trim();
  if (!trimmed) return '';
  if (!privacyMask) return trimmed;
  const bracketed = trimmed.match(/^\[([^\]]+)\]:(\d+)$/);
  if (bracketed) return `[${maskIpAddress(bracketed[1], true)}]:${bracketed[2]}`;
  const colonIdx = trimmed.lastIndexOf(':');
  if (colonIdx > 0 && /^\d+$/.test(trimmed.slice(colonIdx + 1))) {
    const host = trimmed.slice(0, colonIdx);
    const port = trimmed.slice(colonIdx + 1);
    return `${maskIpAddress(host, true)}:${port}`;
  }
  return maskIpAddress(trimmed, true);
}

export function formatDiagnosticPeer(
  item: Pick<DomainDiagnosis, 'ip' | 'proxy_endpoint'>,
  privacyMask: boolean,
): string {
  const ip = item.ip?.trim();
  if (!ip) return '';
  const endpoint = item.proxy_endpoint?.trim();
  if (endpoint) {
    const isLoopbackPeer = ip === '127.0.0.1' || ip === '::1';
    const endpointMatchesLoopback =
      endpoint.startsWith('127.0.0.1:')
      || endpoint.toLowerCase().startsWith('localhost:')
      || endpoint.startsWith('[::1]:');
    if (isLoopbackPeer && endpointMatchesLoopback) {
      return formatDiagnosticEndpoint(endpoint, privacyMask);
    }
  }
  return maskIpAddress(ip, privacyMask);
}

// Publisher-approved public referral links are bundled with every build, not user preferences.
export const IKUUU_REFERRAL_URL = 'https://ikuuu.top/auth/register?code=j6Vd';
export const KOOKEEY_REFERRAL_URL = 'https://www.kookeey.com/?aff=14151075';

const claudeDomains = ['claude.ai', 'api.anthropic.com', 'platform.claude.com', 'downloads.claude.ai'] as const;

const domainRoleKeys: Record<(typeof claudeDomains)[number], I18nKeyNoParams> = {
  'claude.ai': 'network.role_claude_ai',
  'api.anthropic.com': 'network.role_api',
  'platform.claude.com': 'network.role_platform',
  'downloads.claude.ai': 'network.role_downloads',
};

function formatAiPromptRoutingDomains(sep: string): string {
  return [
    ...ANTHROPIC_CORE_DOMAINS,
    ...ANTHROPIC_SERVICE_DOMAINS,
    'DOMAIN-KEYWORD:datadoghq',
    ...ANTHROPIC_PUSH_EXACT_DOMAINS.map(domain => `DOMAIN:${domain}`),
    ...DESKTOP_SUPPORT_DOMAINS,
  ].join(sep);
}

export function buildAiProxyPrompt(locale: Locale = 'zh'): string {
  const domainsEn = formatAiPromptRoutingDomains(', ');
  const domainsZh = formatAiPromptRoutingDomains('、');
  const cidrsEn = ANTHROPIC_OFFICIAL_IPV4_CIDRS.join(', ');
  const cidrsZh = ANTHROPIC_OFFICIAL_IPV4_CIDRS.join('、');
  return (locale === 'en' ? [
    'I have an iKuuu subscription and a Kookeey US static residential SOCKS5 proxy. Help configure Clash Verge Rev with a two-hop proxy chain and anti-leak hardening for Claude-Local, Claude Code and Claude websites.',
    'Route: iKuuu transit node (prefer a stable fallback group or conservative url-test with lazy: true and >=300s interval plus TCP keep-alive to avoid mid-stream SSE drops) → Kookeey static residential SOCKS5 exit (TCP-only, udp: false). Ask me for any missing proxy parameters first, and use dialer-proxy or a compatible method supported by the installed version.',
    'Inspect and back up the current configuration first. Write changes into the persistent Global Extend Config (Merge.yaml) or Extend Script so subscription refreshes never overwrite them, preserve other subscriptions and routing rules, and synchronize tun.strict-route (true) in both config.yaml and Merge.yaml.',
    `Route Claude AND KYC/anti-fraud domains (${domainsEn}), official Anthropic IPv4 CIDRs (${cidrsEn} placed after domain rules with no-resolve; exclude shared GCP 34.8.0.0/16), plus remote DoH IPs (1.1.1.1/32, 1.0.0.1/32, 8.8.8.8/32, 8.8.4.4/32 with no-resolve) at highest priority through the exact same static residential exit, block 198.18.0.0/15 Fake-IP leaks, and keep localhost, 127.0.0.1, ::1 callbacks and private LAN CIDRs (127.0.0.0/8, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16) direct.`,
    'Harden DNS, IPv6, WebRTC & QUIC: disable IPv6 (ipv6: false and dns.ipv6: false to prevent dual-stack bypass on IPv4-only residential exits); enable sniffer (parse-pure-ip), dns.respect-rules, dns.direct-nameserver-follow-policy, proxy-server-nameserver, and IP-literal encrypted remote DoH (https://1.1.1.1/dns-query, https://8.8.8.8/dns-query) routed via the static residential exit while keeping geosite:cn,private on domestic DoH/system; enable tun.strict-route with private LAN route exclusions; and reject UDP 443 (QUIC) plus UDP 3478/19302/5349 and stun (WebRTC STUN/TURN).',
    'Add a dedicated local TCP-only 127.0.0.1:7899 listener (type: mixed, listen: 127.0.0.1, udp: false, allow-lan: false) bound to the static residential exit so Claude-Local Browser (socks5://127.0.0.1:7899) locks remote DNS and blocks non-proxied UDP.',
    'Reload the running core and refresh the subscription once to verify persistence, then verify that https://claude.ai/cdn-cgi/trace, https://withpersona.com/cdn-cgi/trace and https://1.1.1.1/cdn-cgi/trace return the exact same exit IP and country (with http=http/2). Report what remains unverified and provide troubleshooting and one-step rollback steps.',
    'If local tools are available, complete the setup and briefly report the result; otherwise provide only the necessary steps.',
  ] : [
    '我已准备 iKuuu 订阅和 Kookeey 美国静态住宅 SOCKS5。请用 Clash Verge Rev 为 Claude-Local、Claude Code 和 Claude 网页配置双跳链式代理与防关联防漏环境。',
    '目标链路：iKuuu 前置节点（优选稳定容灾 fallback 组或保守测速 url-test［lazy: true、interval>=300s］并启用 TCP keep-alive，避免长 SSE 响应中途切线断流）→ Kookeey 静态住宅 SOCKS5 出口（纯 TCP，显式设置 udp: false）；缺少节点参数时先向我确认，并按已安装版本使用 dialer-proxy 或兼容方式建立链路。',
    '先检查并备份现有配置，将改动写入持久化全局扩展覆写（Merge.yaml）或扩展脚本（刷新订阅不丢失），保留其他订阅和分流规则，并在 config.yaml 与 Merge.yaml 中同步开启 tun.strict-route（防止主配置覆盖导致 TUN 严格路由失效）。',
    `将 Claude 及 KYC/风控关联域名（${domainsZh}）、Anthropic 官方 IPv4 网段（${cidrsZh}，置于域名规则后并带 no-resolve，排除 Google Cloud 共享段 34.8.0.0/16）及远程 DoH 地址（1.1.1.1/32、1.0.0.1/32、8.8.8.8/32、8.8.4.4/32，no-resolve）最高优先级统一指向同一静态住宅出口，拦截 198.18.0.0/15 防 Fake-IP 漏出，并确保 localhost、127.0.0.1、::1 本地回调与私有内网网段（127.0.0.0/8、10.0.0.0/8、172.16.0.0/12、192.168.0.0/16）保持直连。`,
    '防 DNS/IPv6/WebRTC 泄露与 QUIC 加固：显式关闭 IPv6（ipv6: false 与 dns.ipv6: false，防纯 IPv4 静态家宽下双栈 IPv6 旁路抢答），开启 sniffer（parse-pure-ip）、dns.respect-rules、dns.direct-nameserver-follow-policy 与 proxy-server-nameserver，海外域名使用经该静态家宽出口的纯 IP 加密远程 DoH（https://1.1.1.1/dns-query、https://8.8.8.8/dns-query）且 geosite:cn,private 走国内 DoH/system；开启 tun.strict-route 并排除私有内网路由，阻断 UDP 443（QUIC）与 UDP 3478/19302/5349 及 stun（WebRTC STUN/TURN 穿透）。',
    '配置绑定该静态家宽的本地纯 TCP 独立监听端口 127.0.0.1:7899（type: mixed、listen: 127.0.0.1、udp: false，保持顶层 allow-lan 关闭），供 Claude-Local 浏览环境（socks5://127.0.0.1:7899）锁死远程 DNS 并物理切断 UDP。',
    '重载运行内核并刷新一次订阅确认配置持久生效，实测验证 https://claude.ai/cdn-cgi/trace、https://withpersona.com/cdn-cgi/trace 与 https://1.1.1.1/cdn-cgi/trace 的出口 IP 和国家完全一致（http=http/2）；说明未验证项，并提供排障与一键回滚方法。',
    '能在本机操作时完成配置并简要说明结果，否则给出最少必要步骤。',
  ]).join('\n');
}

export function collectImportedLocalPorts(
  identities: Pick<IdentityState, 'records' | 'browser' | 'slot_browser_proxies' | 'warming_cards'>,
  relayConfig: Pick<SmartRelayConfig, 'slotProxies'> | null | undefined,
  privacyMask: boolean,
): Array<{port: string; note: string}> {
  const ports = new Map<number, Set<string>>();
  function add(port: number | undefined, note: string) {
    if (port === undefined || !isValidBridgePort(port)) return;
    const notes = ports.get(port) ?? new Set<string>();
    if (note.trim()) notes.add(note.trim());
    ports.set(port, notes);
  }
  function addProxy(raw: string | null | undefined, note: string) {
    const route = normalizeProxyEndpoint(raw);
    const port = route?.hostPort.match(/^127\.0\.0\.1:(\d+)$/)?.[1];
    add(port ? Number(port) : undefined, note);
  }
  const boundIds = new Set(identities.browser?.bound_ids ?? []);
  for (const record of identities.records) {
    const note = privacyMask ? '' : record.name;
    if (boundIds.has(record.id)) {
      addProxy(identities.slot_browser_proxies?.[record.id]?.proxy, note);
    }
    addProxy(relayConfig?.slotProxies?.[record.id], note);
  }
  for (const card of (identities.warming_cards ?? []) as Array<WarmingCard & {proxy_local_port?: number}>) {
    add(card.proxy_local_port, privacyMask ? '' : (card.note || card.name));
  }
  return [...ports].sort(([a], [b]) => a - b).map(([port, notes]) => ({
    port: String(port),
    note: [...notes].join(' / ').slice(0, 96),
  }));
}

export function VpsPanel() {
  const {t, locale} = useI18n();
  const {privacyMask} = usePreferences();
  const [copiedId, setCopiedId] = useState('');
  const [copyingId, setCopyingId] = useState('');
  const [copyError, setCopyError] = useState(false);
  const copyTimer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(copyTimer.current), []);

  // 原有 Claude 四域名连通性诊断状态
  const [diagnosing, setDiagnosing] = useState(false);
  const [diagnostics, setDiagnostics] = useState<DomainDiagnosis[] | null>(null);
  const [diagnosticsError, setDiagnosticsError] = useState('');
  const results = claudeDomains.map(domain => diagnostics?.find(item => item.domain === domain));
  const passed = results.filter(item => item?.ok).length;
  const phase = diagnosing ? 'checking' : diagnosticsError ? 'failed' : diagnostics ? (passed === claudeDomains.length ? 'passed' : 'failed') : 'idle';
  const statusText = phase === 'checking' ? '检测中' : phase === 'passed' ? '检测成功' : phase === 'failed' ? '检测失败' : '待检测';
  const diagnosticRouteItem = diagnostics?.find(item => item.proxy_source || item.proxy_endpoint);
  const maskedRouteEndpoint = formatDiagnosticEndpoint(diagnosticRouteItem?.proxy_endpoint, privacyMask);
  const routeLabel = diagnosticRouteItem?.proxy_source === 'cli'
    ? (maskedRouteEndpoint ? t('relay.applyActiveCliLabel', {proxy: maskedRouteEndpoint}) : t('代理环境'))
    : diagnosticRouteItem?.proxy_source === 'browser'
      ? (maskedRouteEndpoint ? t('relay.browserSlotLabel', {proxy: maskedRouteEndpoint}) : t('浏览器代理'))
      : diagnosticRouteItem?.proxy_source === 'system'
        ? (maskedRouteEndpoint ? `${t('系统代理')} (${maskedRouteEndpoint})` : t('系统代理'))
        : diagnosticRouteItem?.proxy_source === 'direct'
          ? t('relay.proxyDirectPill')
          : maskedRouteEndpoint
            ? t('relay.proxyCustomPill', {endpoint: maskedRouteEndpoint})
            : '';
  const hop4Detail = phase === 'idle'
    ? t('network.hop4IdleDetail')
    : diagnostics && !diagnosticsError
      ? t('已通过 {v0} / {v1} 项', {v0: passed, v1: claudeDomains.length})
      : diagnosticsError
        ? tNativeError(diagnosticsError)
        : t('检测中');

  const aiPrompt = buildAiProxyPrompt(locale);
  const [multiPortOpen, setMultiPortOpen] = useState(false);
  const [multiPortCount, setMultiPortCount] = useState(2);
  const [multiPortStartInput, setMultiPortStartInput] = useState(String(DEFAULT_DEDICATED_LISTENER_PORT));
  const [multiPortTunFailClosed, setMultiPortTunFailClosed] = useState(true);
  const [includeProxyGroups, setIncludeProxyGroups] = useState(false);
  const [rows, setRows] = useState<Array<{port?: string; group?: string; note?: string}>>([]);
  const [importing, setImporting] = useState(false);
  const [importMessage, setImportMessage] = useState<
    | {key: 'network.multiPortImported'; count: number; total: number}
    | {key: 'network.multiPortImportEmpty' | 'network.multiPortImportFailed'}
    | null
  >(null);
  const start = Number(multiPortStartInput);
  const startIsValid = isValidBridgePort(start) && start + multiPortCount - 1 <= 65535;
  const defaultPorts = Array.from({length: multiPortCount}, (_, i) => startIsValid ? String(start + i) : '');
  const multiPortSnippet = buildMultiPortClashYaml({
    ports: defaultPorts.map((port, index) => Number(rows[index]?.port ?? port)),
    groupNames: defaultPorts.map((_, index) => rows[index]?.group ?? ''),
    notes: defaultPorts.map((_, index) => rows[index]?.note ?? ''),
    tunFailClosed: multiPortTunFailClosed,
    includeProxyGroups,
  });

  function changeRow(index: number, patch: Partial<(typeof rows)[number]>) {
    setRows(previous => {
      const next = [...previous];
      next[index] = {...next[index], ...patch};
      return next;
    });
  }

  async function importBoundPorts() {
    if (importing) return;
    setImporting(true);
    setImportMessage(null);
    try {
      const [identities, relay] = await Promise.all([
        invokeCommand<'identities_read', IdentityState>('identities_read'),
        safeIgnoreIpc(invokeCommand<'identities_orchestrator_state', {config: SmartRelayConfig} | null>('identities_orchestrator_state'), 'vps.orchestrator_state', null),
      ]);
      const allImported = collectImportedLocalPorts(
        identities,
        relay?.config ?? getSmartRelayConfig(),
        privacyMask,
      );
      if (!allImported.length) {
        setImportMessage({key: 'network.multiPortImportEmpty'});
        return;
      }
      const imported = allImported.slice(0, 12);
      if (imported.length === 1) {
        const port = Number(imported[0].port);
        imported.push({port: String(port === 65535 ? port - 1 : port + 1), note: ''});
      }
      setRows(imported);
      setMultiPortCount(imported.length);
      setImportMessage({key: 'network.multiPortImported', count: Math.min(12, allImported.length), total: allImported.length});
    } catch {
      setImportMessage({key: 'network.multiPortImportFailed'});
    } finally {
      setImporting(false);
    }
  }

  async function copyText(id: string, value: string) {
    if (copyingId) return;
    window.clearTimeout(copyTimer.current);
    setCopiedId('');
    setCopyError(false);
    setCopyingId(id);
    try {
      try {
        await invokeCommand('copy_result', {text: value});
      } catch {
        if (!navigator.clipboard?.writeText) throw new Error('Clipboard unavailable');
        await navigator.clipboard.writeText(value);
      }
      setCopiedId(id);
      copyTimer.current = window.setTimeout(() => setCopiedId(''), 1800);
    } catch {
      setCopyError(true);
    } finally {
      setCopyingId('');
    }
  }

  async function runDiagnostics() {
    if (diagnosing) return;
    setDiagnosing(true);
    setDiagnostics(null);
    setDiagnosticsError('');
    try {
      const results = await invokeCommand<'network_diagnose_domains', DomainDiagnosis[]>('network_diagnose_domains');
      if (!Array.isArray(results)) throw new Error('检测结果无效，请重试。');
      setDiagnostics(results);
      if (claudeDomains.some(domain => !results.some(item => item.domain === domain))) setDiagnosticsError('部分检测未返回结果，请重试。');
    } catch (e) {
      setDiagnosticsError(String(e));
    } finally {
      setDiagnosing(false);
    }
  }

  return (
    <section className="system-page network-page">
      <header className="cleanup-title network-header">
        <h1>{t('网络环境')}</h1>
        <div className="network-header-status">
          {(copiedId || copyError) && (
            <p className={`network-copy-status${copyError ? ' error' : ''}`} role={copyError ? 'alert' : 'status'}>
              {copyError ? t('network.copyFailed') : t(copiedId === 'ai-prompt' ? '已复制提示词' : '已复制')}
            </p>
          )}
        </div>
      </header>

      <div className="network-sections">
        <section className="settings-card env-telemetry-strip network-overview-strip" aria-label={t('network.setupGroupTitle')}>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className="env-status-dot" aria-hidden="true" />
              <span className="env-telemetry-label">{t('network.hop1Label')}</span>
            </div>
            <strong title={t('network.hop1Value')}>{t('network.hop1Value')}</strong>
            <small title={t('network.hop1Detail')}>{t('network.hop1Detail')}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className="env-status-dot" aria-hidden="true" />
              <span className="env-telemetry-label">{t('network.hop2Label')}</span>
            </div>
            <strong title={t('network.hop2Value')}>{t('network.hop2Value')}</strong>
            <small title={t('network.hop2Detail')}>{t('network.hop2Detail')}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className="env-status-dot" aria-hidden="true" />
              <span className="env-telemetry-label">{t('network.hop3Label')}</span>
            </div>
            <strong title={t('network.hop3Value')}>{t('network.hop3Value')}</strong>
            <small title={t('network.hop3Detail')}>{t('network.hop3Detail')}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className={`env-status-dot ${phase === 'passed' ? 'is-ready' : phase === 'failed' ? 'is-failed' : phase === 'checking' ? 'is-pending' : ''}`} aria-hidden="true" />
              <span className="env-telemetry-label">{t('network.hop4Label')}</span>
            </div>
            <strong title={t(statusText)}>{t(statusText)}</strong>
            <small title={hop4Detail}>{hop4Detail}</small>
          </div>
        </section>

        <div className="settings-group-heading">
          <span className="settings-group-bar" aria-hidden="true" />
          <h2>{t('network.setupGroupTitle')}</h2>
        </div>

        <div className="network-action-list">
          {/* iKuuu 前置专线 */}
          <article className="settings-card network-action-card" aria-labelledby="ikuuu-setup-title">
            <div className="network-card-top">
              <span className="settings-icon-badge" aria-hidden="true"><Share01 size={16} /></span>
              <span className="settings-meta-pill network-card-role">{t('代理环境')}</span>
            </div>
            <div className="network-action-main">
              <h2 id="ikuuu-setup-title">{t('准备前置专线（iKuuu）')}</h2>
              <p className="network-action-desc">
                {t('network.ikuuuDescription')}
              </p>
            </div>
            <div className="network-action-buttons">
              <span className="network-step-tag">{t('network.step1Tag')}</span>
              <Button
                variant="secondary"
                size="small"
                disabled={copyingId !== ''}
                leftIcon={copiedId === 'ikuuu-url' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                onClick={() => void copyText('ikuuu-url', IKUUU_REFERRAL_URL)}
              >
                {t('network.copyLink')}
              </Button>
            </div>
          </article>

          {/* Kookeey 美国静态家宽 */}
          <article className="settings-card network-action-card" aria-labelledby="kookeey-setup-title">
            <div className="network-card-top">
              <span className="settings-icon-badge" aria-hidden="true"><Server size={16} /></span>
              <span className="settings-meta-pill network-card-role">{t('原生美区 ISP · SOCKS5')}</span>
            </div>
            <div className="network-action-main">
              <h2 id="kookeey-setup-title">{t('准备美国静态家宽（Kookeey）')}</h2>
              <p className="network-action-desc">
                {t('network.kookeeyDescription')}
              </p>
            </div>
            <div className="network-action-buttons">
              <span className="network-step-tag">{t('network.step2Tag')}</span>
              <Button
                variant="secondary"
                size="small"
                disabled={copyingId !== ''}
                leftIcon={copiedId === 'kookeey-url' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                onClick={() => void copyText('kookeey-url', KOOKEEY_REFERRAL_URL)}
              >
                {t('network.copyLink')}
              </Button>
            </div>
          </article>

          {/* 复制提示词交给 AI 自动配置 */}
          <article className="settings-card network-action-card" aria-labelledby="ai-setup-title">
            <div className="network-card-top">
              <span className="settings-icon-badge" aria-hidden="true"><Settings01 size={16} /></span>
              <span className="settings-meta-pill network-card-role">{t('Clash Verge 链式分流')}</span>
            </div>
            <div className="network-action-main">
              <h2 id="ai-setup-title">{t('复制提示词交给 AI 自动配置')}</h2>
              <p className="network-action-desc">
                {t('network.promptDescription')}
              </p>
            </div>
            <div className="network-action-buttons">
              <span className="network-step-tag">{t('network.step3Tag')}</span>
              <Button
                variant="secondary"
                size="small"
                disabled={copyingId !== ''}
                leftIcon={copiedId === 'ai-prompt' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                onClick={() => void copyText('ai-prompt', aiPrompt)}
              >
                {t('network.copyPrompt')}
              </Button>
            </div>
          </article>
        </div>

        <div className="settings-group-heading">
          <span className="settings-group-bar" aria-hidden="true" />
          <h2>{t('network.multiPortGroupTitle')}</h2>
        </div>

        <section className="settings-card network-multiport-card" aria-labelledby="multiport-setup-title">
          <div className="network-multiport-copy">
            <span className="settings-icon-badge" aria-hidden="true"><ShieldCheck size={16} /></span>
            <div>
              <h2 id="multiport-setup-title">{t('network.multiPortTitle')}</h2>
              <p>{t('network.multiPortDesc')}</p>
            </div>
          </div>
          <Button
            variant="secondary"
            size="small"
            data-open-multiport-generator
            onClick={() => setMultiPortOpen(true)}
          >
            {t('network.multiPortOpen')}
          </Button>
        </section>

        <div className="settings-group-heading">
          <span className="settings-group-bar" aria-hidden="true" />
          <h2>{t('network.probeGroupTitle')}</h2>
        </div>

        {/* Claude 服务连通性检测 */}
        <section className="settings-card domain-diagnostics" aria-labelledby="diagnostics-title" data-status={phase} aria-busy={diagnosing}>
          <div className="domain-diagnostics-header">
            <div className="domain-diagnostics-title-row">
              <span className="settings-icon-badge" aria-hidden="true"><Globe size={16} /></span>
              <div className="domain-diagnostics-head">
                <h2 id="diagnostics-title">{t('Claude 服务连通性')}</h2>
                <p className="domain-diagnostics-subtitle">{t('仅在点击后检测服务连通性；结果不代表账号可用或已验证公网出口。')}</p>
              </div>
            </div>
            <Button
              variant="secondary"
              size="small"
              disabled={diagnosing}
              leftIcon={<Refresh aria-hidden size={15} className={diagnosing ? 'spin' : ''} />}
              onClick={() => void runDiagnostics()}
            >
              {diagnosing ? t('检测中') : phase === 'idle' ? t('开始检测') : t('重新检测')}
            </Button>
          </div>
          {phase !== 'idle' && (
            <div className={`domain-outcome ${phase}`} role="status" aria-live="polite">
              <span className="domain-outcome-symbol" aria-hidden="true">
                {phase === 'passed' ? '✓' : phase === 'failed' ? '×' : '◌'}
              </span>
              <strong>{t(statusText)}</strong>
              {diagnostics && !diagnosticsError && (
                <span>
                  {t('已通过 {v0} / {v1} 项', {v0: passed, v1: claudeDomains.length})}
                  {routeLabel ? ` · ${routeLabel}` : ''}
                </span>
              )}
              {diagnosticsError && <p>{tNativeError(diagnosticsError)}</p>}
            </div>
          )}
          <ul className="domain-diagnostics-list">
            {claudeDomains.map((domain, index) => {
              const item = results[index];
              const status = diagnosing ? 'checking' : item ? (item.ok ? 'passed' : 'failed') : phase === 'failed' ? 'failed' : 'idle';
              return (
                <li key={domain} className={`domain-diagnostics-item ${status}`}>
                  <div className="domain-item-info">
                    <div className="domain-name-row">
                      <span className="domain-name">{domain}</span>
                      <span className="domain-role">{t(domainRoleKeys[domain])}</span>
                    </div>
                    {item && (
                      <span className="domain-detail">
                        {item.status_code ? `HTTP ${item.status_code} · ` : ''}
                        {tNativeError(item.message)}
                      </span>
                    )}
                    {item?.ip && (
                      <span className="domain-ip" title={t('连接对端，不代表出口 IP')}>
                        {formatDiagnosticPeer(item, privacyMask)}
                      </span>
                    )}
                  </div>
                  <div className="domain-item-status">
                    {item?.latency_ms != null && <span className="domain-latency">{item.latency_ms} ms</span>}
                    <span className={`domain-badge ${status}`}>
                      <span aria-hidden="true">{status === 'passed' ? '✓' : status === 'failed' ? '×' : status === 'checking' ? '◌' : '·'}</span>
                      {t(status === 'checking' ? '检测中' : item ? (item.ok ? '检测成功' : '检测失败') : phase === 'failed' ? '未完成' : '待检测')}
                    </span>
                  </div>
                </li>
              );
            })}
          </ul>
        </section>
      </div>

      <AppDialog
        open={multiPortOpen}
        onOpenChange={setMultiPortOpen}
        width={620}
        className="network-multiport-dialog"
        title={t('network.multiPortTitle')}
        description={t('network.multiPortDialogDesc')}
        footer={
          <>
            <Button variant="secondary" size="small" onClick={() => setMultiPortOpen(false)}>
              {t('关闭')}
            </Button>
            <Button
              variant="primary"
              size="small"
              data-copy-multiport-yaml
              disabled={copyingId !== '' || !multiPortSnippet.yaml}
              leftIcon={copiedId === 'multiport-yaml' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void copyText('multiport-yaml', multiPortSnippet.yaml)}
            >
              {copiedId === 'multiport-yaml' ? t('已复制') : t('network.multiPortCopyYaml')}
            </Button>
          </>
        }
      >
        <div className="network-multiport-form">
          <div className="network-multiport-controls">
            <div className="network-multiport-field">
              <span>{t('network.multiPortCountLabel')}</span>
              <Select
                aria-label={t('network.multiPortCountLabel')}
                value={String(multiPortCount)}
                items={Array.from({length: 11}, (_, index) => String(index + 2)).map(value => ({value, label: value}))}
                onValueChange={value => { if (value) setMultiPortCount(Number(value)); }}
              />
            </div>
            <label className="network-multiport-field" htmlFor="multiport-start-port">
              <span>{t('network.multiPortStartLabel')}</span>
              <Input
                id="multiport-start-port"
                type="number"
                min={1024}
                max={65536 - multiPortCount}
                value={multiPortStartInput}
                onChange={e => {
                  setMultiPortStartInput(e.currentTarget.value);
                  setRows(previous => previous.map(row => row && ({...row, port: undefined})));
                }}
              />
            </label>
          </div>
          <div className="network-multiport-import">
            <Button variant="secondary" size="small" loading={importing} disabled={importing} onClick={() => void importBoundPorts()}>
              {t('network.multiPortImport')}
            </Button>
            {importMessage && (
              <small role="status">
                {importMessage.key === 'network.multiPortImported'
                  ? t(importMessage.key, {count: importMessage.count, total: importMessage.total})
                  : t(importMessage.key)}
              </small>
            )}
          </div>
          <div className="network-multiport-groups">
            {defaultPorts.map((port, index) => (
              <div key={index} className="network-multiport-group-row">
                <label className="network-multiport-field">
                  <span>{t('network.multiPortPortLabel')}</span>
                  <Input type="number" min={1024} max={65535} aria-invalid={multiPortSnippet.invalidPortRows.includes(index)}
                    value={rows[index]?.port ?? port}
                    onChange={e => changeRow(index, {port: e.currentTarget.value})} />
                </label>
                <label className="network-multiport-field">
                  <span>{t('network.multiPortGroupLabel')}</span>
                  <Input value={rows[index]?.group ?? ''} placeholder={'Claude-Exit-' + (index + 1)}
                    onChange={e => changeRow(index, {group: e.currentTarget.value})} />
                </label>
                <label className="network-multiport-field">
                  <span>{t('network.multiPortNoteLabel')}</span>
                  <Input value={rows[index]?.note ?? ''} maxLength={96}
                    onChange={e => changeRow(index, {note: e.currentTarget.value})} />
                </label>
              </div>
            ))}
          </div>
          {multiPortSnippet.invalidPortRows.length > 0 && <p role="alert" className="system-hint">{t('network.multiPortInvalidPort')}</p>}
          {multiPortSnippet.duplicatePorts.length > 0 && <p role="alert" className="system-hint">{t('network.multiPortDuplicatePort', {ports: multiPortSnippet.duplicatePorts.join(', ')})}</p>}
          {multiPortSnippet.duplicateGroups.length > 0 && <p role="alert" className="system-hint">{t('network.multiPortDuplicateGroup', {groups: multiPortSnippet.duplicateGroups.join(', ')})}</p>}
          {multiPortSnippet.conflictPorts.length > 0 && <p role="status" className="system-hint">{t('network.multiPortCommonPort', {ports: multiPortSnippet.conflictPorts.map(port => ':' + port).join(', ')})}</p>}
          <label className="browser-toggle">
            <Checkbox checked={includeProxyGroups} onCheckedChange={value => setIncludeProxyGroups(value === true)} />
            {t('network.multiPortIncludeGroups')}
          </label>
          {includeProxyGroups && <p className="system-hint">{t('network.multiPortReplacePlaceholders')}</p>}
          <label className="browser-toggle" data-multiport-tun-fail-closed>
            <Checkbox
              checked={multiPortTunFailClosed}
              onCheckedChange={v => setMultiPortTunFailClosed(v === true)}
            />
            {t('network.multiPortTunFailClosedLabel')}
          </label>
          <p className="system-hint">{t('network.multiPortReadonlyNote')}</p>
          {multiPortSnippet.yaml && (
            <pre className="network-multiport-yaml" data-multiport-yaml-preview>{multiPortSnippet.yaml}</pre>
          )}
        </div>
      </AppDialog>
    </section>
  );
}
