/**
 * [INPUT]: 选中日志条目、活跃时区/隐私开关、封号账号集合、复制/隔离会话/聚焦账号回调。
 * [OUTPUT]: <RequestInspectorDialog /> 单请求详情检查弹窗（含性能摘要、元信息、哈希复制、会话隔离、账号卡片跳转与 Token/费用拆解）。
 * [POS]: request-logs.tsx 子模块；保持全部 data-logs-detail-* 与无障碍弹窗语义 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button} from 'cromma-ui';
import {AppDialog} from '../dialog';
import {useI18n, tNativeError} from '../i18n';
import {maskDisplayName, maskEmailAddress} from '../settings-model';
import {estimateTotalsCostUsd, tokenComposition, type UsageTotals} from '../usage-model';
import {
  formatDurationMs,
  formatLogTimeFull,
  formatPreciseUsd,
  formatTimezoneBadge,
  formatTps,
  resolveSpeedCostMultiplier,
  shortHash,
  type RequestLogEntry,
} from '../request-logs-model';

function entryToTotals(entry: RequestLogEntry): UsageTotals {
  return {
    input_tokens: entry.input_tokens,
    output_tokens: entry.output_tokens,
    cache_creation_tokens: entry.cache_creation_tokens,
    cache_read_tokens: entry.cache_read_tokens,
    total_tokens: entry.total_tokens,
    reasoning_tokens: entry.reasoning_tokens ?? null,
    requests: 1,
  };
}

export interface RequestInspectorDialogProps {
  selectedEntry: RequestLogEntry | null;
  onClose: () => void;
  activeTz: string | null;
  activeTzBadge: string;
  privacyMask: boolean;
  bannedAccountIds: Set<string>;
  copiedId: boolean;
  onCopyHash: (hash: string) => void;
  onFilterSession: (sessionKey: string) => void;
  onFocusAccount?: (accountId: string) => void;
  formatNumber: (value: number | null | undefined, compact?: boolean) => string;
  formatPercent: (value: number | null | undefined) => string;
}

export function RequestInspectorDialog(props: RequestInspectorDialogProps) {
  const {
    selectedEntry,
    onClose,
    activeTz,
    activeTzBadge,
    privacyMask,
    bannedAccountIds,
    copiedId,
    onCopyHash,
    onFilterSession,
    onFocusAccount,
    formatNumber,
    formatPercent,
  } = props;
  const {t, locale} = useI18n();

  const sourceLabel = (entry: RequestLogEntry) => {
    if (entry.source_kind === 'slot' && entry.sidechain) {
      return `${t('logs.sourceSlot')} · ${t('logs.sourceSubagent')}`;
    }
    if (entry.source_kind === 'slot') return t('logs.sourceSlot');
    if (entry.sidechain) return t('logs.sourceSubagent');
    return t('logs.sourceMain');
  };

  const stopReasonLabel = (raw: string) => {
    if (!raw) return '—';
    const key = `logs.stopReason.${raw}`;
    const translated = tNativeError(key);
    return translated === key ? raw : translated;
  };

  const selectedCostBreakdown = selectedEntry
    ? (() => {
        const base = estimateTotalsCostUsd(entryToTotals(selectedEntry), selectedEntry.model);
        const mult = resolveSpeedCostMultiplier(selectedEntry.model, selectedEntry.speed);
        return {
          ...base,
          inputCostUsd: base.inputCostUsd * mult,
          outputCostUsd: base.outputCostUsd * mult,
          cacheWriteCostUsd: base.cacheWriteCostUsd * mult,
          cacheReadCostUsd: base.cacheReadCostUsd * mult,
          costUsd: base.costUsd * mult,
          cacheSavingsUsd: base.cacheSavingsUsd * mult,
        };
      })()
    : null;
  const selectedParts = selectedEntry ? tokenComposition(entryToTotals(selectedEntry)) : [];
  const selectedTotalThroughput =
    selectedEntry && selectedEntry.duration_ms && selectedEntry.duration_ms >= 100
      ? selectedEntry.total_tokens / (selectedEntry.duration_ms / 1000)
      : null;
  const selectedEndTzBadge = selectedEntry ? formatTimezoneBadge(activeTz, selectedEntry.ts_ms) : activeTzBadge;
  const selectedStartMs =
    selectedEntry && selectedEntry.duration_ms != null
      ? Math.max(0, selectedEntry.ts_ms - selectedEntry.duration_ms)
      : null;
  const selectedStartTzBadge =
    selectedStartMs != null ? formatTimezoneBadge(activeTz, selectedStartMs) : null;

  return (
    <AppDialog
      open={selectedEntry !== null}
      onOpenChange={open => {
        if (!open) onClose();
      }}
      title={t('logs.detailTitle')}
      description={
        selectedEntry
          ? `${selectedEntry.model === 'unknown' ? t('usage.unknownModel') : selectedEntry.model} · ${formatLogTimeFull(selectedEntry.ts_ms, locale === 'en' ? 'en' : 'zh', activeTz, selectedEntry.ts_precise !== false)} ${selectedEndTzBadge}`
          : undefined
      }
      width={620}
      footer={
        <Button variant="secondary" onClick={onClose}>
          {t('关闭弹窗')}
        </Button>
      }
    >
      {selectedEntry && (
        <div className="logs-detail-grid">
          <div className="logs-detail-perf">
            <div className="logs-detail-perf-card">
              <span>{t('usage.estimatedCost')}</span>
              <strong>{formatPreciseUsd(selectedEntry.estimated_cost_usd)}</strong>
            </div>
            <div className="logs-detail-perf-card">
              <span>{t('logs.colTps')}</span>
              <strong>{formatTps(selectedEntry.tps)}</strong>
            </div>
            <div className="logs-detail-perf-card">
              <span>{t('logs.colDuration')}</span>
              <strong>{formatDurationMs(selectedEntry.duration_ms)}</strong>
            </div>
            <div className="logs-detail-perf-card">
              <span>{t('usage.cacheHit')}</span>
              <strong>{formatPercent(selectedEntry.cache_hit_rate)}</strong>
            </div>
          </div>

          <div className="logs-detail-meta">
            <div className="logs-detail-field">
              <span>{t('logs.detailEndTime')}</span>
              <div className="logs-detail-field-row">
                <strong className="logs-detail-mono">
                  {formatLogTimeFull(
                    selectedEntry.ts_ms,
                    locale === 'en' ? 'en' : 'zh',
                    activeTz,
                    selectedEntry.ts_precise !== false,
                  )}
                </strong>
                <span className="logs-tz-badge">{selectedEndTzBadge}</span>
              </div>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailStartTime')}</span>
              <div className="logs-detail-field-row">
                <strong
                  className="logs-detail-mono"
                  title={selectedEntry.ts_precise === false ? t('logs.legacyTimingHint') : undefined}
                >
                  {selectedStartMs != null
                    ? formatLogTimeFull(
                        selectedStartMs,
                        locale === 'en' ? 'en' : 'zh',
                        activeTz,
                        selectedEntry.ts_precise !== false,
                      )
                    : '—'}
                </strong>
                {selectedStartTzBadge && (
                  <span className="logs-tz-badge">{selectedStartTzBadge}</span>
                )}
              </div>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailRequestHash')}</span>
              <div className="logs-detail-field-row">
                <strong className="logs-detail-mono">{shortHash(selectedEntry.event_key, 12)}</strong>
                <button
                  type="button"
                  className="logs-detail-link-btn"
                  onClick={() => onCopyHash(selectedEntry.event_key)}
                >
                  {t(copiedId ? 'logs.copied' : 'logs.copyHash')}
                </button>
              </div>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailSessionHash')}</span>
              <div className="logs-detail-field-row">
                <strong className="logs-detail-mono">
                  {selectedEntry.session_key ? shortHash(selectedEntry.session_key, 12) : '—'}
                </strong>
                {selectedEntry.session_key && (
                  <button
                    type="button"
                    className="logs-detail-link-btn"
                    onClick={() => {
                      const targetKey = selectedEntry.session_key!;
                      onFilterSession(targetKey);
                      onClose();
                    }}
                  >
                    {t('logs.filterThisSession')}
                  </button>
                )}
              </div>
            </div>

            <div className="logs-detail-field">
              <span>{t('usage.account')}</span>
              <div className="logs-detail-field-row">
                <strong title={privacyMask ? undefined : selectedEntry.account_name ?? undefined}>
                  {selectedEntry.account_name
                    ? maskDisplayName(
                        selectedEntry.account_name,
                        selectedEntry.account_email ?? null,
                        privacyMask,
                      )
                    : t('logs.unattributed')}
                </strong>
                {(selectedEntry.account_banned ||
                  (selectedEntry.account_id && bannedAccountIds.has(selectedEntry.account_id))) && (
                  <span className="usage-banned-pill" data-logs-detail-account-banned>
                    {t('identities.ban.badge')}
                  </span>
                )}
                {selectedEntry.account_id && onFocusAccount && (
                  <button
                    type="button"
                    className="logs-detail-link-btn"
                    onClick={() => {
                      const targetId = selectedEntry.account_id!;
                      onClose();
                      onFocusAccount(targetId);
                    }}
                  >
                    {t('usage.focusCardBtn')}
                  </button>
                )}
              </div>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailAccountEmail')}</span>
              <strong title={privacyMask ? undefined : selectedEntry.account_email ?? undefined}>
                {selectedEntry.account_email
                  ? maskEmailAddress(selectedEntry.account_email, privacyMask)
                  : '—'}
              </strong>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailSource')}</span>
              <strong>{sourceLabel(selectedEntry)}</strong>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailStopReason')}</span>
              <strong className="logs-detail-mono">{stopReasonLabel(selectedEntry.stop_reason)}</strong>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailEffortSpeed')}</span>
              <strong>
                {[selectedEntry.effort || '—', selectedEntry.speed || 'standard'].join(' / ')}
              </strong>
            </div>

            <div className="logs-detail-field">
              <span>{t('logs.detailToolsThroughput')}</span>
              <strong>
                {t('logs.toolsBadge', {count: selectedEntry.tool_count})}
                {selectedTotalThroughput != null ? ` · ${formatTps(selectedTotalThroughput)}` : ''}
              </strong>
            </div>
          </div>

          {!selectedEntry.account_id && (
            <p className="logs-detail-note" role="note">
              {t('logs.unattributedNote')}
            </p>
          )}
          {selectedEntry.ts_precise === false && (
            <p className="logs-detail-note" role="note">
              {t('logs.legacyTimingHint')}
            </p>
          )}

          <div className="logs-detail-tokens">
            <div className="logs-detail-tokens-head">
              <span>
                {t('usage.total')}: {formatNumber(selectedEntry.total_tokens)}
              </span>
              <span>
                {t('logs.kpiCacheSaved', {cost: formatPreciseUsd(selectedEntry.cache_savings_usd)})}
              </span>
            </div>
            <div className="usage-composition-track" aria-hidden="true">
              {selectedParts.map(part => (
                <span
                  key={part.kind}
                  data-token-kind={part.kind}
                  style={{width: `${Math.min(100, part.share * 100)}%`}}
                />
              ))}
            </div>
            <div className="logs-detail-tokens-grid">
              <div className="logs-detail-bucket" data-token-kind="input">
                <span><i aria-hidden="true" />{t('usage.input')}</span>
                <strong>
                  {formatNumber(selectedEntry.input_tokens)}
                  {selectedCostBreakdown && (
                    <small>{formatPreciseUsd(selectedCostBreakdown.inputCostUsd)}</small>
                  )}
                </strong>
              </div>
              <div className="logs-detail-bucket" data-token-kind="output">
                <span><i aria-hidden="true" />{t('usage.output')}</span>
                <strong>
                  {formatNumber(selectedEntry.output_tokens)}
                  {selectedCostBreakdown && (
                    <small>{formatPreciseUsd(selectedCostBreakdown.outputCostUsd)}</small>
                  )}
                </strong>
              </div>
              <div className="logs-detail-bucket" data-token-kind="cacheWrite">
                <span><i aria-hidden="true" />{t('usage.cacheWrite')}</span>
                <strong>
                  {formatNumber(selectedEntry.cache_creation_tokens)}
                  {selectedCostBreakdown && (
                    <small>{formatPreciseUsd(selectedCostBreakdown.cacheWriteCostUsd)}</small>
                  )}
                </strong>
              </div>
              <div className="logs-detail-bucket" data-token-kind="cacheRead">
                <span><i aria-hidden="true" />{t('usage.cacheRead')}</span>
                <strong>
                  {formatNumber(selectedEntry.cache_read_tokens)}
                  {selectedCostBreakdown && (
                    <small>{formatPreciseUsd(selectedCostBreakdown.cacheReadCostUsd)}</small>
                  )}
                </strong>
              </div>
            </div>
          </div>
        </div>
      )}
    </AppDialog>
  );
}
