/**
 * [INPUT]: 静态与动态核验项列表、本地环境快照、一致性探针结果、预览开关与修复复制回调。
 * [OUTPUT]: <RiskAuditMatrix /> 模块二双层三列核验矩阵（含全景远端 DNS、同出口集群与多槽位验纯的 CLI/养号卡清晰双语标签格式化及桌面 YAML / CLI settings JSON 预览）。
 * [POS]: risk-verification.tsx 子模块；保持全部 data-audit-group、data-risk-* 与修复栏按钮行为 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button} from 'cromma-ui';
import {CheckTickCircle} from 'cromma-ui/pika';
import {useI18n, tNativeError, translate} from '../i18n';
import type {Page} from '../navigation';
import {
  maskIpAddress,
  parseRiskSlotLabel,
  type ConsistencyProbeReport,
  type LocalRiskSnapshot,
  type RiskCheckItem,
  type RiskCheckStatus,
} from '../risk-model';

export function statusSymbol(status: RiskCheckStatus): string {
  if (status === 'ok') return '✓';
  if (status === 'warn') return '!';
  if (status === 'fail') return '×';
  return '·';
}

function stripHeadingIndexPrefix(title: string): string {
  return title.replace(/^(?:[①②③④⑤⑥]|\d+[.)、])\s*/, '');
}

export interface RiskAuditMatrixProps {
  local: LocalRiskSnapshot | null;
  probe: ConsistencyProbeReport | null;
  staticChecks: RiskCheckItem[];
  probeChecks: RiskCheckItem[];
  staticPassed: number;
  probePassed: number;
  privacyMask: boolean;
  onNavigate?: (page: Page) => void;
  onOpenStrictRouteGuide: () => void;
  desktopYaml: {filename: string; configText: string};
  cliSettingsJson: {filename: string; configText: string};
  desktopFixPrompt: string;
  showDesktopYamlPreview: boolean;
  showCliSettingsPreview: boolean;
  onToggleDesktopYamlPreview: () => void;
  onToggleCliSettingsPreview: () => void;
  copiedId: string;
  copyingId: string;
  showMatrixFeedback: boolean;
  copyError: boolean;
  onCopyText: (id: string, value: string) => Promise<void>;
}

export function RiskAuditMatrix(props: RiskAuditMatrixProps) {
  const {
    local,
    probe,
    staticChecks,
    probeChecks,
    staticPassed,
    probePassed,
    privacyMask,
    onNavigate,
    onOpenStrictRouteGuide,
    desktopYaml,
    cliSettingsJson,
    desktopFixPrompt,
    showDesktopYamlPreview,
    showCliSettingsPreview,
    onToggleDesktopYamlPreview,
    onToggleCliSettingsPreview,
    copiedId,
    copyingId,
    showMatrixFeedback,
    copyError,
    onCopyText,
  } = props;
  const {t, locale} = useI18n();
  const formatSlotLabel = (raw: string): string => {
    const parsed = parseRiskSlotLabel(raw);
    if (parsed.kind === 'cli_current') return t('risk.panoramic.slotLabelCliCurrent');
    if (parsed.kind === 'cli') return t('risk.panoramic.slotLabelCli', {index: parsed.index});
    if (parsed.kind === 'cli_browser') return t('risk.panoramic.slotLabelCliBrowser', {index: parsed.index});
    if (parsed.kind === 'warming') return t('risk.panoramic.slotLabelWarming', {index: parsed.index});
    return parsed.raw;
  };

  return (
    <section className="settings-card risk-matrix-card">
      <div className="risk-matrix-head" data-audit-group="static">
        <strong className="risk-subhead-title">{stripHeadingIndexPrefix(t('risk.group.staticTitle'))}</strong>
        <span className={`settings-meta-pill${staticPassed === staticChecks.length ? ' ok' : ''}`}>
          {t('risk.group.staticProgress', {passed: staticPassed, total: staticChecks.length})}
        </span>
      </div>
      <div className="risk-checks-grid risk-grid-3">
        {staticChecks.map(item => (
          <article key={item.id} className="risk-check-item" data-status={item.status}>
            <span className="risk-status-dot" data-status={item.status} aria-hidden="true">
              {statusSymbol(item.status)}
            </span>
            <div className="risk-check-body">
              <strong>{tNativeError(item.titleKey)}</strong>
              <p>{translate(item.summaryKey, item.summaryParams, locale)}</p>
              {item.detailKeys?.map(key => <p key={key}>{translate(key, item.summaryParams, locale)}</p>)}
            </div>
          </article>
        ))}
      </div>

      <div className="risk-matrix-head" data-audit-group="probe">
        <strong className="risk-subhead-title">{stripHeadingIndexPrefix(t('risk.group.probeTitle'))}</strong>
        <span className={`settings-meta-pill${probe && probePassed === probeChecks.length ? ' ok' : ''}`}>
          {probe ? t('risk.group.probeProgress', {passed: probePassed, total: probeChecks.length}) : t('risk.group.probeWaiting')}
        </span>
      </div>
      <div className="risk-checks-grid risk-grid-3">
        {probeChecks.map(item => (
          <article key={item.id} className="risk-check-item" data-status={item.status}>
            <span className="risk-status-dot" data-status={item.status} aria-hidden="true">
              {statusSymbol(item.status)}
            </span>
            <div className="risk-check-body">
              <strong>{tNativeError(item.titleKey)}</strong>
              <p>{translate(item.summaryKey, item.summaryParams, locale)}</p>
              {item.detailKeys?.map(key => <p key={key}>{translate(key, item.summaryParams, locale)}</p>)}
            </div>
          </article>
        ))}
      </div>

      {probe && (probe.dns_resolver?.checked || !!probe.slot_audits?.length || !!probe.exit_clusters?.length || !!probe.slot_audit_omitted) && (
        <div className="risk-panoramic-audit" data-risk-panoramic-audit>
          <strong className="risk-panoramic-title">{t('risk.panoramic.title')}</strong>
          {probe.dns_resolver?.checked && (
            <p
              className="risk-panoramic-dns"
              data-risk-dns-resolver={
                probe.dns_resolver.leaked_restricted_region
                  ? 'fail'
                  : probe.dns_resolver.error
                    ? 'warn'
                    : 'ok'
              }
            >
              {t('risk.panoramic.dnsResolverLabel')}{' '}
              {probe.dns_resolver.leaked_restricted_region
                ? t('risk.panoramic.dnsResolverLeaked', {country: probe.dns_resolver.resolver_country || '?'})
                : probe.dns_resolver.error
                  ? t('risk.panoramic.dnsResolverFallback', {country: probe.dns_resolver.resolver_country || '?'})
                  : t('risk.panoramic.dnsResolverOk', {country: probe.dns_resolver.resolver_country || '?'})}
              {probe.dns_resolver.resolver_geo ? ` (${probe.dns_resolver.resolver_geo})` : ''}
              {probe.dns_resolver.resolver_ip ? ` · ${maskIpAddress(probe.dns_resolver.resolver_ip, privacyMask)}` : ''}
            </p>
          )}
          {!!probe.exit_clusters?.length && (
            <section className="risk-exit-clusters" aria-label={t('risk.panoramic.exitClustersTitle')} data-risk-exit-clusters>
              <strong>{t('risk.panoramic.exitClustersTitle')}</strong>
              <ul>
                {probe.exit_clusters.map(cluster => (
                  <li key={cluster.kind + ':' + cluster.value}>
                    <strong>
                      {t(cluster.kind === 'same_ip' ? 'risk.panoramic.sameExitIp' : 'risk.panoramic.sameExitSubnet', {
                        value: maskIpAddress(cluster.value, privacyMask) + (privacyMask && cluster.kind === 'same_subnet24' ? '/24' : ''),
                      })}
                    </strong>
                    <span>{[cluster.asns.join(', '), cluster.slot_labels.map(formatSlotLabel).join(' · ')].filter(Boolean).join(' · ')}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {!!probe.slot_audit_omitted && (
            <p className="risk-inline-warn">{t('risk.panoramic.slotAuditsOmitted', {count: probe.slot_audit_omitted})}</p>
          )}
          {probe.slot_audits && probe.slot_audits.length > 0 && (
            <div className="risk-panoramic-slots" data-risk-slot-audits>
              <small>{t('risk.panoramic.slotAuditsTitle', {count: probe.slot_audits.length})}</small>
              <ul>
                {probe.slot_audits.map(slot => (
                  <li
                    key={`${slot.slot_label}:${slot.proxy_port ?? 'direct'}`}
                    data-slot-audit-status={!slot.ok ? 'fail' : !slot.purity_risk ? 'ok' : slot.purity_risk === 'unverified' ? 'warn' : 'fail'}
                  >
                    <code>{(slot.slot_labels?.length ? slot.slot_labels : [slot.slot_label]).map(formatSlotLabel).join(' / ')}</code>
                    {slot.proxy_port ? ` :${slot.proxy_port}` : ''} ·{' '}
                    {slot.ok ? (
                      <>
                        {slot.country || '?'}{slot.city ? `/${slot.city}` : ''} · {maskIpAddress(slot.ip, privacyMask)} ·{' '}
                        {slot.asn || slot.isp || '—'}{slot.rir ? ` (${slot.rir})` : ''} ·{' '}
                        {!slot.purity_risk
                          ? t('risk.panoramic.slotStatusOk')
                          : slot.purity_risk === 'unverified'
                            ? t('risk.panoramic.slotStatusUnverified')
                            : t('risk.panoramic.slotStatusRisk', {reason: slot.purity_risk})}
                      </>
                    ) : (
                      `${t('risk.panoramic.slotStatusFailed')} (${slot.error || 'error'})`
                    )}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}

      <div className="risk-remediation-bar">
        <p>{t('risk.audit.remediationHint')}</p>
        <div className="risk-action-group">
          {local && !local.browser.remote_dns_locked && onNavigate && (
            <Button variant="secondary" size="small" onClick={() => onNavigate('browser')}>
              {t('risk.action.openBrowserSettings')}
            </Button>
          )}
          {local?.mihomo.tun_enabled === true && local?.mihomo.tun_strict_route === false && (
            <Button
              variant="secondary"
              size="small"
              data-open-strict-route-guide
              onClick={onOpenStrictRouteGuide}
            >
              {t('risk.action.openStrictRouteGuide')}
            </Button>
          )}
          <Button
            variant="secondary"
            size="small"
            onClick={onToggleDesktopYamlPreview}
          >
            {showDesktopYamlPreview ? t('risk.action.hideDesktopYaml') : t('risk.action.showDesktopYaml')}
          </Button>
          <Button
            variant="secondary"
            size="small"
            onClick={onToggleCliSettingsPreview}
          >
            {showCliSettingsPreview ? t('risk.action.hideCliSettingsJson') : t('risk.action.showCliSettingsJson')}
          </Button>
          <Button
            variant="secondary"
            size="small"
            disabled={copyingId !== ''}
            leftIcon={copiedId === 'desktop-fix' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
            onClick={() => void onCopyText('desktop-fix', desktopFixPrompt)}
          >
            {t('risk.action.copyDesktopFix')}
          </Button>
        </div>
      </div>

      {showMatrixFeedback && (
        <p className={`risk-copy-feedback${copyError ? ' error' : ''}`} role={copyError ? 'alert' : 'status'}>
          {copyError ? t('network.copyFailed') : t('risk.feedback.copied')}
        </p>
      )}

      {showDesktopYamlPreview && (
        <div className="risk-conf-preview-wrap">
          <div className="risk-conf-preview-head">
            <strong>{desktopYaml.filename}</strong>
            <Button
              variant="secondary"
              size="small"
              disabled={copyingId !== ''}
              leftIcon={copiedId === 'desktop-yaml' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void onCopyText('desktop-yaml', desktopYaml.configText)}
            >
              {t('risk.action.copyDesktopYaml')}
            </Button>
          </div>
          <pre className="risk-conf-preview">{desktopYaml.configText}</pre>
        </div>
      )}

      {showCliSettingsPreview && (
        <div className="risk-conf-preview-wrap">
          <div className="risk-conf-preview-head">
            <strong>{cliSettingsJson.filename}</strong>
            <Button
              variant="secondary"
              size="small"
              disabled={copyingId !== ''}
              leftIcon={copiedId === 'cli-settings-json' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void onCopyText('cli-settings-json', cliSettingsJson.configText)}
            >
              {t('risk.action.copyCliSettingsJson')}
            </Button>
          </div>
          <p className="risk-remediation-hint">{t('risk.audit.cliSettingsMergeHint')}</p>
          <pre className="risk-conf-preview">{cliSettingsJson.configText}</pre>
        </div>
      )}
    </section>
  );
}
