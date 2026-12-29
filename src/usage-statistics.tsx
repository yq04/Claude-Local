/**
 * [INPUT]: Native numeric usage aggregates, shared locale and display/privacy preferences.
 * [OUTPUT]: Token-first overview with four-part composition and per-bucket USD cost, per-request token/cost telemetry, top-aligned 2x2 equivalent API USD cost & per-session efficiency cards with atomic nowrap sub-items, compact label-fit account filter, one-click Retina Token consumption screenshots (overview & trend) plus export menu, full model distribution with aligned 2x2 micro-metric stats and effort popovers, balanced centered per-account breakdown (two-line account cell with plan tier, Subscription ROI multiplier & live slot badge; centered total tokens, output, Est. API cost, cache hit rate & dedicated card quick-jump column) & concise earlier-log scope summary, and responsive trend/data views.
 * [POS]: Local statistics page; sequential 30-second visible-page/manual refresh with a per-query session snapshot cache (instant revisit, background revalidation), no credential or conversation-body access.
 * [PROTOCOL]: Update this header and src/CLAUDE.md with changes.
 */
import {useEffect, useRef, useState, type ReactNode} from 'react';
import {invokeCommand} from './ipc/client';
import {DropdownMenu} from 'radix-ui';
import {Button, Disclosure, Select, Tabs} from 'cromma-ui';
import {Refresh} from 'cromma-ui/pika';
import {useI18n, tNativeError, type I18nKeyNoParams} from './i18n';
import {usePageRefresh} from './app-events';
import {maskDisplayName, maskEmailAddress, usePreferences} from './settings-model';
import {normalizePlanSlug} from './smart-relay-model';
import {
  cacheHitRate,
  computeSubscriptionRoi,
  dailySeries,
  detectModelFamily,
  estimateSnapshotCostUsd,
  estimateTotalsCostUsd,
  formatTurnsPerSession,
  formatUsageNumber,
  formatUsagePeakBucketLabel,
  formatUsdCost,
  sortUsageEfforts,
  sortUsageModels,
  summarizeSessionEfficiency,
  summarizeUsageTrend,
  tokenComposition,
  type UsageCostEstimate,
  type UsagePeriod,
  type UsageSnapshot,
  type UsageTotals,
} from './usage-model';
import {UsageTrend} from './usage-trend';
import {UsageTrendTable} from './usage-table';
import {buildUsageTsv, formatUsageMarkdownSummary} from './usage-export';
import {captureUsageScreenshot, type UsageScreenshotAction, type UsageScreenshotMode} from './usage-screenshot';
import {formatTimezoneContext, getDstDayType, maskAccountLabel} from './usage-attribution';

const periods: readonly [UsagePeriod, I18nKeyNoParams][] = [['today', 'usage.today'], ['yesterday', 'usage.yesterday'], ['week', 'usage.week'], ['month', 'usage.month'], ['all', 'usage.allTime']];
const warningKeys: Record<string, I18nKeyNoParams> = {
  partial_scan: 'usage.warning.partial', invalid_records: 'usage.warning.invalid',
  weak_ids: 'usage.warning.weak',
};

/**
 * Session-lifetime snapshot cache keyed by query (period/account/timezone). Revisiting the
 * page or switching periods paints the last native aggregate instantly while the same query
 * revalidates in the background; it never substitutes one query's data for another.
 */
const snapshotCache = new Map<string, UsageSnapshot>();
const SNAPSHOT_CACHE_LIMIT = 24;
function rememberSnapshot(key: string, value: UsageSnapshot) {
  if (!snapshotCache.has(key) && snapshotCache.size >= SNAPSHOT_CACHE_LIMIT) {
    const oldest = snapshotCache.keys().next().value;
    if (oldest !== undefined) snapshotCache.delete(oldest);
  }
  snapshotCache.delete(key);
  snapshotCache.set(key, value);
}

function GroupTitle({children, aside}: {children: ReactNode; aside?: ReactNode}) {
  return <div className="settings-group-heading usage-group-heading"><span className="settings-group-bar" aria-hidden="true" /><h2>{children}</h2>{aside && <span className="usage-section-caption">{aside}</span>}</div>;
}

function MetricGlyph({kind}: {kind: 'total' | 'cost' | 'session' | 'cache' | 'pace'}) {
  return <span className="usage-metric-icon" aria-hidden="true"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
    {kind === 'total' ? (
      <><path d="m12 3 8 4-8 4-8-4 8-4Z" /><path d="m4 12 8 4 8-4M4 17l8 4 8-4" /></>
    ) : kind === 'cost' ? (
      <><circle cx="12" cy="12" r="9" /><path d="M14.8 9.2a2.6 2.6 0 0 0-2.4-1.4h-1c-1.3 0-2.3.8-2.3 2s1 1.8 2.3 2.1l1.2.3c1.4.3 2.4 1 2.4 2.2 0 1.2-1.1 2.1-2.5 2.1h-1a2.7 2.7 0 0 1-2.5-1.5M12 6.2v11.6" /></>
    ) : kind === 'session' ? (
      <><rect x="3.5" y="4.5" width="17" height="15" rx="3" /><path d="m8 10 2.5 2L8 14M12.5 14H16" /></>
    ) : kind === 'pace' ? (
      <><path d="M3 12h4l2.6-6 4.8 12 2.6-6H21" /></>
    ) : (
      <><ellipse cx="12" cy="5" rx="7" ry="3" /><path d="M5 5v14c0 4 14 4 14 0V5M5 12c0 4 14 4 14 0" /></>
    )}
  </svg></span>;
}

function TokenComposition({
  totals,
  details = false,
  costSummary,
}: {
  totals: UsageTotals;
  details?: boolean;
  costSummary?: UsageCostEstimate;
}) {
  const {t, locale} = useI18n();
  const parts = tokenComposition(totals);
  const number = (value: number, compact = false) => formatUsageNumber(value, locale, compact);
  const share = (tokens: number, value: number) => {
    if (tokens > 0 && value > 0 && value < 0.001) return '<0.1%';
    if (value > 0.999 && value < 1) return '99.9%';
    return new Intl.NumberFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {style: 'percent', maximumFractionDigits: 1}).format(value);
  };
  const bucketCostUsd: Record<string, number | undefined> = costSummary
    ? {
        input: costSummary.inputCostUsd,
        output: costSummary.outputCostUsd,
        cacheWrite: costSummary.cacheWriteCostUsd,
        cacheRead: costSummary.cacheReadCostUsd,
      }
    : {};
  const tokenKindKeys: Record<typeof parts[number]['kind'], 'usage.input' | 'usage.output' | 'usage.cacheWrite' | 'usage.cacheRead'> = {
    input: 'usage.input',
    output: 'usage.output',
    cacheWrite: 'usage.cacheWrite',
    cacheRead: 'usage.cacheRead',
  };
  const description = parts.map(part => `${t(tokenKindKeys[part.kind])}: ${number(part.tokens)} (${share(part.tokens, part.share)})`).join(' · ');
  return <div className={`usage-composition${details ? ' has-details' : ''}`}>
    <div className="usage-composition-track" role="img" aria-label={`${t('usage.composition')}: ${description}`} title={description}>
      {parts.map(part => <span key={part.kind} data-token-kind={part.kind} style={{width: `${Math.min(100, part.share * 100)}%`}} />)}
    </div>
    {details && <dl className="usage-composition-details">{parts.map(part => {
      const partCost = bucketCostUsd[part.kind];
      return <div key={part.kind} data-token-kind={part.kind}>
        <dt><span className="usage-comp-label"><i aria-hidden="true" />{t(tokenKindKeys[part.kind])}</span><em className="usage-comp-share">{share(part.tokens, part.share)}</em></dt>
        <dd title={number(part.tokens)}><strong>{number(part.tokens, true)}</strong>{partCost != null && <small className="usage-comp-cost" title={formatUsdCost(partCost)}>≈ {formatUsdCost(partCost, true)}</small>}</dd>
      </div>;
    })}</dl>}
  </div>;
}

type AccountSortField = 'total_tokens' | 'output' | 'cost' | 'cache_hit';

export function UsageStatisticsPanel({onFocusAccount}: {onFocusAccount?: (accountId: string) => void} = {}) {
  const {t, locale} = useI18n();
  const prefs = usePreferences();
  const [period, setPeriod] = useState<UsagePeriod>('all');
  const [account, setAccount] = useState('all');
  const [trendView, setTrendView] = useState<'chart' | 'data'>('chart');
  const [accountSortBy, setAccountSortBy] = useState<AccountSortField>('total_tokens');
  const [accountSortDir, setAccountSortDir] = useState<'desc' | 'asc'>('desc');
  const [revision, setRevision] = useState(0);
  const [result, setResult] = useState<{key: string; value: UsageSnapshot} | null>(null);
  const [status, setStatus] = useState<{key: string; busy: boolean; error: string}>({key: '', busy: true, error: ''});
  const [exportStatus, setExportStatus] = useState('');
  const [snapDone, setSnapDone] = useState<UsageScreenshotMode | null>(null);
  const snapTimerRef = useRef<number | null>(null);
  useEffect(() => () => { if (snapTimerRef.current) window.clearTimeout(snapTimerRef.current); }, []);
  const timezone = (() => { try { const value = Intl.DateTimeFormat().resolvedOptions().timeZone; new Intl.DateTimeFormat('en', {timeZone: value}); return value; } catch { return ''; } })();
  const queryKey = `${period}:${account}:${timezone || `offset:${-new Date().getTimezoneOffset()}`}`;
  const snapshot = result?.key === queryKey ? result.value : snapshotCache.get(queryKey) ?? null;
  const busy = status.key !== queryKey || status.busy;
  const error = status.key === queryKey ? status.error : '';
  usePageRefresh(() => { if (!busy) setRevision(value => value + 1); });
  const num = (value: number | null | undefined, compact = false) => formatUsageNumber(value, locale, compact);
  const percent = (value: number | null) => value == null ? '—' : new Intl.NumberFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {style: 'percent', maximumFractionDigits: 1}).format(value);
  const sharePercent = (tokens: number, totalTokens?: number | null) => {
    if (!totalTokens || totalTokens <= 0 || tokens <= 0) return percent(0);
    const ratio = tokens / totalTokens;
    if (ratio > 0 && ratio < 0.001) return '<0.1%';
    if (ratio > 0.999 && ratio < 1) return '99.9%';
    return percent(ratio);
  };

  useEffect(() => {
    let live = true;
    let reading = false;
    let timer: number | undefined;
    const isVisible = () => document.visibilityState !== 'hidden';
    const refresh = async () => {
      window.clearTimeout(timer);
      if (!live || reading || !isVisible()) return;
      reading = true;
      setStatus({key: queryKey, busy: true, error: ''});
      try {
        const args = {period, accountId: account === 'all' ? null : account, offsetMinutes: -new Date().getTimezoneOffset(), ...(timezone ? {timezone} : {})};
        const value = await invokeCommand<'usage_statistics_read', UsageSnapshot>('usage_statistics_read', args);
        if (value) rememberSnapshot(queryKey, value);
        if (live) {setResult({key: queryKey, value}); setStatus({key: queryKey, busy: false, error: ''});}
      } catch (reason) {
        if (live) setStatus({key: queryKey, busy: false, error: String(reason)});
      } finally {
        reading = false;
        if (live && isVisible()) timer = window.setTimeout(() => { void refresh(); }, 30_000);
      }
    };
    const visibilityChanged = () => {
      window.clearTimeout(timer);
      if (document.visibilityState !== 'hidden') void refresh();
    };
    void refresh();
    document.addEventListener('visibilitychange', visibilityChanged);
    return () => { live = false; window.clearTimeout(timer); document.removeEventListener('visibilitychange', visibilityChanged); };
  }, [period, account, revision, queryKey, timezone]);

  const totals = snapshot?.totals;
  const accounts = snapshot?.accounts ?? [];
  const days = dailySeries(snapshot?.daily ?? [], period, snapshot ? new Date(snapshot.generated_at * 1000) : new Date(), snapshot?.generated_at);
  const models = sortUsageModels(snapshot?.models ?? []);
  const dominantModel = [...(snapshot?.models ?? [])].sort((a, b) => b.totals.total_tokens - a.totals.total_tokens)[0]?.model;
  const stamp = snapshot ? new Date(snapshot.generated_at * 1000).toLocaleTimeString(locale === 'zh' ? 'zh-CN' : 'en-US', {hour: '2-digit', minute: '2-digit', second: '2-digit'}) : '';
  const rate = (value: UsageTotals) => percent(cacheHitRate(value));
  const trend = summarizeUsageTrend(snapshot ? days : []);
  const dateLabel = (day: string) => new Date(`${day.slice(0, 10)}T12:00:00`).toLocaleDateString(locale === 'zh' ? 'zh-CN' : 'en-US', {year: 'numeric', month: 'short', day: 'numeric'});
  const range = snapshot ? days.length > 1 && days[0].day.slice(0, 10) !== days.at(-1)!.day.slice(0, 10) ? `${dateLabel(days[0].day)} – ${dateLabel(days.at(-1)!.day)}` : dateLabel(days[0].day) : '—';
  const isHourly = period === 'today' || period === 'yesterday';
  const peakLabel = trend.peak ? isHourly ? formatUsagePeakBucketLabel(trend.peak.day, true) : new Date(`${trend.peak.day}T12:00:00`).toLocaleDateString(locale === 'zh' ? 'zh-CN' : 'en-US', {month: 'short', day: 'numeric'}) : '';
  const selectedAccount = account === 'all' ? t('usage.allAccounts') : prefs.privacyMask ? t('usage.account') : snapshot?.accounts.find(item => item.id === account)?.name ?? t('usage.account');
  const offsetMinutes = -new Date().getTimezoneOffset();
  const offsetZone = `UTC${offsetMinutes >= 0 ? '+' : '-'}${String(Math.floor(Math.abs(offsetMinutes) / 60)).padStart(2, '0')}:${String(Math.abs(offsetMinutes) % 60).padStart(2, '0')}`;
  const activeTz = snapshot?.timezone || timezone;
  const timezoneContext = formatTimezoneContext(activeTz);
  const conciseTimezone = (() => {
    if (!activeTz) return offsetZone;
    try {
      const shortName = new Intl.DateTimeFormat('en-US', {
        timeZone: activeTz,
        timeZoneName: 'short',
      }).formatToParts(new Date()).find(p => p.type === 'timeZoneName')?.value;
      if (shortName && shortName !== activeTz) return shortName;
      return offsetZone;
    } catch {
      return offsetZone;
    }
  })();
  const dstType = isHourly ? getDstDayType(days) : null;
  const primaryModel = dominantModel ?? models[0]?.model;
  const costSummary = estimateSnapshotCostUsd(totals, models);
  const sessionEff = summarizeSessionEfficiency(totals, snapshot?.activity, costSummary.costUsd);
  const avgTokensPerRequest = totals && totals.requests > 0 ? Math.round(totals.total_tokens / totals.requests) : null;
  const avgCostPerReq = totals && totals.requests > 0 ? costSummary.costUsd / totals.requests : null;
  const accountRows = (snapshot?.accounts ?? []).map(row => {
    const est =
      row.models && row.models.length > 0
        ? estimateSnapshotCostUsd(row.totals, row.models)
        : estimateTotalsCostUsd(row.totals, primaryModel);
    return {
      ...row,
      cost: est.costUsd,
      cacheHit: cacheHitRate(row.totals),
    };
  }).sort((a, b) => {
    const cmp =
      accountSortBy === 'total_tokens'
        ? a.totals.total_tokens - b.totals.total_tokens
        : accountSortBy === 'output'
          ? a.totals.output_tokens - b.totals.output_tokens
          : accountSortBy === 'cost'
            ? a.cost - b.cost
            : (a.cacheHit ?? -1) - (b.cacheHit ?? -1);
    if (cmp !== 0) return cmp * (accountSortDir === 'desc' ? -1 : 1);
    return Number(b.current) - Number(a.current) || b.totals.total_tokens - a.totals.total_tokens || a.id.localeCompare(b.id);
  });
  const selectAccountSort = (field: AccountSortField) => {
    if (accountSortBy === field) {
      setAccountSortDir(dir => (dir === 'desc' ? 'asc' : 'desc'));
    } else {
      setAccountSortBy(field);
      setAccountSortDir('desc');
    }
  };
  const accountSortHeader = (field: AccountSortField, label: string) => {
    const active = accountSortBy === field;
    const descending = accountSortDir === 'desc';
    return (
      <th scope="col" aria-sort={active ? (descending ? 'descending' : 'ascending') : 'none'}>
        <button
          type="button"
          className={`usage-sort-button${active ? ' is-active' : ''}`}
          title={t('usage.sortColumn', {column: label})}
          onClick={() => selectAccountSort(field)}
        >
          {label}
          <svg className="usage-sort-icon" width="12" height="14" viewBox="0 0 12 14" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="m3 5 3-3 3 3" opacity={active && !descending ? 1 : 0.3} />
            <path d="m3 9 3 3 3-3" opacity={active && descending ? 1 : 0.3} />
          </svg>
        </button>
      </th>
    );
  };
  const elapsedBuckets = days.filter(d => !d.future);
  const elapsedUnits = (() => {
    if (!elapsedBuckets.length) return 0;
    const hasIntervals = elapsedBuckets.every(d => d.start_at != null && d.end_at != null && Number.isFinite(d.start_at) && Number.isFinite(d.end_at) && d.end_at > d.start_at);
    return hasIntervals ? elapsedBuckets.reduce((sum, d) => sum + (d.end_at! - d.start_at!) / 3600, 0) : elapsedBuckets.length;
  })();
  const avgBucketCostUsd = totals && elapsedUnits > 0 ? costSummary.costUsd / elapsedUnits : null;
  const peakBucketCostUsd = trend.peak ? estimateTotalsCostUsd(trend.peak.totals, primaryModel).costUsd : null;
  const avgOutputTokens = totals && elapsedUnits > 0 ? totals.output_tokens / elapsedUnits : null;
  const roiPeriodDays = (() => {
    if (period === 'today' || period === 'yesterday') return 1;
    if (period === 'week') return 7;
    if (period === 'month') return 30;
    const spanFromTracking =
      snapshot && snapshot.tracking_since != null && snapshot.generated_at > snapshot.tracking_since
        ? Math.ceil((snapshot.generated_at - snapshot.tracking_since) / 86_400)
        : 0;
    return Math.max(30, elapsedBuckets.length, spanFromTracking);
  })();

  const selectedAccountRow = account !== 'all' ? accounts.find(item => item.id === account) ?? null : null;
  const selectedAccountRoi =
    selectedAccountRow && totals && costSummary.costUsd > 0
      ? computeSubscriptionRoi(selectedAccountRow.plan, costSummary.costUsd, roiPeriodDays)
      : null;

  const makeExport = () => snapshot ? buildUsageTsv({snapshot, period, periodLabel: t(periods.find(([value]) => value === period)?.[1] ?? 'usage.allTime'), accountLabel: selectedAccount, accountIsAll: account === 'all', timezone: snapshot.timezone || timezone || offsetZone, privacy: prefs.privacyMask, days, roiPeriodDays, generatedLabel: new Date(snapshot.generated_at * 1000).toISOString(), coverageLabel: snapshot.tracking_since == null ? t('usage.exportCoverageUnknown') : `${new Date(snapshot.tracking_since * 1000).toISOString()} – ${new Date(snapshot.generated_at * 1000).toISOString()}`, productLabel: 'Claude-Local', labels: {metadata: t('usage.exportTitle'), summary: t('usage.exportSummary'), daily: t('usage.exportBuckets'), time: t('usage.exportTime'), total: t('usage.total'), input: t('usage.input'), output: t('usage.output'), cacheWrite: t('usage.cacheWrite'), cacheRead: t('usage.cacheRead'), requests: t('usage.requests'), sessions: t('usage.sessions'), activeDays: t('usage.activeDays'), account: t('usage.account'), period: t('usage.periodFilter'), timezone: t('usage.exportTimezone'), generated: t('usage.exportGenerated'), coverage: t('usage.exportCoverage')}}) : '';
  const exportTsv = async (download: boolean) => {
    if (!snapshot || busy) return;
    setExportStatus('');
    const contents = makeExport();
    if (download) {
      const url = URL.createObjectURL(new Blob([contents], {type: 'text/tab-separated-values;charset=utf-8'}));
      const anchor = document.createElement('a'); anchor.href = url; anchor.download = 'claude-local-usage.tsv'; document.body.append(anchor); anchor.click(); anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setExportStatus(t('usage.exportDownloaded')); return;
    }
    try { await invokeCommand('copy_result', {text: contents}); }
    catch { if (!navigator.clipboard?.writeText) {setExportStatus(t('usage.exportFailed')); return;} try {await navigator.clipboard.writeText(contents);} catch {setExportStatus(t('usage.exportFailed')); return;} }
    setExportStatus(t('usage.exportCopied'));
  };
  const copyMarkdownSummary = async () => {
    if (!snapshot || busy) return;
    setExportStatus('');
    const contents = formatUsageMarkdownSummary(snapshot, {
      period,
      periodLabel: t(periods.find(([value]) => value === period)?.[1] ?? 'usage.allTime'),
      rangeLabel: range,
      accountId: account,
      accountLabel: selectedAccount,
      accountIsAll: account === 'all',
      timezone: snapshot.timezone || timezone || offsetZone,
      privacyMask: prefs.privacyMask,
      roiPeriodDays,
      locale,
      costUsd: totals ? formatUsdCost(costSummary.costUsd) : '—',
      cacheSavedUsd: totals ? formatUsdCost(costSummary.cacheSavingsUsd, true) : '—',
      cacheHitPct: totals ? rate(totals) : '—',
      cacheMultiplier: costSummary.cacheReuseRatio != null ? `${costSummary.cacheReuseRatio.toFixed(1)}×` : undefined,
    });
    try { await invokeCommand('copy_result', {text: contents}); }
    catch { if (!navigator.clipboard?.writeText) {setExportStatus(t('usage.exportFailed')); return;} try {await navigator.clipboard.writeText(contents);} catch {setExportStatus(t('usage.exportFailed')); return;} }
    setExportStatus(t('usage.markdownCopied'));
  };
  const takeUsageScreenshot = async (mode: UsageScreenshotMode, action: UsageScreenshotAction = 'copy') => {
    if (!snapshot || busy) return;
    setExportStatus('');
    try {
      const res = await captureUsageScreenshot({
        mode,
        action,
        snapshot,
        series: days,
        costBreakdown: costSummary,
        period,
        periodLabel: t(periods.find(([value]) => value === period)?.[1] ?? 'usage.allTime'),
        rangeLabel: range !== '—' ? range : null,
        accountId: account,
        accountLabel: selectedAccount,
        roiPeriodDays,
        locale: locale === 'en' ? 'en' : 'zh',
        t,
      });
      setSnapDone(mode);
      if (snapTimerRef.current) window.clearTimeout(snapTimerRef.current);
      snapTimerRef.current = window.setTimeout(() => setSnapDone(null), 2200);
      setExportStatus(
        res.copied
          ? t(mode === 'overview' ? 'usage.snapOverviewCopied' : 'usage.snapTrendCopied')
          : t(mode === 'overview' ? 'usage.snapOverviewDownloaded' : 'usage.snapTrendDownloaded'),
      );
    } catch {
      setExportStatus(t('usage.exportFailed'));
    }
  };

  return (
    <section className="system-page usage-page">
      <header className="cleanup-title usage-header">
        <h1>{t('usage.title')}</h1>
        <div className="usage-header-actions">
          <span className="usage-update-indicator" role="status">
            <span className={`usage-update-dot${busy ? ' is-busy' : ''}`} aria-hidden="true" />
            {busy ? t('usage.loading') : stamp ? t('usage.updated', {time: stamp}) : t('usage.localOnly')}
          </span>
          <div className="usage-action-group">
            <Button
              variant="secondary"
              size="small"
              data-usage-snap="overview"
              disabled={busy || !snapshot}
              title={t('usage.snapOverviewHint')}
              leftIcon={
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3Z" />
                  <circle cx="12" cy="13" r="3" />
                </svg>
              }
              onClick={() => void takeUsageScreenshot('overview', 'copy')}
            >
              {snapDone === 'overview' ? `✓ ${t('usage.snappedShort')}` : t('usage.snapOverview')}
            </Button>
            <Button
              variant="secondary"
              size="small"
              data-usage-snap="trend"
              disabled={busy || !snapshot}
              title={t('usage.snapTrendHint')}
              leftIcon={
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <rect x="3" y="3" width="18" height="18" rx="3" />
                  <path d="m7 15 4-4 3 3 4-5" />
                </svg>
              }
              onClick={() => void takeUsageScreenshot('trend', 'copy')}
            >
              {snapDone === 'trend' ? `✓ ${t('usage.snappedShort')}` : t('usage.snapTrend')}
            </Button>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button
                  variant="secondary"
                  size="small"
                  data-usage-export-menu
                  disabled={busy || !snapshot}
                  aria-label={t('usage.exportMore')}
                  title={t('usage.exportMore')}
                >
                  {t('usage.exportMore')} ▾
                </Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className="identity-menu-content usage-export-menu" align="end" sideOffset={5}>
                  <DropdownMenu.Item className="identity-menu-item" data-usage-download-overview-png onSelect={() => void takeUsageScreenshot('overview', 'download')}>
                    {t('usage.downloadOverviewPng')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="identity-menu-item" data-usage-download-trend-png onSelect={() => void takeUsageScreenshot('trend', 'download')}>
                    {t('usage.downloadTrendPng')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="identity-menu-separator" />
                  <DropdownMenu.Item className="identity-menu-item" data-usage-copy-markdown onSelect={() => void copyMarkdownSummary()}>
                    {t('usage.copyMarkdown')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="identity-menu-item" data-usage-copy-tsv onSelect={() => void exportTsv(false)}>
                    {t('usage.copyTsv')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="identity-menu-item" data-usage-download-tsv onSelect={() => void exportTsv(true)}>
                    {t('usage.downloadTsv')}
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
            <Button variant="secondary" size="small" disabled={busy} leftIcon={<Refresh size={15} aria-hidden="true" className={busy ? 'spin' : ''} />} onClick={() => setRevision(value => value + 1)}>{t('usage.refresh')}</Button>
          </div>
        </div>
      </header>
      {exportStatus && <p className="usage-export-status" role="status">{exportStatus}</p>}
      <div className="usage-content">
        <div className="settings-card usage-filter-card">
          <div className="usage-toolbar">
            <div className="usage-period-filter">
              <span className="usage-filter-label">{t('usage.periodFilter')}</span>
              <div className="usage-period-row">
                <Tabs aria-label={t('usage.periodFilter')} className="usage-periods" value={period} onValueChange={value => setPeriod(value as UsagePeriod)} tabs={periods.map(([value, label]) => ({value, label: t(label)}))} />
                <div className="usage-context">
                  <strong title={snapshot?.tracking_since != null ? `${t('usage.coverageHint')}: ${t('usage.trackingSince', {date: dateLabel(new Date(snapshot.tracking_since * 1000).toISOString())})}` : undefined}>{range}</strong>
                  <span className="usage-section-caption usage-tz-caption" title={`${t('usage.activeTimezoneTitle')}: ${timezoneContext} (${offsetZone})`}>{conciseTimezone}</span>
                  {dstType && <span className="usage-section-caption" title={t(dstType === '23h' ? 'usage.dst23Hint' : 'usage.dst25Hint')}>{t(dstType === '23h' ? 'usage.dst23' : 'usage.dst25')}</span>}
                  {(period !== 'all' || account !== 'all') && <Button variant="ghost" size="small" onClick={() => {setPeriod('all'); setAccount('all');}}>{t('usage.resetFilters')}</Button>}
                </div>
              </div>
            </div>
            <div className="usage-account-filter"><span className="usage-filter-label">{t('usage.accountFilter')}</span><Select aria-label={t('usage.accountFilter')} size="small" value={account} onValueChange={setAccount} items={[{value: 'all', label: t('usage.allAccounts')}, ...accounts.map(row => {const base = prefs.privacyMask ? maskAccountLabel(row, true) : row.name; return {value: row.id, label: row.banned ? `${base} · ${t('identities.ban.badge')}` : base};})]} /></div>
          </div>
        </div>

        {error && <p role="alert" className="system-feedback error usage-error">{t('usage.readFailed')} {tNativeError(error)}</p>}

        <div className="usage-overview" aria-busy={busy}>
          <section data-usage-metric="total" className="settings-card usage-total-card">
            <div className="usage-metric-heading">
              <MetricGlyph kind="total" />
              <span>{t('usage.total')}</span>
              {totals && (
                <small className="usage-total-badge" title={avgTokensPerRequest != null ? `${num(avgTokensPerRequest)} tok/req` : undefined}>
                  {num(totals.requests, true)} {t('usage.requests')}
                  {avgTokensPerRequest != null ? ` · ${t('usage.avgTokensPerRequest', {avg: num(avgTokensPerRequest, true)})}` : ''}
                </small>
              )}
            </div>
            <div className="usage-total-hero-row">
              <strong className="usage-total-value" title={num(totals?.total_tokens)}>{num(totals?.total_tokens, true)}<small>Token</small></strong>
              {snapshot?.activity && (snapshot.activity.active_days > 0 || snapshot.activity.sessions > 0) && (
                <div className="usage-total-activity-pills" title={t('usage.activityMethod')}>
                  {snapshot.activity.active_days > 0 && <span className="usage-activity-pill">{snapshot.activity.active_days} {t('usage.activeDays')}</span>}
                  {snapshot.activity.sessions > 0 && <span className="usage-activity-pill">{num(snapshot.activity.sessions, true)} {t('usage.sessions')}</span>}
                </div>
              )}
            </div>
            {totals ? <TokenComposition totals={totals} details costSummary={costSummary} /> : <div className="usage-composition-placeholder">{t('usage.totalHint')}</div>}
          </section>
          <div className="usage-summary">
            <div data-usage-metric="cost" className="settings-card usage-metric" title={totals ? t('usage.costTooltipBreakdown', {input: formatUsdCost(costSummary.inputCostUsd), output: formatUsdCost(costSummary.outputCostUsd), write: formatUsdCost(costSummary.cacheWriteCostUsd), read: formatUsdCost(costSummary.cacheReadCostUsd)}) : t('usage.estimatedCostHint')}>
              <div className="usage-metric-heading"><MetricGlyph kind="cost" /><span>{t('usage.estimatedCost')}</span></div>
              <strong title={totals ? formatUsdCost(costSummary.costUsd) : undefined}>{totals ? formatUsdCost(costSummary.costUsd, costSummary.costUsd >= 10_000) : '—'}</strong>
              <small className={totals && costSummary.costUsd > 0 ? 'usage-metric-sub has-items' : 'usage-metric-sub'}>
                {totals && costSummary.costUsd > 0 ? (
                  <>
                    <span className="usage-metric-sub-item">{t('usage.costOutputSub', {cost: formatUsdCost(costSummary.outputCostUsd, true)})}</span>{' '}
                    <span className="usage-metric-sub-item">{t('usage.costCacheSub', {cost: formatUsdCost(costSummary.cacheWriteCostUsd + costSummary.cacheReadCostUsd, true)})}</span>
                    {avgCostPerReq != null && (
                      <>
                        {' '}
                        <span className="usage-metric-sub-item">{t('usage.avgCostPerRequest', {cost: formatUsdCost(avgCostPerReq)})}</span>
                      </>
                    )}
                    {selectedAccountRoi && (
                      <>
                        {' '}
                        <span className="usage-roi-pill usage-roi-badge">{t('usage.roiBadge', {multiplier: selectedAccountRoi.multiplier.toFixed(1)})}</span>
                      </>
                    )}
                  </>
                ) : (
                  t('usage.estimatedCostHint')
                )}
              </small>
            </div>
            <div
              data-usage-metric="session"
              className="settings-card usage-metric"
              title={
                sessionEff.sessions != null &&
                sessionEff.sessions > 0 &&
                sessionEff.avgSessionCostUsd != null &&
                sessionEff.avgTokensPerSession != null &&
                sessionEff.avgOutputPerSession != null
                  ? t('usage.sessionEfficiencyTooltip', {
                      sessions: num(sessionEff.sessions),
                      cost: formatUsdCost(sessionEff.avgSessionCostUsd),
                      tokens: num(sessionEff.avgTokensPerSession, true),
                      output: num(sessionEff.avgOutputPerSession, true),
                    })
                  : totals && totals.requests > 0
                    ? t('usage.sessionCostUnavailable')
                    : t('usage.sessionCostHint')
              }
            >
              <div className="usage-metric-heading"><MetricGlyph kind="session" /><span>{t('usage.sessionCost')}</span></div>
              <strong title={sessionEff.avgSessionCostUsd != null ? formatUsdCost(sessionEff.avgSessionCostUsd) : undefined}>
                {sessionEff.avgSessionCostUsd != null ? formatUsdCost(sessionEff.avgSessionCostUsd, sessionEff.avgSessionCostUsd >= 10_000) : '—'}
              </strong>
              <small className={sessionEff.avgTurnsPerSession != null && sessionEff.avgOutputPerSession != null ? 'usage-metric-sub has-items' : 'usage-metric-sub'}>
                {sessionEff.avgTurnsPerSession != null && sessionEff.avgOutputPerSession != null ? (
                  <>
                    <span className="usage-metric-sub-item">{t('usage.sessionTurnsSub', {turns: formatTurnsPerSession(sessionEff.avgTurnsPerSession, locale)})}</span>{' '}
                    <span className="usage-metric-sub-item">{t('usage.sessionOutputSub', {output: num(sessionEff.avgOutputPerSession, true)})}</span>
                  </>
                ) : totals && totals.requests > 0 ? (
                  t('usage.sessionCostUnavailable')
                ) : (
                  t('usage.sessionCostHint')
                )}
              </small>
            </div>
            <div data-usage-metric="cache" className="settings-card usage-metric">
              <div className="usage-metric-heading"><MetricGlyph kind="cache" /><span>{t('usage.cacheHit')}</span></div>
              <strong>{totals ? rate(totals) : '—'}</strong>
              <small className={totals && costSummary.cacheReuseRatio != null ? 'usage-metric-sub has-items' : 'usage-metric-sub'}>
                {totals && costSummary.cacheReuseRatio != null ? (
                  <>
                    <span className="usage-metric-sub-item">{t('usage.cacheReuseRatioSub', {ratio: costSummary.cacheReuseRatio.toFixed(1)})}</span>{' '}
                    <span className="usage-metric-sub-item">{t('usage.cacheReadSub', {read: num(totals.cache_read_tokens, true)})}</span>
                  </>
                ) : (
                  t('usage.cacheHitHint')
                )}
              </small>
            </div>
            <div data-usage-metric="pace" className="settings-card usage-metric" title={trend.peak && peakBucketCostUsd != null && peakLabel ? `${t('usage.peakCostSub', {cost: formatUsdCost(peakBucketCostUsd), label: peakLabel})} · ${t('usage.paceHint')}` : t('usage.paceHint')}>
              <div className="usage-metric-heading"><MetricGlyph kind="pace" /><span>{t(isHourly ? 'usage.hourlyCostPace' : 'usage.dailyCostPace')}</span></div>
              <strong title={totals && avgBucketCostUsd != null ? formatUsdCost(avgBucketCostUsd) : undefined}>{totals && avgBucketCostUsd != null ? formatUsdCost(avgBucketCostUsd, avgBucketCostUsd >= 10_000) : '—'}</strong>
              <small className={trend.peak && peakBucketCostUsd != null && peakLabel ? 'usage-metric-sub has-items' : 'usage-metric-sub'}>
                {trend.peak && peakBucketCostUsd != null && peakLabel ? (
                  <>
                    <span className="usage-metric-sub-item">{t('usage.pacePeakCostSub', {cost: formatUsdCost(peakBucketCostUsd, true)})}</span>{' '}
                    <span className="usage-metric-sub-item">{peakLabel}</span>
                  </>
                ) : (
                  t('usage.paceHint')
                )}
              </small>
            </div>
          </div>
        </div>

        {!snapshot && busy && <p className="usage-empty" role="status">{t('usage.firstScan')}</p>}
        {snapshot && !totals?.requests && <div className="usage-empty"><strong>{t('usage.empty')}</strong><span>{t('usage.emptyHint')}</span></div>}
        {snapshot && <>
          <div className="usage-analysis-grid" data-trend-view={trendView} data-usage-view={trendView}>
          <section className="settings-card usage-chart-card">
            <div className="usage-panel-header"><div><GroupTitle aside={trend.peak && peakLabel ? t('usage.peakPeriodBadge', {label: peakLabel, tokens: num(trend.peak.totals.total_tokens, true)}) : undefined}>{t('usage.daily')}</GroupTitle></div><Tabs aria-label={t('usage.trendView')} size="small" value={trendView} onValueChange={value => setTrendView(value as 'chart' | 'data')} tabs={[{value: 'chart', label: t('usage.chartView')}, {value: 'data', label: t('usage.dataView')}]} /></div>
            <div className="usage-chart-summary" title={t('usage.averageHint')}>
              <div><span>{t(isHourly ? 'usage.averageHour' : 'usage.averageDay')}</span><strong title={num(trend.average)}>{num(trend.average, true)}<small>Token</small></strong></div>
              <div><span>{t(isHourly ? 'usage.peakHour' : 'usage.peakDay')}</span><strong title={num(trend.peak?.totals.total_tokens)}>{num(trend.peak?.totals.total_tokens, true)}<small>{peakLabel}</small></strong></div>
              <div><span>{t('usage.outputThroughput')}</span><strong title={num(totals?.output_tokens)}>{num(totals?.output_tokens, true)}<small>{avgOutputTokens != null ? t(isHourly ? 'usage.outputHourlyAvg' : 'usage.outputDailyAvg', {avg: num(Math.round(avgOutputTokens), true)}) : 'Token'}</small></strong></div>
            </div>
            {trendView === 'chart' ? <div className="usage-chart-body"><UsageTrend days={days} hourly={isHourly} timezone={snapshot.timezone} modelCount={models.length} /></div> : <UsageTrendTable key={queryKey} days={days} hourly={isHourly} timezone={snapshot.timezone} primaryModel={primaryModel} />}
          </section>
          <section className="settings-card usage-model-card">
            <div className="usage-panel-header"><div><GroupTitle aside={String(models.length)}>{t('usage.models')}</GroupTitle></div></div>
            <div className="usage-models">
              {models.length ? models.map(row => {
                const family = detectModelFamily(row.model);
                const efforts = sortUsageEfforts(row.efforts ?? []);
                const modelCost = estimateTotalsCostUsd(row.totals, row.model);
                const modelLabel = row.model === 'unknown' ? t('usage.unknownModel') : row.model;
                return (
                  <div
                    className="usage-model-row"
                    key={row.model}
                    data-model-family={family.key}
                    data-has-efforts={efforts.length > 0 ? 'true' : undefined}
                    tabIndex={efforts.length > 0 ? 0 : undefined}
                  >
                    <div className="usage-model-head">
                      <span className="usage-model-title">
                        {family.label && <em className="usage-model-family" data-family={family.key}>{family.label}</em>}
                        <strong title={modelLabel}>{modelLabel}</strong>
                      </span>
                      <span className="usage-model-total" title={num(row.totals.total_tokens)}>
                        <span className="usage-model-tokens">{num(row.totals.total_tokens, true)}</span>
                        <small className="usage-model-share">{sharePercent(row.totals.total_tokens, totals?.total_tokens)}</small>
                      </span>
                    </div>
                    <div className="usage-model-track"><span style={{width: `${totals?.total_tokens ? Math.min(100, Math.max(row.totals.total_tokens > 0 ? 1.5 : 0, row.totals.total_tokens / totals.total_tokens * 100)) : 0}%`}} /></div>
                    <div className="usage-model-caption">
                      <small className="usage-model-stat" title={formatUsdCost(modelCost.costUsd)}>
                        <span className="usage-model-stat-label">{t('usage.modelStatEstLabel')}</span>{' '}
                        <span className="usage-model-stat-value">{formatUsdCost(modelCost.costUsd, modelCost.costUsd >= 10_000)}</span>
                      </small>
                      <small className="usage-model-stat" title={num(row.totals.output_tokens)}>
                        <span className="usage-model-stat-label">{t('usage.modelStatOutputLabel')}</span>{' '}
                        <span className="usage-model-stat-value">{num(row.totals.output_tokens, true)}</span>
                      </small>
                      <small className="usage-model-stat" title={num(row.totals.requests)}>
                        <span className="usage-model-stat-value">{num(row.totals.requests, true)}</span>{' '}
                        <span className="usage-model-stat-label">{t('usage.modelStatTurnsUnit')}</span>
                      </small>
                      <small className="usage-model-stat">
                        <span className="usage-model-stat-label">{t('usage.modelStatHitLabel')}</span>{' '}
                        <span className="usage-model-stat-value">{rate(row.totals)}</span>
                      </small>
                    </div>
                    <TokenComposition totals={row.totals} />
                    {efforts.length > 0 && (
                      <div className="usage-model-efforts" role="tooltip" aria-label={t('usage.effortBreakdown')}>
                        <div className="usage-effort-header">
                          <span>{t('usage.effortBreakdown')}</span>
                          <span>{modelLabel}</span>
                        </div>
                        <div className="usage-effort-list">
                          {efforts.map(ef => {
                            const efShare = row.totals.total_tokens ? ef.totals.total_tokens / row.totals.total_tokens : 0;
                            const efCost = estimateTotalsCostUsd(ef.totals, row.model);
                            return (
                              <div className="usage-effort-row" key={ef.effort} data-effort={ef.effort}>
                                <div className="usage-effort-top">
                                  <span className="usage-effort-badge" data-effort={ef.effort}>{ef.effort}</span>
                                  <small>{t('usage.effortCost', {cost: formatUsdCost(efCost.costUsd)})}</small>
                                  <strong title={num(ef.totals.total_tokens)}>{num(ef.totals.total_tokens, true)} <small>({sharePercent(ef.totals.total_tokens, row.totals.total_tokens)})</small></strong>
                                </div>
                                <div className="usage-effort-track"><span data-effort={ef.effort} style={{width: `${Math.min(100, Math.max(2, efShare * 100))}%`}} /></div>
                              </div>
                            );
                          })}
                        </div>
                      </div>
                    )}
                  </div>
                );
              }) : <p className="usage-model-empty">{t('usage.noModelData')}</p>}
            </div>
          </section>
          </div>

          <section className="settings-card usage-accounts-card">
            <div className="usage-panel-header"><div><GroupTitle aside={String(accountRows.length)}>{t('usage.accounts')}</GroupTitle></div></div>
            <div className="usage-table-wrap" role="region" aria-label={t('usage.accounts')} tabIndex={0}>
              <table className={`usage-table${onFocusAccount ? ' has-actions' : ''}`} aria-label={t('usage.accounts')}>
                <colgroup>
                  <col className="usage-col-account" />
                  <col className="usage-col-total" />
                  <col className="usage-col-output" />
                  <col className="usage-col-cost" />
                  <col className="usage-col-cache" />
                  {onFocusAccount && <col className="usage-col-action" />}
                </colgroup>
                <thead>
                  <tr>
                    <th scope="col">{t('usage.account')}</th>
                    {accountSortHeader('total_tokens', t('usage.total'))}
                    {accountSortHeader('output', t('usage.output'))}
                    {accountSortHeader('cost', t('usage.estimatedCost'))}
                    {accountSortHeader('cache_hit', t('usage.cacheHit'))}
                    {onFocusAccount && <th scope="col" className="usage-action-col">{t('usage.actions')}</th>}
                  </tr>
                </thead>
                <tbody>{accountRows.map(row => {
                  const roi = computeSubscriptionRoi(row.plan, row.cost, roiPeriodDays);
                  const roiBaselineUsd = roi ? (roi.monthlyPriceUsd * roiPeriodDays) / 30 : 0;
                  const roiTooltip = roi
                    ? roiPeriodDays === 30
                      ? t('usage.roiTooltip', {
                          plan: row.plan!,
                          price: roi.monthlyPriceUsd,
                          cost: formatUsdCost(row.cost),
                          multiplier: roi.multiplier.toFixed(1),
                        })
                      : t('usage.roiPeriodTooltip', {
                          plan: row.plan!,
                          price: roi.monthlyPriceUsd,
                          days: roiPeriodDays,
                          baseline: formatUsdCost(roiBaselineUsd),
                          cost: formatUsdCost(row.cost),
                          multiplier: roi.multiplier.toFixed(1),
                        })
                    : undefined;
                  return (
                    <tr key={row.id} className={account === row.id ? 'usage-row-selected' : ''}>
                      <th scope="row">
                        <div className="usage-account-cell">
                          <button type="button" className="usage-account-name" onClick={() => setAccount(row.id)}>
                            <span className="usage-account-title-row">
                              <strong className="usage-account-title-text" title={prefs.privacyMask ? undefined : row.name}>
                                {maskDisplayName(row.name, row.email, prefs.privacyMask)}
                              </strong>
                              {row.current && <em className="usage-current-pill">{t('usage.current')}</em>}
                              {row.banned && (
                                <span className="usage-banned-pill" data-usage-banned>
                                  {t('identities.ban.badge')}
                                </span>
                              )}
                              {row.plan && (
                                <span className="identity-plan-pill" data-plan-tier={normalizePlanSlug(row.plan)}>
                                  {row.plan}
                                </span>
                              )}
                              {roi && row.cost > 0 && (
                                <span
                                  className="usage-roi-pill"
                                  data-usage-roi
                                  title={roiTooltip}
                                >
                                  {t('usage.roiBadge', {multiplier: roi.multiplier.toFixed(1)})}
                                </span>
                              )}
                              {row.slot_active && (
                                <span className="usage-slot-pill" data-usage-slot-active>
                                  {t('usage.slotActiveBadge')}
                                </span>
                              )}
                            </span>
                            {row.email && (
                              <small className="usage-account-email" title={prefs.privacyMask ? undefined : row.email}>
                                {maskEmailAddress(row.email, prefs.privacyMask)}
                              </small>
                            )}
                          </button>
                        </div>
                      </th>
                      <td
                        className="usage-num-strong"
                        title={`${num(row.totals.total_tokens)} · ${t('usage.input')} ${num(row.totals.input_tokens, true)} · ${t('usage.output')} ${num(row.totals.output_tokens, true)} · ${t('usage.cacheWrite')} ${num(row.totals.cache_creation_tokens, true)} · ${t('usage.cacheRead')} ${num(row.totals.cache_read_tokens, true)}`}
                      >
                        {num(row.totals.total_tokens, true)}
                      </td>
                      <td title={num(row.totals.output_tokens)}>{num(row.totals.output_tokens, true)}</td>
                      <td className="usage-num-strong" title={formatUsdCost(row.cost)}>{formatUsdCost(row.cost)}</td>
                      <td title={`${t('usage.cacheWrite')}: ${num(row.totals.cache_creation_tokens, true)} · ${t('usage.cacheRead')}: ${num(row.totals.cache_read_tokens, true)}`}>
                        {rate(row.totals)}
                      </td>
                      {onFocusAccount && (
                        <td className="usage-action-col">
                          <button
                            type="button"
                            className="usage-locate-btn"
                            data-usage-locate-account={row.id}
                            title={t('usage.focusCardHint')}
                            onClick={() => onFocusAccount(row.id)}
                          >
                            {t('usage.focusCardBtn')}
                          </button>
                        </td>
                      )}
                    </tr>
                  );
                })}
                </tbody>
              </table>
              {!accountRows.length && <p className="usage-model-empty">{t('usage.noAccounts')}</p>}
              {account === 'all' && accountRows.length > 0 && (snapshot.unattributed?.total_tokens ?? 0) > 0 && (
                <p className="usage-scope-summary-note" data-usage-early-logs-note>
                  {t('usage.earlyLogsScopeNote', {
                    tokens: num(snapshot.unattributed.total_tokens, true),
                    requests: num(snapshot.unattributed.requests, true),
                  })}
                </p>
              )}
            </div>
          </section>
        </>}
        <Disclosure className="usage-method settings-card" triggerClassName="usage-method-trigger" summary={t('usage.method')}><div className="usage-method-body"><p>{t('usage.scopeNote')}</p><p>{t('usage.logCounters')}</p><p>{t('usage.totalFormula')}</p><p>{t('usage.cacheFormula')}</p><p>{t('usage.activityMethod')}</p><p>{t('usage.coverageNote')}</p><p>{t('usage.refreshNote')}</p><p>{t('usage.timezoneNote')}</p>{snapshot?.tracking_since != null && <p>{t('usage.trackingSince', {date: dateLabel(new Date(snapshot.tracking_since * 1000).toISOString())})}</p>}{snapshot?.warnings.some(code => code !== 'attribution_gap') && <p>{[...new Set(snapshot.warnings.filter(code => code !== 'attribution_gap').map(code => t(warningKeys[code] ?? 'usage.warning.partial')))].join(' · ')}</p>}</div></Disclosure>
      </div>
    </section>
  );
}
