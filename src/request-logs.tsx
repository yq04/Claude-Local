/**
 * [INPUT]: Native per-request telemetry from `usage_request_logs_read`, shared locale, privacy preferences and optional account focus callback.
 * [OUTPUT]: Searchable, filterable, sortable and paginated Request Logs workspace (`RequestLogsPanel`) with filtered KPI strip (requests, API-equivalent USD cost, weighted output TPS, avg/P95 duration & cache hit), right-aligned numeric tabular log list (including TPS column alignment), click-to-inspect Request Inspector modal (with one-click session isolation & account card jump) and TSV/JSON export.
 * [POS]: Local per-request observability page; sequential 30-second visible-page refresh, zero raw prompts/paths/credentials or network requests.
 * [PROTOCOL]: Update this header and src/CLAUDE.md with changes.
 */
import {type FormEvent, useEffect, useMemo, useRef, useState} from 'react';
import {invokeCommand} from './ipc/client';
import {DropdownMenu} from 'radix-ui';
import {Button, Disclosure} from 'cromma-ui';
import {Refresh} from 'cromma-ui/pika';
import {useI18n, type I18nKeyNoParams} from './i18n';
import {usePageRefresh} from './app-events';
import {maskDisplayName, usePreferences} from './settings-model';
import {formatUsageNumber, formatUsdCost, type UsagePeriod} from './usage-model';
import {
  buildPaginationRange,
  buildRequestLogsJson,
  buildRequestLogsTsv,
  compactModelLabel,
  formatDurationMs,
  formatPreciseUsd,
  formatTimezoneBadge,
  formatTps,
  readLogsTimezonePref,
  shortHash,
  type RequestLogEntry,
  type RequestLogSortField,
  type RequestLogSourceFilter,
  type RequestLogsSnapshot,
  type RequestLogTimezonePref,
} from './request-logs-model';
import {LogsFilterBar} from './logs/LogsFilterBar';
import {LogsTable} from './logs/LogsTable';
import {RequestInspectorDialog} from './logs/RequestInspectorDialog';

const WARNING_KEYS: Record<string, I18nKeyNoParams> = {
  partial_scan: 'usage.warning.partial',
  invalid_records: 'usage.warning.invalid',
  weak_ids: 'usage.warning.weak',
};

const logsSnapshotCache = new Map<string, RequestLogsSnapshot>();
const LOGS_CACHE_LIMIT = 16;
function rememberLogsSnapshot(key: string, value: RequestLogsSnapshot) {
  if (!logsSnapshotCache.has(key) && logsSnapshotCache.size >= LOGS_CACHE_LIMIT) {
    const oldest = logsSnapshotCache.keys().next().value;
    if (oldest !== undefined) logsSnapshotCache.delete(oldest);
  }
  logsSnapshotCache.delete(key);
  logsSnapshotCache.set(key, value);
}

function KpiGlyph({kind}: {kind: 'requests' | 'cost' | 'tps' | 'latency'}) {
  return (
    <span className="logs-kpi-icon" aria-hidden="true">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round">
        {kind === 'requests' ? (
          <>
            <path d="M4 6h16M4 12h16M4 18h10" />
          </>
        ) : kind === 'cost' ? (
          <>
            <circle cx="12" cy="12" r="9" />
            <path d="M14.8 9.2a2.6 2.6 0 0 0-2.4-1.4h-1c-1.3 0-2.3.8-2.3 2s1 1.8 2.3 2.1l1.2.3c1.4.3 2.4 1 2.4 2.2 0 1.2-1.1 2.1-2.5 2.1h-1a2.7 2.7 0 0 1-2.5-1.5M12 6.2v11.6" />
          </>
        ) : kind === 'tps' ? (
          <>
            <path d="M13 2 3 14h9l-1 8 10-12h-9l1-8Z" />
          </>
        ) : (
          <>
            <circle cx="12" cy="12" r="9" />
            <path d="M12 7v5l3.5 2" />
          </>
        )}
      </svg>
    </span>
  );
}

export function RequestLogsPanel({onFocusAccount}: {onFocusAccount?: (accountId: string) => void} = {}) {
  const {t, locale} = useI18n();
  const prefs = usePreferences();

  const [period, setPeriod] = useState<UsagePeriod>('week');
  const [accountId, setAccountId] = useState('all');
  const [model, setModel] = useState('all');
  const [effort, setEffort] = useState('all');
  const [sourceFilter, setSourceFilter] = useState<RequestLogSourceFilter>('all');
  const [sessionKey, setSessionKey] = useState('');
  const [searchDraft, setSearchDraft] = useState('');
  const [search, setSearch] = useState('');
  const [sortBy, setSortBy] = useState<RequestLogSortField>('time');
  const [sortDir, setSortDir] = useState<'desc' | 'asc'>('desc');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(25);
  const [tzPref, setTzPref] = useState<RequestLogTimezonePref>(readLogsTimezonePref);
  const [jumpDraft, setJumpDraft] = useState('');
  const [revision, setRevision] = useState(0);

  const [result, setResult] = useState<{key: string; value: RequestLogsSnapshot} | null>(null);
  const [status, setStatus] = useState<{key: string; busy: boolean; error: string}>({key: '', busy: true, error: ''});
  const [exportStatus, setExportStatus] = useState('');
  const [selectedEntry, setSelectedEntry] = useState<RequestLogEntry | null>(null);
  const [copiedId, setCopiedId] = useState(false);

  const exportTimerRef = useRef<number | null>(null);
  const copyIdTimerRef = useRef<number | null>(null);
  const tableCardRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const trimmed = searchDraft.trim();
    if (trimmed === search) return;
    const timer = window.setTimeout(() => {
      setSearch(trimmed);
      setPage(1);
    }, 200);
    return () => window.clearTimeout(timer);
  }, [searchDraft, search]);

  useEffect(() => () => {
    if (exportTimerRef.current) window.clearTimeout(exportTimerRef.current);
    if (copyIdTimerRef.current) window.clearTimeout(copyIdTimerRef.current);
  }, []);

  const systemTimezone = useMemo(() => {
    try {
      const value = Intl.DateTimeFormat().resolvedOptions().timeZone;
      new Intl.DateTimeFormat('en', {timeZone: value});
      return value;
    } catch {
      return '';
    }
  }, []);

  const effectiveTimezone = tzPref === 'system' ? systemTimezone : tzPref;

  const queryKey = [
    period,
    accountId,
    model,
    effort,
    sourceFilter,
    sessionKey,
    search,
    sortBy,
    sortDir,
    page,
    pageSize,
    effectiveTimezone || `offset:${-new Date().getTimezoneOffset()}`,
  ].join('|');

  // Never substitute another query's rows (especially when the new query fails or is uncached).
  const snapshot =
    result?.key === queryKey
      ? result.value
      : (logsSnapshotCache.get(queryKey) ?? null);
  const busy = status.key !== queryKey || status.busy;
  const error = status.key === queryKey ? status.error : '';
  const isTransitioning = snapshot !== null && busy && result?.key !== queryKey;

  usePageRefresh(() => {
    if (!busy) setRevision(v => v + 1);
  });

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
        const value = await invokeCommand<'usage_request_logs_read', RequestLogsSnapshot>('usage_request_logs_read', {
          period,
          accountId: accountId === 'all' ? null : accountId,
          model: model === 'all' ? null : model,
          effort: effort === 'all' ? null : effort,
          sourceFilter: sourceFilter === 'all' ? null : sourceFilter,
          sessionKey: sessionKey || null,
          search: search || null,
          sortBy,
          sortDir,
          page,
          pageSize,
          offsetMinutes: -new Date().getTimezoneOffset(),
          ...(effectiveTimezone ? {timezone: effectiveTimezone} : {}),
        });
        if (live) {
          rememberLogsSnapshot(queryKey, value);
          setResult({key: queryKey, value});
          setStatus({key: queryKey, busy: false, error: ''});
          if (value.page > 0 && value.page !== page) {
            setPage(value.page);
          }
        }
      } catch (reason) {
        if (live) {
          setStatus({key: queryKey, busy: false, error: String(reason)});
        }
      } finally {
        reading = false;
        if (live && isVisible()) {
          timer = window.setTimeout(() => {
            void refresh();
          }, 30_000);
        }
      }
    };

    const visibilityChanged = () => {
      window.clearTimeout(timer);
      if (document.visibilityState !== 'hidden') void refresh();
    };

    void refresh();
    document.addEventListener('visibilitychange', visibilityChanged);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener('visibilitychange', visibilityChanged);
    };
  }, [queryKey, period, accountId, model, effort, sourceFilter, sessionKey, search, sortBy, sortDir, page, pageSize, revision, effectiveTimezone]);

  const num = (value: number | null | undefined, compact = false) =>
    formatUsageNumber(value, locale, compact);
  const percent = (value: number | null | undefined) =>
    value == null
      ? '—'
      : new Intl.NumberFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {
          style: 'percent',
          maximumFractionDigits: 1,
        }).format(value);

  const activeTz = snapshot?.timezone || effectiveTimezone || null;
  const activeTzBadge = useMemo(
    () => formatTimezoneBadge(activeTz, snapshot?.generated_at ? snapshot.generated_at * 1000 : undefined),
    [activeTz, snapshot?.generated_at],
  );
  const systemTzShort = useMemo(() => formatTimezoneBadge(systemTimezone), [systemTimezone]);
  const referenceYear = useMemo(() => {
    const sampleMs = snapshot?.generated_at ? snapshot.generated_at * 1000 : Date.now();
    try {
      const parts = new Intl.DateTimeFormat('en-US', {
        year: 'numeric',
        ...(activeTz ? {timeZone: activeTz} : {}),
      }).formatToParts(new Date(sampleMs));
      const yr = Number(parts.find(p => p.type === 'year')?.value);
      return Number.isFinite(yr) && yr > 0 ? yr : new Date().getFullYear();
    } catch {
      return new Date().getFullYear();
    }
  }, [snapshot?.generated_at, activeTz]);

  const stamp = snapshot
    ? new Date(snapshot.generated_at * 1000).toLocaleTimeString(locale === 'zh' ? 'zh-CN' : 'en-US', {
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hourCycle: 'h23',
        ...(activeTz ? {timeZone: activeTz} : {}),
      })
    : '';
  const trackingSinceLabel =
    snapshot?.tracking_since != null
      ? new Date(snapshot.tracking_since * 1000).toLocaleDateString(locale === 'zh' ? 'zh-CN' : 'en-US', {
          year: 'numeric',
          month: 'short',
          day: 'numeric',
          ...(activeTz ? {timeZone: activeTz} : {}),
        })
      : '';

  const hasActiveFilters =
    period !== 'week' ||
    accountId !== 'all' ||
    model !== 'all' ||
    effort !== 'all' ||
    sourceFilter !== 'all' ||
    sessionKey !== '' ||
    searchDraft !== '';

  const resetFilters = () => {
    setPeriod('week');
    setAccountId('all');
    setModel('all');
    setEffort('all');
    setSourceFilter('all');
    setSessionKey('');
    setSearchDraft('');
    setSearch('');
    setSortBy('time');
    setSortDir('desc');
    setPage(1);
    setJumpDraft('');
  };

  const selectSort = (field: RequestLogSortField) => {
    if (sortBy === field) {
      setSortDir(dir => (dir === 'desc' ? 'asc' : 'desc'));
    } else {
      setSortBy(field);
      setSortDir('desc');
    }
    setPage(1);
  };

  const flashExportStatus = (msg: string) => {
    setExportStatus(msg);
    if (exportTimerRef.current) window.clearTimeout(exportTimerRef.current);
    exportTimerRef.current = window.setTimeout(() => setExportStatus(''), 2600);
  };

  const copyText = async (contents: string): Promise<boolean> => {
    try {
      await invokeCommand('copy_result', {text: contents});
      return true;
    } catch {
      if (!navigator.clipboard?.writeText) return false;
      try {
        await navigator.clipboard.writeText(contents);
        return true;
      } catch {
        return false;
      }
    }
  };

  const exportTsv = async (mode: 'copy' | 'download') => {
    if (!snapshot || !snapshot.items.length || busy) return;
    const contents = buildRequestLogsTsv(snapshot.items, {
      privacyMask: prefs.privacyMask,
      locale: locale === 'en' ? 'en' : 'zh',
      timezone: activeTz,
    });
    if (mode === 'copy') {
      const ok = await copyText(contents);
      flashExportStatus(t(ok ? 'logs.tsvCopied' : 'usage.exportFailed'));
      return;
    }
    try {
      const blob = new Blob([contents], {type: 'text/tab-separated-values;charset=utf-8'});
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `claude-local-request-logs-${period}-p${snapshot.page}.tsv`;
      document.body.append(link);
      link.click();
      link.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      flashExportStatus(t('logs.tsvDownloaded'));
    } catch {
      flashExportStatus(t('usage.exportFailed'));
    }
  };

  const exportJson = async () => {
    if (!snapshot || !snapshot.items.length || busy) return;
    const contents = buildRequestLogsJson(snapshot.items, {privacyMask: prefs.privacyMask});
    const ok = await copyText(contents);
    flashExportStatus(t(ok ? 'logs.jsonCopied' : 'usage.exportFailed'));
  };

  const unattributedCount = snapshot?.unattributed_count ?? 0;
  const bannedAccountIds = useMemo(
    () => new Set((snapshot?.available_accounts ?? []).filter(acc => acc.banned).map(acc => acc.id)),
    [snapshot?.available_accounts],
  );

  const accountOptions = useMemo(() => {
    const opts = [{value: 'all', label: t('logs.allAccounts')}];
    for (const acc of snapshot?.available_accounts ?? []) {
      const display = maskDisplayName(acc.name, acc.email ?? null, prefs.privacyMask);
      const suffixes: string[] = [];
      if (acc.current) suffixes.push(t('usage.current'));
      if (acc.banned) suffixes.push(t('identities.ban.badge'));
      opts.push({
        value: acc.id,
        label: suffixes.length > 0 ? `${display} · ${suffixes.join(' · ')}` : display,
      });
    }
    if (snapshot?.has_unattributed || unattributedCount > 0 || accountId === 'unattributed') {
      opts.push({
        value: 'unattributed',
        label:
          unattributedCount > 0
            ? t('logs.unattributedOption', {count: formatUsageNumber(unattributedCount, locale)})
            : t('logs.unattributed'),
      });
    }
    if (accountId !== 'all' && !opts.some(o => o.value === accountId)) {
      opts.push({value: accountId, label: shortHash(accountId, 8)});
    }
    return opts;
  }, [snapshot?.available_accounts, snapshot?.has_unattributed, unattributedCount, accountId, prefs.privacyMask, locale, t]);

  const modelOptions = useMemo(() => {
    const opts = [{value: 'all', label: t('logs.allModels')}];
    for (const m of snapshot?.available_models ?? []) {
      opts.push({
        value: m,
        label: m === 'unknown' ? t('usage.unknownModel') : compactModelLabel(m),
      });
    }
    if (model !== 'all' && !opts.some(o => o.value === model)) {
      opts.push({
        value: model,
        label: model === 'unknown' ? t('usage.unknownModel') : compactModelLabel(model),
      });
    }
    return opts;
  }, [snapshot?.available_models, model, t]);

  const effortOptions = useMemo(() => {
    const opts = [{value: 'all', label: t('logs.allEfforts')}];
    for (const ef of snapshot?.available_efforts ?? []) {
      opts.push({value: ef, label: ef});
    }
    if (effort !== 'all' && effort !== 'none' && !opts.some(o => o.value === effort)) {
      opts.push({value: effort, label: effort});
    }
    opts.push({value: 'none', label: t('logs.effortNone')});
    return opts;
  }, [snapshot?.available_efforts, effort, t]);

  const sourceOptions = useMemo(
    () => [
      {value: 'all', label: t('logs.sourceAll')},
      {value: 'main', label: t('logs.sourceMain')},
      {value: 'subagent', label: t('logs.sourceSubagent')},
      {value: 'slot', label: t('logs.sourceSlot')},
    ],
    [t],
  );

  const tzOptions = useMemo(
    () => [
      {value: 'system', label: t('logs.tzSystem', {tz: systemTzShort})},
      {value: 'Asia/Shanghai', label: t('logs.tzBeijing')},
      {value: 'America/New_York', label: t('logs.tzUsEast')},
      {value: 'UTC', label: t('logs.tzUtc')},
    ],
    [systemTzShort, t],
  );

  const summary = snapshot?.summary;
  const items = snapshot?.items ?? [];
  const totalCount = snapshot?.total_count ?? 0;
  const totalPages = Math.max(1, Math.ceil(totalCount / pageSize));
  const currentPage = Math.min(page, totalPages);
  const pageTokens = useMemo(() => buildPaginationRange(currentPage, totalPages), [currentPage, totalPages]);
  const rangeFrom = totalCount === 0 ? 0 : (currentPage - 1) * pageSize + 1;
  const rangeTo = Math.min(totalCount, currentPage * pageSize);

  const goToPage = (nextPage: number, scrollToTable = false) => {
    const clamped = Math.min(Math.max(1, Math.trunc(nextPage)), totalPages);
    setPage(clamped);
    setJumpDraft('');
    if (scrollToTable) {
      tableCardRef.current?.scrollIntoView({block: 'start'});
    }
  };

  const submitJumpPage = (e: FormEvent) => {
    e.preventDefault();
    const parsed = Number.parseInt(jumpDraft.trim(), 10);
    if (!Number.isFinite(parsed) || parsed < 1) return;
    goToPage(parsed, true);
  };

  return (
    <section className="system-page logs-page">
      <header className="cleanup-title logs-header">
        <h1>{t('logs.title')}</h1>
        <div className="usage-header-actions">
          <span className="usage-update-indicator" role="status">
            <span className={`usage-update-dot${busy ? ' is-busy' : ''}`} aria-hidden="true" />
            <span>{busy ? t('usage.loading') : stamp ? t('usage.updated', {time: stamp}) : t('usage.localOnly')}</span>
          </span>
          <div className="usage-action-group">
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button
                  size="small"
                  variant="secondary"
                  className="usage-export-trigger"
                  disabled={!items.length || busy}
                  aria-label={t('usage.exportMore')}
                  title={t('usage.exportMore')}
                >
                  {t('usage.exportMore')} ▾
                </Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className="identity-menu-content usage-export-menu" align="end" sideOffset={5}>
                  <DropdownMenu.Item className="identity-menu-item" onSelect={() => void exportTsv('copy')}>
                    {t('logs.copyTsv')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className="identity-menu-item" onSelect={() => void exportTsv('download')}>
                    {t('logs.downloadTsv')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="identity-menu-separator" />
                  <DropdownMenu.Item className="identity-menu-item" onSelect={() => void exportJson()}>
                    {t('logs.copyJson')}
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
            <Button
              size="small"
              variant="secondary"
              disabled={busy}
              leftIcon={<Refresh size={15} aria-hidden="true" className={busy ? 'spin' : ''} />}
              onClick={() => setRevision(v => v + 1)}
            >
              {t('usage.refresh')}
            </Button>
          </div>
        </div>
      </header>

      <div className="logs-content">
        {exportStatus && (
          <p className="usage-export-status" role="status">
            {exportStatus}
          </p>
        )}

        <LogsFilterBar
          period={period}
          onPeriodChange={next => {
            setPeriod(next);
            setPage(1);
          }}
          accountId={accountId}
          onAccountIdChange={next => {
            setAccountId(next);
            setPage(1);
          }}
          model={model}
          onModelChange={next => {
            setModel(next);
            setPage(1);
          }}
          sourceFilter={sourceFilter}
          onSourceFilterChange={next => {
            setSourceFilter(next);
            setPage(1);
          }}
          effort={effort}
          onEffortChange={next => {
            setEffort(next);
            setPage(1);
          }}
          searchDraft={searchDraft}
          onSearchDraftChange={setSearchDraft}
          onClearSearch={() => {
            setSearchDraft('');
            setSearch('');
            setPage(1);
          }}
          sessionKey={sessionKey}
          onClearSessionKey={() => {
            setSessionKey('');
            setPage(1);
          }}
          unattributedCount={unattributedCount}
          onToggleUnattributed={() => {
            setAccountId(prev => (prev === 'unattributed' ? 'all' : 'unattributed'));
            setPage(1);
          }}
          tzPref={tzPref}
          onTzPrefChange={next => {
            setTzPref(next);
            setPage(1);
          }}
          hasActiveFilters={hasActiveFilters}
          onResetFilters={resetFilters}
          accountOptions={accountOptions}
          modelOptions={modelOptions}
          sourceOptions={sourceOptions}
          effortOptions={effortOptions}
          tzOptions={tzOptions}
          formatNumber={num}
        />

        {error && (
          <p className="banner-error usage-error" role="alert">
            {t('logs.readFailed')}
          </p>
        )}

        {!snapshot && busy ? (
          <div className="usage-empty" role="status">
            <strong>{t('usage.firstScan')}</strong>
            <span>{t('usage.localOnly')}</span>
          </div>
        ) : (
          <>
            <div className="logs-kpi-grid">
              <div className="settings-card logs-kpi-card">
                <div className="logs-kpi-head">
                  <KpiGlyph kind="requests" />
                  <span>{t('logs.kpiRequests')}</span>
                </div>
                <strong className="logs-kpi-value" title={num(summary?.total_requests ?? 0)}>
                  {num(summary?.total_requests ?? 0)}
                </strong>
                <div className="logs-kpi-sub">
                  <span className="logs-kpi-sub-item">
                    {t('logs.kpiTotalTokens')} <b>{num(summary?.total_tokens ?? 0, true)}</b>
                  </span>
                  {summary?.avg_tokens != null && (
                    <span className="logs-kpi-sub-item">
                      {t('logs.kpiAvgTokens', {tokens: num(Math.round(summary.avg_tokens), true)})}
                    </span>
                  )}
                </div>
              </div>

              <div className="settings-card logs-kpi-card">
                <div className="logs-kpi-head">
                  <KpiGlyph kind="cost" />
                  <span>{t('logs.kpiCost')}</span>
                </div>
                <strong className="logs-kpi-value" title={formatPreciseUsd(summary?.total_cost_usd ?? 0)}>
                  {formatUsdCost(summary?.total_cost_usd ?? 0)}
                </strong>
                <div className="logs-kpi-sub">
                  {summary?.avg_cost_usd != null && (
                    <span className="logs-kpi-sub-item">
                      {t('logs.kpiAvgCost', {cost: formatPreciseUsd(summary.avg_cost_usd)})}
                    </span>
                  )}
                  {(summary?.total_cache_savings_usd ?? 0) > 0 && (
                    <span className="logs-kpi-sub-item">
                      {t('logs.kpiCacheSaved', {cost: formatUsdCost(summary?.total_cache_savings_usd ?? 0, true)})}
                    </span>
                  )}
                </div>
              </div>

              <div className="settings-card logs-kpi-card">
                <div className="logs-kpi-head">
                  <KpiGlyph kind="tps" />
                  <span>{t('logs.kpiAvgTps')}</span>
                </div>
                <strong className="logs-kpi-value">
                  {formatTps(summary?.avg_tps)}
                </strong>
                <div className="logs-kpi-sub">
                  <span className="logs-kpi-sub-item">
                    {t('logs.kpiPeakTps')} <b>{formatTps(summary?.peak_tps, false)}</b>
                  </span>
                  <span className="logs-kpi-sub-item">
                    {t('logs.kpiTimedCount', {count: num(summary?.timed_requests ?? 0, true)})}
                  </span>
                </div>
              </div>

              <div className="settings-card logs-kpi-card">
                <div className="logs-kpi-head">
                  <KpiGlyph kind="latency" />
                  <span>{t('logs.kpiAvgLatency')}</span>
                </div>
                <strong className="logs-kpi-value">
                  {formatDurationMs(summary?.avg_duration_ms)}
                </strong>
                <div className="logs-kpi-sub">
                  <span className="logs-kpi-sub-item">
                    P95 <b>{formatDurationMs(summary?.p95_duration_ms)}</b>
                  </span>
                  <span className="logs-kpi-sub-item">
                    {t('usage.cacheHit')} <b>{percent(summary?.overall_cache_hit_rate)}</b>
                  </span>
                </div>
              </div>
            </div>

            <LogsTable
              tableCardRef={tableCardRef}
              busy={busy}
              isTransitioning={isTransitioning}
              items={items}
              totalCount={totalCount}
              rangeFrom={rangeFrom}
              rangeTo={rangeTo}
              currentPage={currentPage}
              totalPages={totalPages}
              pageSize={pageSize}
              pageTokens={pageTokens}
              jumpDraft={jumpDraft}
              onJumpDraftChange={setJumpDraft}
              onSubmitJumpPage={submitJumpPage}
              onGoToPage={goToPage}
              onPageSizeChange={size => {
                setPageSize(size);
                setPage(1);
                setJumpDraft('');
                tableCardRef.current?.scrollIntoView({block: 'start'});
              }}
              sortBy={sortBy}
              sortDir={sortDir}
              onToggleTimeOrder={() => {
                if (sortBy === 'time') {
                  setSortDir(dir => (dir === 'desc' ? 'asc' : 'desc'));
                } else {
                  setSortBy('time');
                  setSortDir('desc');
                }
                setPage(1);
              }}
              onSelectSort={selectSort}
              activeTz={activeTz}
              activeTzBadge={activeTzBadge}
              referenceYear={referenceYear}
              privacyMask={prefs.privacyMask}
              bannedAccountIds={bannedAccountIds}
              onSelectEntry={setSelectedEntry}
              formatNumber={num}
              formatPercent={percent}
            />
          </>
        )}

        <Disclosure
          className="usage-method settings-card"
          triggerClassName="usage-method-trigger"
          summary={t('logs.methodTitle')}
        >
          <div className="usage-method-body">
            <p>{t('logs.methodTiming')}</p>
            <p>{t('logs.methodTps')}</p>
            <p>{t('logs.methodCost')}</p>
            <p>{t('logs.methodAttribution')}</p>
            {trackingSinceLabel && <p>{t('usage.trackingSince', {date: trackingSinceLabel})}</p>}
            <p>{t('logs.methodPrivacy')}</p>
            {snapshot?.warnings.some(code => code !== 'attribution_gap') && (
              <p>
                {[
                  ...new Set(
                    snapshot.warnings
                      .filter(code => code !== 'attribution_gap')
                      .map(code => t(WARNING_KEYS[code] ?? 'usage.warning.partial')),
                  ),
                ].join(' · ')}
              </p>
            )}
          </div>
        </Disclosure>
      </div>

      <RequestInspectorDialog
        selectedEntry={selectedEntry}
        onClose={() => {
          setSelectedEntry(null);
          setCopiedId(false);
        }}
        activeTz={activeTz}
        activeTzBadge={activeTzBadge}
        privacyMask={prefs.privacyMask}
        bannedAccountIds={bannedAccountIds}
        copiedId={copiedId}
        onCopyHash={hash => {
          void copyText(hash).then(ok => {
            if (ok) {
              setCopiedId(true);
              if (copyIdTimerRef.current) window.clearTimeout(copyIdTimerRef.current);
              copyIdTimerRef.current = window.setTimeout(() => setCopiedId(false), 1800);
            }
          });
        }}
        onFilterSession={nextKey => {
          setSessionKey(nextKey);
          setPage(1);
        }}
        onFocusAccount={onFocusAccount}
        formatNumber={num}
        formatPercent={percent}
      />
    </section>
  );
}
