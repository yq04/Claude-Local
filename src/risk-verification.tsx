/**
 * [INPUT]: 原生只读环境快照（risk_inspect_local_env 含 CLI 遥测护盾/OTel 外泄/Claude Desktop（umber-finch.bin）/MCP 与项目供应链 CVE-2025-59536/CVE-2026-21852 审计、物理网卡公网 IPv6 标志 global_ipv6_active 及 Mihomo Sift/Hexagon/Telemetry/默认 7890 端口指纹标志 has_sift_rules / has_telemetry_rules / default_clash_port_7890）、用户触发的三路边缘一致性探针（risk_probe_consistency）、Cromma Button/Checkbox/Input、隐私遮罩偏好与双语文案。
 * [OUTPUT]: 四模块单层工作台布局：顶栏只读被测通道切换器 `[data-risk-target-switcher]`（默认对齐活跃 CLI 且零干扰运行中 `claude.exe` 与 `browser.active`，支持一键切换活跃 CLI / 各 CLI 身份 / 养号卡独立实测）、安全态势与复用共享基座的四栏可折行遥测条（含 Datadog/遥测 `[data-risk-telemetry-rules]`、Sift/Hexagon `[data-risk-sift-rules]`、Clash 默认 7890 端口提示 `[data-risk-clash-port-7890]`、物理网卡原生公网 IPv6 旁路告警 `[data-risk-global-ipv6]`、OTel 外泄告警 `[data-risk-cli-otel]`、Claude Desktop/umber-finch 硬件指纹提醒 `[data-risk-claude-desktop]`、全局 `ANTHROPIC_BASE_URL`/`CLAUDE_CODE_OAUTH_TOKEN` 与项目级供应链风险 `[data-risk-project-supply-chain-alert]`、项目级代理冲突告警 `[data-risk-project-proxy-conflicts]`）、带分组标头的双层三列静态/动态核验矩阵（含多源纯净度细分与全景远端 DNS/多槽位批量验纯面板 `[data-risk-panoramic-audit]`）与两段式修复栏及 strict-route 闭环修复向导、双栏均衡排布的移动端 3+2 徽章扫码桥接（含贴边分隔独立提示框）及使用 Cromma Checkbox 的 6 步前置飞行清单（含 PayPal 站点清理直达助手）。
 * [POS]: 风控验证主页面；零上游凭据读取、零临时口令落盘、严格拦截非 RFC1918 内网暴露，所有修复通过可审计 AI 提示词或用户显式下载完成。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {Button} from 'cromma-ui';
import {CheckTickCircle, Refresh} from 'cromma-ui/pika';
import {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {invokeCommand} from './ipc/client';
import {usePageRefresh} from './app-events';
import {AppDialog} from './dialog';
import {useI18n, tNativeError, type I18nKeyNoParams} from './i18n';
import {MobileBridgeCard} from './risk/MobileBridgeCard';
import {CHECKLIST_STEP_IDS, PreKycChecklist} from './risk/PreKycChecklist';
import {RiskAuditMatrix, statusSymbol} from './risk/RiskAuditMatrix';
import type {Page} from './navigation';
import {encodeQrMatrix, renderQrSvgPath} from './qrcode-svg';
import {
  buildClaudeCliAntiLeakSettingsJson,
  buildCloseLanBridgePrompt,
  buildDesktopDnsFixPrompt,
  buildDesktopMihomoAntiLeakYaml,
  buildMihomoStrictRouteSnippet,
  buildMobileBridgeConfig,
  buildShadowrocketSocksQrUri,
  buildShadowrocketUniversalAntiLeakConf,
  buildStandaloneMobilePrompt,
  DEFAULT_DEDICATED_LISTENER_PORT,
  evaluateRiskChecks,
  compareProbeExits,
  getDedicatedListenerPorts,
  hasClaudeDesktopRisk,
  hasProjectSupplyChainRisks,
  hasPromptSelfIncrimination,
  isCliMcpBoundarySafe,
  isCliSecurityShieldOk,
  isCurrentRiskProbe,
  generateBridgeCredentials,
  isValidBridgePort,
  isValidRfc1918Ipv4,
  maskIpAddress,
  parsePortInput,
  resolveRiskBanner,
  type ConsistencyProbeReport,
  type LocalRiskSnapshot,
  type MobileBridgeMode,
  type MobileClientId,
} from './risk-model';
import {maskDisplayName, usePreferences} from './settings-model';
import './risk-verification.css';

const PROJECT_SUPPLY_CHAIN_KIND_KEYS: Record<string, I18nKeyNoParams> = {
  anthropic_base_url: 'risk.cliSecurity.projectSupplyChainKind.anthropic_base_url',
  project_hooks: 'risk.cliSecurity.projectSupplyChainKind.project_hooks',
  enable_all_project_mcp: 'risk.cliSecurity.projectSupplyChainKind.enable_all_project_mcp',
};
const MATRIX_COPY_IDS = new Set(['desktop-fix', 'desktop-yaml', 'cli-settings-json']);
const MOBILE_COPY_IDS = new Set([
  'open-bridge',
  'socks-uri',
  'mobile-cfg',
  'close-bridge',
  'standalone-mobile',
  'sr-antileak',
]);

function stripTelemetryPrefix(text: string): string {
  const stripped = text.replace(/^[^:：]+[:：]\s*/, '').trim();
  return stripped ? stripped.charAt(0).toUpperCase() + stripped.slice(1) : text;
}

function tryBridgeCredentials(): ReturnType<typeof generateBridgeCredentials> | null {
  try {
    return generateBridgeCredentials();
  } catch {
    return null;
  }
}

export function RiskVerificationPanel({onNavigate}: {onNavigate?: (page: Page) => void}) {
  const {t, locale} = useI18n();
  const {privacyMask} = usePreferences();

  const [local, setLocal] = useState<LocalRiskSnapshot | null>(null);
  const [selectedTargetKey, setSelectedTargetKey] = useState<string | null>(null);
  const [inspecting, setInspecting] = useState(true);
  const [inspectError, setInspectError] = useState('');

  const [probe, setProbe] = useState<ConsistencyProbeReport | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeError, setProbeError] = useState('');

  const [bridgeMode, setBridgeMode] = useState<MobileBridgeMode>('lan');
  const [modeTouched, setModeTouched] = useState(false);
  const [client, setClient] = useState<MobileClientId>('shadowrocket');
  const [lanIp, setLanIp] = useState('');
  const [lanIpTouched, setLanIpTouched] = useState(false);
  const [portInput, setPortInput] = useState(String(DEFAULT_DEDICATED_LISTENER_PORT));
  const [portTouched, setPortTouched] = useState(false);
  const [creds, setCreds] = useState(tryBridgeCredentials);

  // In-memory Shadowrocket static residential QR fields (never persisted or transmitted)
  const [srHost, setSrHost] = useState('');
  const [srPort, setSrPort] = useState('');
  const [srUser, setSrUser] = useState('');
  const [srPass, setSrPass] = useState('');
  const [showSrConfText, setShowSrConfText] = useState(false);

  const [checkedSteps, setCheckedSteps] = useState<Record<string, boolean>>({});
  const [strictRouteGuideOpen, setStrictRouteGuideOpen] = useState(false);
  const [copiedId, setCopiedId] = useState('');
  const [copyingId, setCopyingId] = useState('');
  const [copyAttemptId, setCopyAttemptId] = useState('');
  const [copyError, setCopyError] = useState(false);
  const copyTimer = useRef<number | undefined>(undefined);
  const wakeTimer = useRef<number | undefined>(undefined);
  const live = useRef(false);
  const request = useRef(0);
  const operationBusy = useRef(false);
  const contextInvalidated = useRef(false);
  const selectedTargetRef = useRef<string | null>(null);
  const touched = useRef({lanIpTouched, portTouched, modeTouched});
  touched.current = {lanIpTouched, portTouched, modeTouched};

  useEffect(() => () => {
    window.clearTimeout(copyTimer.current);
    window.clearTimeout(wakeTimer.current);
  }, []);

  const refreshLocalSnapshot = useCallback(async (preserveLocal = false, overrideTargetKey?: string | null) => {
    if (operationBusy.current) return;
    operationBusy.current = true;
    contextInvalidated.current = false;
    const id = ++request.current;
    const current = () => live.current && request.current === id && !contextInvalidated.current;
    const reqKey = overrideTargetKey !== undefined ? overrideTargetKey : selectedTargetRef.current;
    setInspecting(true);
    setInspectError('');
    if (!preserveLocal) setLocal(null);
    setProbe(null);
    setProbeError('');
    try {
      const snap = await invokeCommand<'risk_inspect_local_env', LocalRiskSnapshot>(
        'risk_inspect_local_env',
        {targetKey: reqKey},
      );
      if (!current()) return;
      setLocal(snap);
      if (snap.selected_target_key) {
        selectedTargetRef.current = snap.selected_target_key;
        setSelectedTargetKey(snap.selected_target_key);
      }
      if (!touched.current.lanIpTouched) {
        setLanIp(snap.system.lan_ipv4_candidates[0] ?? '');
      }
      if (!touched.current.portTouched) {
        const dedicatedPorts = getDedicatedListenerPorts(snap.mihomo);
        const preferredPort =
          snap.browser.proxy_local_port && dedicatedPorts.includes(snap.browser.proxy_local_port)
            ? snap.browser.proxy_local_port
            : snap.browser.proxy_local_port && isValidBridgePort(snap.browser.proxy_local_port)
              ? snap.browser.proxy_local_port
              : dedicatedPorts[0];
        if (preferredPort) {
          setPortInput(String(preferredPort));
        }
      }
      if (!touched.current.modeTouched) {
        const shouldStandalone =
          snap.system.lan_ipv4_candidates.length === 0 || snap.system.public_wan_detected;
        setBridgeMode(shouldStandalone ? 'standalone' : 'lan');
      }
    } catch (err) {
      if (current()) setInspectError(err instanceof Error ? err.message : String(err));
    } finally {
      if (request.current === id) operationBusy.current = false;
      if (live.current && request.current === id) {
        setInspecting(false);
        if (contextInvalidated.current) void refreshLocalSnapshot();
      }
    }
  }, []);

  useEffect(() => {
    live.current = true;
    void refreshLocalSnapshot();
    // Coalesce back-to-back visibilitychange + focus events into a single refresh without blanking valid data.
    const scheduleRevalidate = () => {
      if (document.visibilityState === 'hidden') return;
      setProbe(null);
      window.clearTimeout(wakeTimer.current);
      wakeTimer.current = window.setTimeout(() => {
        if (!live.current || document.visibilityState === 'hidden') return;
        if (operationBusy.current) {
          contextInvalidated.current = true;
        } else {
          void refreshLocalSnapshot(true);
        }
      }, 150);
    };
    const visibility = () => {
      if (document.visibilityState === 'hidden') {
        window.clearTimeout(wakeTimer.current);
        setProbe(null);
        if (operationBusy.current) contextInvalidated.current = true;
      } else {
        scheduleRevalidate();
      }
    };
    window.addEventListener('focus', scheduleRevalidate);
    document.addEventListener('visibilitychange', visibility);
    return () => {
      live.current = false;
      request.current++;
      operationBusy.current = false;
      window.clearTimeout(wakeTimer.current);
      window.removeEventListener('focus', scheduleRevalidate);
      document.removeEventListener('visibilitychange', visibility);
    };
  }, [refreshLocalSnapshot]);

  usePageRefresh(() => {
    if (!inspecting && !probing) {
      void refreshLocalSnapshot();
    }
  });

  async function runConsistencyProbe() {
    if (operationBusy.current) return;
    operationBusy.current = true;
    contextInvalidated.current = false;
    const id = ++request.current;
    const current = () => live.current && request.current === id && !contextInvalidated.current;
    const reqKey = selectedTargetRef.current;
    setProbing(true);
    setProbeError('');
    setProbe(null);
    setInspectError('');
    try {
      const freshProbe = await invokeCommand<'risk_probe_consistency', ConsistencyProbeReport>(
        'risk_probe_consistency',
        {targetKey: reqKey},
      );
      if (!current()) return;
      const freshLocal = await invokeCommand<'risk_inspect_local_env', LocalRiskSnapshot>(
        'risk_inspect_local_env',
        {targetKey: reqKey},
      );
      if (!current()) return;
      setLocal(freshLocal);
      if (!isCurrentRiskProbe(freshLocal, freshProbe)) {
        setProbeError('risk.contextChanged');
        return;
      }
      setProbe(freshProbe);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (current()) setProbeError(msg);
      if (msg === 'risk_context_changed' && current()) {
        try {
          const updatedLocal = await invokeCommand<'risk_inspect_local_env', LocalRiskSnapshot>(
            'risk_inspect_local_env',
            {targetKey: reqKey},
          );
          if (current()) setLocal(updatedLocal);
        } catch {
          /* Keep previous snapshot alongside context-changed notice */
        }
      }
    } finally {
      if (request.current === id) operationBusy.current = false;
      if (live.current && request.current === id) {
        setProbing(false);
        if (contextInvalidated.current) void refreshLocalSnapshot();
      }
    }
  }

  function handleSelectTarget(nextKey: string) {
    if (probing || inspecting || nextKey === activeTargetKey) return;
    selectedTargetRef.current = nextKey;
    setSelectedTargetKey(nextKey);
    setPortTouched(false);
    void refreshLocalSnapshot(true, nextKey);
  }

  async function copyText(id: string, value: string) {
    if (copyingId || !value) return;
    window.clearTimeout(copyTimer.current);
    setCopiedId('');
    setCopyError(false);
    setCopyAttemptId(id);
    setCopyingId(id);
    try {
      try {
        await invokeCommand('copy_result', {text: value});
      } catch {
        if (!navigator.clipboard?.writeText) throw new Error('Clipboard unavailable');
        await navigator.clipboard.writeText(value);
      }
      setCopiedId(id);
      copyTimer.current = window.setTimeout(() => setCopiedId(''), 2000);
    } catch {
      setCopyError(true);
    } finally {
      setCopyingId('');
    }
  }

  function downloadTextFile(filename: string, content: string) {
    const blob = new Blob([content], {type: 'text/plain;charset=utf-8'});
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  const parsedPort = parsePortInput(portInput);
  const validPort = isValidBridgePort(parsedPort);
  const safePort = validPort ? parsedPort : DEFAULT_DEDICATED_LISTENER_PORT;
  const validLanIp = isValidRfc1918Ipv4(lanIp);

  const checks = useMemo(
    () => evaluateRiskChecks(local, probe, privacyMask),
    [local, probe, privacyMask],
  );
  const staticChecks = useMemo(
    () => checks.filter(item => item.id === 'browser_dns_lock' || item.id === 'mihomo_dns_leak' || item.id === 'kyc_routing_rules'),
    [checks],
  );
  const probeChecks = useMemo(
    () => checks.filter(item => item.id === 'claude_exit' || item.id === 'persona_consistency' || item.id === 'exit_isp_kind'),
    [checks],
  );
  const staticPassed = staticChecks.filter(item => item.status === 'ok').length;
  const probePassed = probeChecks.filter(item => item.status === 'ok').length;
  const banner = useMemo(() => resolveRiskBanner(local, probe, checks), [local, probe, checks]);
  const bannerStatus = banner.status;
  const comparison = probe ? compareProbeExits(probe) : 'unknown';
  const cliSec = local?.cli_security ?? null;
  const cliShieldOk = isCliSecurityShieldOk(cliSec);
  const cliMcpOk = isCliMcpBoundarySafe(cliSec);

  const bridgeArtifact = useMemo(() => {
    if (!creds || !validLanIp || !validPort) return null;
    return buildMobileBridgeConfig({
      client,
      lanIp,
      port: parsedPort,
      username: creds.username,
      password: creds.password,
    });
  }, [client, creds, lanIp, parsedPort, validLanIp, validPort]);

  const qrSvg = useMemo(() => {
    if (!bridgeArtifact) return null;
    try {
      return renderQrSvgPath(encodeQrMatrix(bridgeArtifact.qrUri), 2);
    } catch {
      return null;
    }
  }, [bridgeArtifact]);

  const targetTimezone = local?.browser.target_timezone || 'America/Los_Angeles';
  const desktopFixPrompt = useMemo(
    () =>
      buildDesktopDnsFixPrompt({
        locale,
        dedicatedPort: safePort,
        enableLanBridge: false,
        clientKind: local?.mihomo.client_kind,
        targetTimezone,
      }),
    [local?.mihomo.client_kind, locale, safePort, targetTimezone],
  );

  const openLanBridgePrompt = useMemo(
    () =>
      creds ? buildDesktopDnsFixPrompt({
        locale,
        dedicatedPort: safePort,
        enableLanBridge: true,
        lanUsername: creds.username,
        lanPassword: creds.password,
        clientKind: local?.mihomo.client_kind,
        targetTimezone,
      }) : '',
    [creds, local?.mihomo.client_kind, locale, safePort, targetTimezone],
  );

  const closeLanBridgePrompt = useMemo(
    () => buildCloseLanBridgePrompt(safePort, locale),
    [locale, safePort],
  );

  const standaloneMobilePrompt = useMemo(
    () => buildStandaloneMobilePrompt({client, targetTimezone, locale}),
    [client, locale, targetTimezone],
  );

  const srAntiLeakConf = useMemo(() => buildShadowrocketUniversalAntiLeakConf(), []);
  const desktopYaml = useMemo(() => buildDesktopMihomoAntiLeakYaml(safePort), [safePort]);
  const cliSettingsJson = useMemo(() => buildClaudeCliAntiLeakSettingsJson(safePort), [safePort]);
  const [showDesktopYamlPreview, setShowDesktopYamlPreview] = useState(false);
  const [showCliSettingsPreview, setShowCliSettingsPreview] = useState(false);
  const srStandaloneUri = useMemo(() => {
    const p = parsePortInput(srPort);
    return buildShadowrocketSocksQrUri({
      host: srHost,
      port: p,
      username: srUser,
      password: srPass,
      remarks: 'US-Static-Residential',
    });
  }, [srHost, srPass, srPort, srUser]);

  const srStandaloneQrSvg = useMemo(() => {
    if (!srStandaloneUri) return null;
    try {
      return renderQrSvgPath(encodeQrMatrix(srStandaloneUri), 2);
    } catch {
      return null;
    }
  }, [srStandaloneUri]);

  const completedSteps = CHECKLIST_STEP_IDS.filter(id => checkedSteps[id]).length;
  const publicOrNoLan = Boolean(
    local && (local.system.public_wan_detected || local.system.lan_ipv4_candidates.length === 0),
  );

  const auditTitleKey = banner.titleKey;
  const auditDescKey = banner.descKey;

  const activeTargetKey = local?.selected_target_key ?? selectedTargetKey;
  const availableTargets = local?.available_targets ?? [];
  const browserDotClass = local?.browser_identity
    ? local.browser_identity.status === 'warming'
      ? 'is-warming'
      : 'is-ready'
    : '';
  const browserDisplayName = local?.selected_target_label
    ? `${maskDisplayName(local.selected_target_label, null, privacyMask) || local.selected_target_label}${local.browser.proxy_local_port ? ` (:${local.browser.proxy_local_port})` : ''}`
    : local?.browser_identity
      ? maskDisplayName(local.browser_identity.name, local.browser_identity.email, privacyMask) || t('risk.telemetry.uninspected')
      : t('risk.telemetry.uninspected');
  const coreDotClass =
    local?.mihomo.config_source === 'running_core' && local.mihomo.config_source_status === 'confirmed'
      ? 'is-ready'
      : local
        ? 'is-pending'
        : '';
  const coreSourceValue = local
    ? t(
        local.mihomo.config_source === 'running_core' && local.mihomo.config_source_status === 'confirmed'
          ? 'risk.audit.runningSource'
          : local.mihomo.config_source === 'candidate_file'
            ? 'risk.audit.candidateSource'
            : 'risk.audit.unknownSource',
      )
    : t('risk.telemetry.uninspected');
  const cliDotClass = !cliSec ? '' : cliShieldOk ? 'is-ready' : 'is-pending';
  const mcpDotClass = !cliSec ? '' : cliMcpOk ? 'is-ready' : 'is-pending';
  const cliShieldFull = cliSec
    ? t(cliShieldOk ? 'risk.cliSecurity.shieldOk' : 'risk.cliSecurity.shieldWarn')
    : t('risk.telemetry.uninspected');
  const unpinnedMcpCount = cliSec ? Math.max(cliSec.unpinned_npx_count, cliSec.windows_bare_npx_count) : 0;
  const remoteMcpCount = cliSec ? cliSec.remote_http_mcp_count : 0;
  const projectSupplyChainCount = cliSec?.project_supply_chain_risks?.length ?? 0;
  const mcpAuditFull = !cliSec
    ? t('risk.telemetry.uninspected')
    : cliMcpOk
      ? t('risk.cliSecurity.mcpOk')
      : unpinnedMcpCount === 0 && remoteMcpCount === 0 && projectSupplyChainCount > 0 && !cliSec.has_custom_hooks_or_helpers
        ? t('risk.cliSecurity.mcpProjectSupplyChain', {count: projectSupplyChainCount})
        : unpinnedMcpCount === 0 && remoteMcpCount === 0 && cliSec.has_custom_hooks_or_helpers
          ? t('risk.cliSecurity.mcpCustomHooks')
          : t('risk.cliSecurity.mcpWarn', {
              unpinned: unpinnedMcpCount,
              remote: remoteMcpCount,
            });

  const showMatrixFeedback =
    (copiedId !== '' && MATRIX_COPY_IDS.has(copiedId)) ||
    (copyError && MATRIX_COPY_IDS.has(copyAttemptId));
  const showMobileFeedback =
    (copiedId !== '' && MOBILE_COPY_IDS.has(copiedId)) ||
    (copyError && MOBILE_COPY_IDS.has(copyAttemptId));
  const showChecklistError = copyError && copyAttemptId === 'paypal-cookie-url';
  const showDialogError =
    copyError && (copyAttemptId === 'strict-route-snippet' || copyAttemptId === 'desktop-fix');

  return (
    <section className="system-page risk-page">
      <header className="cleanup-title risk-header">
        <h1>{t('风控验证')}</h1>
        <div className="risk-header-actions">
          {availableTargets.length > 1 && (
            <div className="risk-pill-tabs" role="tablist" aria-label={t('risk.target.switcherAria')} data-risk-target-switcher>
              {availableTargets.map(opt => {
                const active = opt.key === activeTargetKey;
                const roleLabel =
                  opt.kind === 'active_cli'
                    ? t('risk.target.activeCli')
                    : opt.kind === 'warming_card'
                      ? t('risk.target.warmingCard')
                      : opt.kind === 'cli_identity'
                        ? t('risk.target.cliIdentity')
                        : t('risk.target.currentBrowser');
                const safeLabel = maskDisplayName(opt.label, null, privacyMask) || opt.label;
                const portSuffix = opt.proxy_port ? ` :${opt.proxy_port}` : '';
                return (
                  <button
                    key={opt.key}
                    type="button"
                    role="tab"
                    className="risk-pill-tab"
                    aria-selected={active}
                    disabled={inspecting || probing}
                    data-risk-target-option={opt.key}
                    onClick={() => handleSelectTarget(opt.key)}
                  >
                    {`${roleLabel} · ${safeLabel}${portSuffix}`}
                  </button>
                );
              })}
            </div>
          )}
          <Button
            variant="secondary"
            size="small"
            loading={probing || inspecting}
            disabled={inspecting || probing}
            leftIcon={<Refresh size={14} className={probing || inspecting ? 'spin' : ''} aria-hidden="true" />}
            onClick={() => void runConsistencyProbe()}
          >
            {probing ? t('risk.probing') : probe ? t('risk.reprobe') : t('risk.startProbe')}
          </Button>
        </div>
      </header>

      <div className="risk-content">
        {/* Module 1: Security Posture & 4-Column Telemetry Card */}
        <section className="settings-card risk-posture-card" aria-busy={inspecting || probing}>
          <div className="risk-audit-banner" data-audit-banner={bannerStatus} data-status={bannerStatus} role="status" aria-live="polite">
            <div className="risk-banner-main">
              <span className="risk-status-dot" data-status={bannerStatus} aria-hidden="true">
                {statusSymbol(bannerStatus)}
              </span>
              <div className="risk-banner-copy">
                <strong>{tNativeError(auditTitleKey)}</strong>
                <span>{tNativeError(auditDescKey)}</span>
              </div>
            </div>

            {probe ? (
              <div className="risk-trace-compare">
                <span className="risk-trace-chip">
                  <strong>claude.ai</strong>
                  <span>{probe.claude.country || '—'}</span>
                  <small>{maskIpAddress(probe.claude.ip, privacyMask)}</small>
                </span>
                <span
                  className={`risk-trace-verdict ${comparison === 'same_ip' ? 'ok' : comparison === 'different_country' ? 'fail' : 'pending'}`}
                >
                  {comparison === 'same_ip'
                    ? t('risk.compare.sameIp')
                    : comparison === 'same_country'
                      ? t('risk.compare.sameCountryDiffIp')
                      : comparison === 'different_country'
                        ? t('risk.compare.splitLeak')
                        : t('risk.compare.unknown')}
                </span>
                <span className="risk-trace-chip">
                  <strong>withpersona.com</strong>
                  <span>{probe.persona.country || '—'}</span>
                  <small>{maskIpAddress(probe.persona.ip, privacyMask)}</small>
                </span>
              </div>
            ) : (
              <div className="risk-banner-pills">
                <span className={`settings-meta-pill${staticPassed === staticChecks.length ? ' ok' : ''}`}>
                  {t('risk.group.staticProgress', {passed: staticPassed, total: staticChecks.length})}
                </span>
                <span className="settings-meta-pill">{t('risk.group.probeWaiting')}</span>
              </div>
            )}
          </div>

          <div className="env-telemetry-strip risk-telemetry-strip">
            <div className="env-telemetry-cell risk-telemetry-cell">
              <div className="env-telemetry-head">
                <span className={`env-status-dot${browserDotClass ? ` ${browserDotClass}` : ''}`} aria-hidden="true" />
                <span className="env-telemetry-label">{t('risk.telemetry.targetLabel')}</span>
              </div>
              <strong data-risk-browser-identity={local?.browser_identity?.status} title={browserDisplayName}>
                {browserDisplayName}
              </strong>
              {local?.active_cli_mismatch ? (
                activeTargetKey === 'active_cli' ? (
                  <small className="is-ok" data-browser-owner-scope title={t('risk.target.autoAlignedCli')}>
                    {t('risk.target.autoAlignedCli')}
                  </small>
                ) : (
                  <small className="is-warn" data-browser-owner-scope title={t('risk.target.mismatchSwitchToCli')}>
                    {t('risk.target.mismatchSwitchToCli')}
                  </small>
                )
              ) : (
                <small data-browser-owner-scope title={t('risk.browserOwnerScope')}>
                  {t('risk.browserOwnerScope')}
                </small>
              )}
            </div>

            <div className="env-telemetry-cell risk-telemetry-cell">
              <div className="env-telemetry-head">
                <span className={`env-status-dot${coreDotClass ? ` ${coreDotClass}` : ''}`} aria-hidden="true" />
                <span className="env-telemetry-label">{t('risk.telemetry.coreLabel')}</span>
              </div>
              <strong title={coreSourceValue}>{local ? stripTelemetryPrefix(coreSourceValue) : coreSourceValue}</strong>
              {local?.mihomo.has_telemetry_rules ? (
                <small className="is-ok" data-risk-telemetry-rules="ok" title={t('risk.cliSecurity.telemetryRulesOk')}>
                  {t('risk.cliSecurity.telemetryRulesOk')}
                </small>
              ) : local?.mihomo.detected &&
                local.mihomo.config_source === 'running_core' &&
                local.mihomo.config_source_status === 'confirmed' &&
                local.mihomo.has_telemetry_rules === false ? (
                <small
                  className="is-warn"
                  data-risk-telemetry-rules="missing"
                  title={t('risk.cliSecurity.telemetryRulesMissing')}
                >
                  {t('risk.cliSecurity.telemetryRulesMissing')}
                </small>
              ) : (
                <small title={t('risk.telemetry.telemetryPending')}>{t('risk.telemetry.telemetryPending')}</small>
              )}
              {local?.mihomo.detected && typeof local.mihomo.has_sift_rules === 'boolean' && (
                <small
                  className={local.mihomo.has_sift_rules ? 'is-ok' : 'is-warn'}
                  data-risk-sift-rules={local.mihomo.has_sift_rules ? 'ok' : 'missing'}
                  title={local.mihomo.has_sift_rules ? t('risk.cliSecurity.siftRulesOk') : t('risk.cliSecurity.siftRulesMissing')}
                >
                  {local.mihomo.has_sift_rules ? t('risk.cliSecurity.siftRulesOk') : t('risk.cliSecurity.siftRulesMissing')}
                </small>
              )}
              {local?.mihomo.default_clash_port_7890 && (
                <small
                  className="is-warn"
                  data-risk-clash-port-7890="active"
                  title={t('risk.check.mihomoDnsLeak.defaultClashPort7890')}
                >
                  {t('risk.mihomo.defaultPort7890Warn')}
                </small>
              )}
              {local?.system.global_ipv6_active && (
                <small
                  className="is-warn"
                  data-risk-global-ipv6="active"
                  title={t('risk.check.mihomoDnsLeak.globalIpv6Active')}
                >
                  {t('risk.system.globalIpv6Warn')}
                </small>
              )}
            </div>

            <div className="env-telemetry-cell risk-telemetry-cell">
              <div className="env-telemetry-head">
                <span className={`env-status-dot${cliDotClass ? ` ${cliDotClass}` : ''}`} aria-hidden="true" />
                <span className="env-telemetry-label">{t('risk.telemetry.cliLabel')}</span>
              </div>
              <strong
                data-risk-cli-shield={cliSec ? (cliShieldOk ? 'ok' : 'warn') : undefined}
                title={cliSec && !cliShieldOk ? `${cliShieldFull} — ${t('risk.cliSecurity.shieldWarnHint')}` : cliShieldFull}
              >
                {cliSec ? stripTelemetryPrefix(cliShieldFull) : cliShieldFull}
              </strong>
              <div className="risk-cell-tags">
                {cliSec?.nonessential_traffic_blocked && (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-nonessential="blocked"
                    title={t('risk.cliSecurity.nonessentialBlockedHint')}
                  >
                    {t('risk.cliSecurity.nonessentialBlockedWarn')}
                  </span>
                )}
                {cliSec?.socks5_in_cli_env ? (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-proxy="socks5"
                    title={t('risk.cliSecurity.socks5Hint')}
                  >
                    {t('risk.cliSecurity.socks5Warn')}
                  </span>
                ) : cliSec && !cliSec.proxy_env_complete ? (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-proxy="incomplete"
                    title={t('risk.cliSecurity.proxyEnvIncompleteHint')}
                  >
                    {t('risk.cliSecurity.proxyEnvIncompleteWarn')}
                  </span>
                ) : cliSec ? (
                  <small className="is-ok" title={t('risk.telemetry.cliProxyReady')}>{t('risk.telemetry.cliProxyReady')}</small>
                ) : (
                  <small>—</small>
                )}
                {cliSec?.has_anthropic_base_url && (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-base-url="set"
                    title={t('risk.cliSecurity.anthropicBaseUrlHint')}
                  >
                    {t('risk.cliSecurity.anthropicBaseUrlWarn')}
                  </span>
                )}
                {cliSec?.has_hardcoded_oauth_token && (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-oauth-token="hardcoded"
                    title={t('risk.cliSecurity.hardcodedOauthTokenHint')}
                  >
                    {t('risk.cliSecurity.hardcodedOauthTokenWarn')}
                  </span>
                )}
                {cliSec?.otel_telemetry_exposed && (
                  <span
                    className="risk-inline-warn"
                    data-risk-cli-otel="exposed"
                    title={t('risk.cliSecurity.otelExposedHint')}
                  >
                    {t('risk.cliSecurity.otelExposedWarn')}
                  </span>
                )}
                {hasClaudeDesktopRisk(cliSec) && (
                  <span
                    className="risk-inline-warn"
                    data-risk-claude-desktop={cliSec?.claude_desktop_umber_finch_present ? 'umber-finch' : 'installed'}
                    title={t(
                      cliSec?.claude_desktop_umber_finch_present
                        ? 'risk.cliSecurity.claudeDesktopUmberFinchHint'
                        : 'risk.cliSecurity.claudeDesktopInstalledHint',
                    )}
                  >
                    {t(
                      cliSec?.claude_desktop_umber_finch_present
                        ? 'risk.cliSecurity.claudeDesktopUmberFinchWarn'
                        : 'risk.cliSecurity.claudeDesktopInstalledWarn',
                    )}
                  </span>
                )}
                {cliSec?.project_proxy_conflicts && cliSec.project_proxy_conflicts.length > 0 && (
                  <span
                    className="risk-inline-warn"
                    data-risk-project-proxy-conflicts={cliSec.project_proxy_conflicts.length}
                    title={cliSec.project_proxy_conflicts.map(c => `${c.project_label}/.claude/${c.file_name} (${c.reason})`).join('; ')}
                  >
                    {t('risk.cliSecurity.projectProxyConflictsWarn', {count: cliSec.project_proxy_conflicts.length})}
                  </span>
                )}
                {hasPromptSelfIncrimination(cliSec) && (
                  <span
                    className="risk-inline-warn"
                    data-risk-prompt-self-incrimination={cliSec?.prompt_self_incrimination_flags?.join(',')}
                    title={t('risk.cliSecurity.promptSelfIncriminationHint')}
                  >
                    {t('risk.cliSecurity.promptSelfIncriminationWarn')}
                  </span>
                )}
              </div>
              {cliSec?.non_english_language && (
                <small data-risk-cli-language="non-english" title={t('risk.cliSecurity.languageWarnHint')}>
                  {t('risk.cliSecurity.languageWarnHint')}
                </small>
              )}
              {local?.system.non_english_system_locale && (
                <small data-risk-system-locale="non-english" title={t('risk.cliSecurity.systemLocaleWarnHint')}>
                  {t('risk.cliSecurity.systemLocaleWarnHint')}
                </small>
              )}
            </div>

            <div className="env-telemetry-cell risk-telemetry-cell">
              <div className="env-telemetry-head">
                <span className={`env-status-dot${mcpDotClass ? ` ${mcpDotClass}` : ''}`} aria-hidden="true" />
                <span className="env-telemetry-label">{t('risk.telemetry.mcpLabel')}</span>
              </div>
              <strong data-risk-mcp-audit={cliSec ? (cliMcpOk ? 'ok' : 'warn') : undefined} title={mcpAuditFull}>
                {cliSec ? stripTelemetryPrefix(mcpAuditFull) : mcpAuditFull}
              </strong>
              {projectSupplyChainCount > 0 && (
                <div className="risk-cell-tags">
                  <span
                    className="risk-inline-warn"
                    data-risk-project-supply-chain={projectSupplyChainCount}
                    title={t('risk.cliSecurity.projectSupplyChainHint')}
                  >
                    {t('risk.cliSecurity.projectSupplyChainWarn', {count: projectSupplyChainCount})}
                  </span>
                </div>
              )}
              <small title={t('risk.telemetry.mcpDetail')}>{t('risk.telemetry.mcpDetail')}</small>
            </div>
          </div>

          <div className="risk-scope-footer">
            <strong>{t('risk.workflow.whyTitle')}</strong>
            <span>{t('risk.workflow.whyDesc')}</span>
          </div>

          {(inspectError || probeError) && (
            <div role="alert" className="system-feedback error risk-inline-alert">
              <p>{tNativeError(probeError || inspectError)}</p>
            </div>
          )}

          {cliSec?.project_proxy_conflicts && cliSec.project_proxy_conflicts.length > 0 && (
            <div role="alert" className="system-feedback error risk-inline-alert" data-risk-project-conflicts-list>
              <strong>{t('risk.cliSecurity.projectProxyConflictsTitle')}</strong>
              <p>
                {cliSec.project_proxy_conflicts
                  .map(c => `${c.project_label}/.claude/${c.file_name} [${c.reason}]`)
                  .join(' · ')}
              </p>
            </div>
          )}

          {(cliSec?.has_anthropic_base_url || cliSec?.has_hardcoded_oauth_token || cliSec?.otel_telemetry_exposed) && (
            <div role="alert" className="system-feedback error risk-inline-alert" data-risk-cli-global-supply-chain-alert>
              {cliSec.has_anthropic_base_url && (
                <>
                  <strong>{t('risk.cliSecurity.anthropicBaseUrlWarn')}</strong>
                  <p>{t('risk.cliSecurity.anthropicBaseUrlHint')}</p>
                </>
              )}
              {cliSec.has_hardcoded_oauth_token && (
                <>
                  <strong>{t('risk.cliSecurity.hardcodedOauthTokenWarn')}</strong>
                  <p>{t('risk.cliSecurity.hardcodedOauthTokenHint')}</p>
                </>
              )}
              {cliSec.otel_telemetry_exposed && (
                <>
                  <strong>{t('risk.cliSecurity.otelExposedWarn')}</strong>
                  <p>{t('risk.cliSecurity.otelExposedHint')}</p>
                </>
              )}
            </div>
          )}

          {hasClaudeDesktopRisk(cliSec) && (
            <div role="alert" className="system-feedback error risk-inline-alert" data-risk-claude-desktop-alert>
              <strong>
                {t(
                  cliSec?.claude_desktop_umber_finch_present
                    ? 'risk.cliSecurity.claudeDesktopUmberFinchWarn'
                    : 'risk.cliSecurity.claudeDesktopInstalledWarn',
                )}
              </strong>
              <p>
                {t(
                  cliSec?.claude_desktop_umber_finch_present
                    ? 'risk.cliSecurity.claudeDesktopUmberFinchHint'
                    : 'risk.cliSecurity.claudeDesktopInstalledHint',
                )}
              </p>
            </div>
          )}

          {hasProjectSupplyChainRisks(cliSec) && (
            <div role="alert" className="system-feedback error risk-inline-alert" data-risk-project-supply-chain-alert>
              <strong>{t('risk.cliSecurity.projectSupplyChainTitle')}</strong>
              <p>
                {(cliSec?.project_supply_chain_risks ?? [])
                  .map(risk => {
                    const kindLabels = risk.kinds
                      .map(kind => {
                        const key = PROJECT_SUPPLY_CHAIN_KIND_KEYS[kind];
                        return key ? t(key) : kind;
                      })
                      .join(' / ');
                    return `${risk.project_label}/.claude/settings(.local).json [${kindLabels}]`;
                  })
                  .join(' · ')}{' '}
                — {t('risk.cliSecurity.projectSupplyChainHint')}
              </p>
            </div>
          )}

          {hasPromptSelfIncrimination(cliSec) && (
            <div role="alert" className="system-feedback error risk-inline-alert" data-risk-prompt-self-incrimination-alert>
              <strong>{t('risk.cliSecurity.promptSelfIncriminationTitle')}</strong>
              <p>
                {(cliSec?.prompt_self_incrimination_flags ?? [])
                  .map(flag => {
                    const scopeKey = `risk.cliSecurity.promptSelfIncriminationScope.${flag}`;
                    const translated = tNativeError(scopeKey);
                    return translated !== scopeKey ? translated : flag;
                  })
                  .join(' · ')}{' '}
                — {t('risk.cliSecurity.promptSelfIncriminationHint')}
              </p>
            </div>
          )}
        </section>

        {/* Module 2: Unified 2-Tier Edge-to-Edge 3-Column Hairline Matrix */}
        <div className="settings-group-heading risk-group-heading">
          <div className="risk-group-title-wrap">
            <span className="settings-group-bar" aria-hidden="true" />
            <h2>{t('risk.section.auditTitle')}</h2>
          </div>
        </div>

        <RiskAuditMatrix
          local={local}
          probe={probe}
          staticChecks={staticChecks}
          probeChecks={probeChecks}
          staticPassed={staticPassed}
          probePassed={probePassed}
          privacyMask={privacyMask}
          onNavigate={onNavigate}
          onOpenStrictRouteGuide={() => setStrictRouteGuideOpen(true)}
          desktopYaml={desktopYaml}
          cliSettingsJson={cliSettingsJson}
          desktopFixPrompt={desktopFixPrompt}
          showDesktopYamlPreview={showDesktopYamlPreview}
          showCliSettingsPreview={showCliSettingsPreview}
          onToggleDesktopYamlPreview={() => setShowDesktopYamlPreview(prev => !prev)}
          onToggleCliSettingsPreview={() => setShowCliSettingsPreview(prev => !prev)}
          copiedId={copiedId}
          copyingId={copyingId}
          showMatrixFeedback={showMatrixFeedback}
          copyError={copyError}
          onCopyText={copyText}
        />

        {/* Module 3: Mobile KYC Residential Bridge */}
        <div className="settings-group-heading risk-group-heading">
          <div className="risk-group-title-wrap">
            <span className="settings-group-bar" aria-hidden="true" />
            <h2>{t('risk.section.mobileTitle')}</h2>
          </div>
          <div className="settings-meta-pills">
            <span className="settings-meta-pill ok">{t('risk.security.pillRfc1918')}</span>
            <span className="settings-meta-pill ok">{t('risk.security.pillZeroSecret')}</span>
            <span className="settings-meta-pill">{t('risk.security.pillQuicBlock')}</span>
          </div>
        </div>

        <MobileBridgeCard
          local={local}
          privacyMask={privacyMask}
          bridgeMode={bridgeMode}
          onSelectMode={mode => {
            setModeTouched(true);
            setBridgeMode(mode);
          }}
          client={client}
          onSelectClient={setClient}
          publicOrNoLan={publicOrNoLan}
          lanIp={lanIp}
          onChangeLanIp={value => {
            setLanIpTouched(true);
            setLanIp(value);
          }}
          validLanIp={validLanIp}
          portInput={portInput}
          onChangePortInput={value => {
            setPortTouched(true);
            setPortInput(value);
          }}
          validPort={validPort}
          creds={creds}
          onRotateCreds={() => setCreds(tryBridgeCredentials())}
          bridgeArtifact={bridgeArtifact}
          qrSvg={qrSvg}
          openLanBridgePrompt={openLanBridgePrompt}
          closeLanBridgePrompt={closeLanBridgePrompt}
          standaloneMobilePrompt={standaloneMobilePrompt}
          srHost={srHost}
          srPort={srPort}
          srUser={srUser}
          srPass={srPass}
          onChangeSrHost={setSrHost}
          onChangeSrPort={setSrPort}
          onChangeSrUser={setSrUser}
          onChangeSrPass={setSrPass}
          onClearSrInputs={() => {
            setSrHost('');
            setSrPort('');
            setSrUser('');
            setSrPass('');
          }}
          srStandaloneQrSvg={srStandaloneQrSvg}
          showSrConfText={showSrConfText}
          onToggleSrConfText={() => setShowSrConfText(prev => !prev)}
          srAntiLeakConf={srAntiLeakConf}
          copiedId={copiedId}
          copyingId={copyingId}
          showMobileFeedback={showMobileFeedback}
          copyError={copyError}
          onCopyText={copyText}
          onDownloadTextFile={downloadTextFile}
        />

        {/* Module 4: 6-Step Pre-KYC Flight Checklist */}
        <div className="settings-group-heading risk-group-heading">
          <div className="risk-group-title-wrap">
            <span className="settings-group-bar" aria-hidden="true" />
            <h2>{t('risk.section.checklistTitle')}</h2>
          </div>
          <div className="risk-action-group">
            <span className={`settings-meta-pill${completedSteps === CHECKLIST_STEP_IDS.length ? ' ok' : ''}`}>
              {t('risk.checklist.progress', {done: completedSteps, total: CHECKLIST_STEP_IDS.length})}
            </span>
            {completedSteps > 0 && (
              <Button variant="secondary" size="small" onClick={() => setCheckedSteps({})}>
                {t('risk.action.resetChecklist')}
              </Button>
            )}
          </div>
        </div>

        <PreKycChecklist
          checkedSteps={checkedSteps}
          onToggleStep={(stepId, checked) =>
            setCheckedSteps(prev => ({...prev, [stepId]: checked}))
          }
          targetTimezone={targetTimezone}
          safePort={safePort}
          copiedId={copiedId}
          copyingId={copyingId}
          showChecklistError={showChecklistError}
          onCopyText={copyText}
        />
      </div>

      <AppDialog
        open={strictRouteGuideOpen}
        onOpenChange={setStrictRouteGuideOpen}
        title={t('risk.strictRouteGuide.title')}
        description={t('risk.strictRouteGuide.subtitle')}
        width={620}
        footer={
          <>
            <Button variant="secondary" data-dialog-cancel onClick={() => setStrictRouteGuideOpen(false)}>
              {t('取消')}
            </Button>
            <Button
              variant="secondary"
              data-reverify-strict-route
              disabled={inspecting || probing}
              loading={inspecting}
              leftIcon={<Refresh size={14} className={inspecting ? 'spin' : ''} aria-hidden />}
              onClick={() => void refreshLocalSnapshot()}
            >
              {t('risk.strictRouteGuide.reverify')}
            </Button>
          </>
        }
      >
        <div className="risk-strict-route-guide" data-strict-route-guide>
          <div className="risk-callout">
            <strong>{t('risk.strictRouteGuide.whyNotEnoughTitle')}</strong>
            <span>{t('risk.strictRouteGuide.whyNotEnough')}</span>
          </div>
          <ol className="risk-strict-route-steps">
            <li>{t('risk.strictRouteGuide.step1')}</li>
            <li>{t('risk.strictRouteGuide.step2')}</li>
            <li>{t('risk.strictRouteGuide.step3')}</li>
          </ol>
          <pre className="risk-conf-preview" data-strict-route-snippet>
            {buildMihomoStrictRouteSnippet()}
          </pre>
          <div className="risk-action-group">
            <Button
              variant="secondary"
              size="small"
              data-copy-strict-route-snippet
              disabled={copyingId !== ''}
              leftIcon={copiedId === 'strict-route-snippet' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void copyText('strict-route-snippet', buildMihomoStrictRouteSnippet())}
            >
              {t('risk.strictRouteGuide.copySnippet')}
            </Button>
            <Button
              variant="secondary"
              size="small"
              disabled={copyingId !== ''}
              leftIcon={copiedId === 'desktop-fix' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void copyText('desktop-fix', desktopFixPrompt)}
            >
              {t('risk.action.copyDesktopFix')}
            </Button>
          </div>
          {showDialogError && (
            <p className="risk-copy-feedback error" role="alert">
              {t('network.copyFailed')}
            </p>
          )}
          <p
            className={`risk-strict-route-status ${local?.mihomo.tun_strict_route === true ? 'ok' : 'warn'}`}
            data-strict-route-live-status={local?.mihomo.tun_strict_route === true ? 'ok' : 'pending'}
          >
            {t(
              local?.mihomo.tun_strict_route === true
                ? 'risk.strictRouteGuide.verifiedOk'
                : 'risk.strictRouteGuide.verifiedPending',
            )}
          </p>
        </div>
      </AppDialog>
    </section>
  );
}
