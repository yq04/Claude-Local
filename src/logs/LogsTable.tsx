/**
 * [INPUT]: 已按严格 queryKey 隔离的当前页日志条目、分页/排序状态、时区元数据、隐私开关与点击行回调。
 * [OUTPUT]: <LogsTable /> 请求日志表格卡片（含顶部区间/时区/快速翻页栏、可排序数值右对齐表格与底部分页跳转栏）。
 * [POS]: request-logs.tsx 子模块；保持全部 data-logs-*、aria-sort 与键盘打开详情行为 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {type FormEvent, type RefObject} from 'react';
import {Select} from 'cromma-ui';
import {useI18n} from '../i18n';
import {maskDisplayName} from '../settings-model';
import {normalizePlanSlug} from '../smart-relay-model';
import {detectModelFamily} from '../usage-model';
import {
  classifyTpsTier,
  compactModelLabel,
  formatDurationMs,
  formatLogTimeFull,
  formatLogTimeShort,
  formatPreciseUsd,
  formatTimezoneBadge,
  formatTps,
  shortHash,
  type RequestLogEntry,
  type RequestLogSortField,
} from '../request-logs-model';

const PAGE_SIZES = [25, 50, 100] as const;

export interface LogsTableProps {
  tableCardRef: RefObject<HTMLElement | null>;
  busy: boolean;
  isTransitioning: boolean;
  items: RequestLogEntry[];
  totalCount: number;
  rangeFrom: number;
  rangeTo: number;
  currentPage: number;
  totalPages: number;
  pageSize: number;
  pageTokens: Array<number | 'ellipsis'>;
  jumpDraft: string;
  onJumpDraftChange: (value: string) => void;
  onSubmitJumpPage: (e: FormEvent) => void;
  onGoToPage: (nextPage: number, scrollToTable?: boolean) => void;
  onPageSizeChange: (size: number) => void;
  sortBy: RequestLogSortField;
  sortDir: 'desc' | 'asc';
  onToggleTimeOrder: () => void;
  onSelectSort: (field: RequestLogSortField) => void;
  activeTz: string | null;
  activeTzBadge: string;
  referenceYear: number;
  privacyMask: boolean;
  bannedAccountIds: Set<string>;
  onSelectEntry: (entry: RequestLogEntry) => void;
  formatNumber: (value: number | null | undefined, compact?: boolean) => string;
  formatPercent: (value: number | null | undefined) => string;
}

export function LogsTable(props: LogsTableProps) {
  const {
    tableCardRef,
    busy,
    isTransitioning,
    items,
    totalCount,
    rangeFrom,
    rangeTo,
    currentPage,
    totalPages,
    pageSize,
    pageTokens,
    jumpDraft,
    onJumpDraftChange,
    onSubmitJumpPage,
    onGoToPage,
    onPageSizeChange,
    sortBy,
    sortDir,
    onToggleTimeOrder,
    onSelectSort,
    activeTz,
    activeTzBadge,
    referenceYear,
    privacyMask,
    bannedAccountIds,
    onSelectEntry,
    formatNumber,
    formatPercent,
  } = props;
  const {t, locale} = useI18n();

  const sortHeader = (field: RequestLogSortField, label: string, align: 'left' | 'center' | 'right' = 'right') => {
    const active = sortBy === field;
    const descending = sortDir === 'desc';
    const alignClass =
      align === 'left'
        ? 'logs-col-align-left'
        : align === 'right'
          ? 'logs-col-align-right'
          : undefined;
    return (
      <th
        scope="col"
        className={alignClass}
        aria-sort={active ? (descending ? 'descending' : 'ascending') : 'none'}
      >
        <button
          type="button"
          className={`usage-sort-button${active ? ' is-active' : ''}`}
          title={t('usage.sortColumn', {column: label})}
          onClick={() => onSelectSort(field)}
        >
          {label}
          <svg
            className="usage-sort-icon"
            width="12"
            height="14"
            viewBox="0 0 12 14"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <path d="m3 5 3-3 3 3" opacity={active && !descending ? 1 : 0.3} />
            <path d="m3 9 3 3 3-3" opacity={active && descending ? 1 : 0.3} />
          </svg>
        </button>
      </th>
    );
  };

  return (
    <section
      className={`settings-card logs-table-card${isTransitioning ? ' is-loading' : ''}`}
      aria-busy={busy}
      ref={tableCardRef}
    >
      <div className="logs-table-bar">
        <div className="logs-table-bar-left">
          <span className="logs-range-text" role="status">
            {totalCount > 0
              ? t('logs.rangeInfo', {
                  from: formatNumber(rangeFrom),
                  to: formatNumber(rangeTo),
                  count: formatNumber(totalCount),
                })
              : t('logs.empty')}
          </span>
          <span className="logs-tz-badge" title={`${activeTz || 'Local'} · ${t('logs.tzHint')}`}>
            {activeTzBadge}
          </span>
          <button
            type="button"
            className={`logs-order-toggle${sortBy === 'time' ? ' is-active' : ''}`}
            data-logs-order-toggle
            onClick={onToggleTimeOrder}
          >
            {sortBy === 'time' && sortDir === 'asc' ? `↑ ${t('logs.sortOldest')}` : `↓ ${t('logs.sortNewest')}`}
          </button>
        </div>

        {totalPages > 1 && (
          <div className="logs-quick-pager" data-logs-top-pager>
            <button
              type="button"
              className="logs-page-btn"
              disabled={currentPage <= 1}
              aria-label={t('logs.firstPage')}
              title={t('logs.firstPage')}
              onClick={() => onGoToPage(1)}
            >
              «
            </button>
            <button
              type="button"
              className="logs-page-btn"
              disabled={currentPage <= 1}
              aria-label={t('usage.previousPage')}
              title={t('usage.previousPage')}
              onClick={() => onGoToPage(currentPage - 1)}
            >
              ‹
            </button>
            <span className="logs-quick-pager-pos">
              {formatNumber(currentPage)} / {formatNumber(totalPages)}
            </span>
            <button
              type="button"
              className="logs-page-btn"
              disabled={currentPage >= totalPages}
              aria-label={t('usage.nextPage')}
              title={t('usage.nextPage')}
              onClick={() => onGoToPage(currentPage + 1)}
            >
              ›
            </button>
            <button
              type="button"
              className="logs-page-btn"
              disabled={currentPage >= totalPages}
              aria-label={t('logs.lastPage')}
              title={t('logs.lastPage')}
              onClick={() => onGoToPage(totalPages)}
            >
              »
            </button>
          </div>
        )}
      </div>

      <div className="logs-table-wrap" role="region" aria-label={t('logs.tableLabel')} tabIndex={0}>
        <table className="logs-table" aria-label={t('logs.tableLabel')}>
          <colgroup>
            <col className="logs-col-time" />
            <col className="logs-col-account" />
            <col className="logs-col-model" />
            <col className="logs-col-tokens" />
            <col className="logs-col-cache" />
            <col className="logs-col-duration" />
            <col className="logs-col-tps" />
            <col className="logs-col-cost" />
          </colgroup>
          <thead>
            <tr>
              {sortHeader('time', t('usage.time'), 'left')}
              <th scope="col" className="logs-col-align-left">{t('usage.account')}</th>
              <th scope="col" className="logs-col-align-left">{t('logs.colModel')}</th>
              {sortHeader('tokens', t('logs.colTokens'), 'right')}
              {sortHeader('cache_hit', t('logs.colCache'), 'right')}
              {sortHeader('duration', t('logs.colDuration'), 'right')}
              {sortHeader('tps', t('logs.colTps'), 'right')}
              {sortHeader('cost', t('logs.colCost'), 'right')}
            </tr>
          </thead>
          <tbody>
            {items.map(entry => {
              const family = detectModelFamily(entry.model);
              const tpsTier = classifyTpsTier(entry.tps);
              const isLegacyTiming = entry.ts_precise === false;
              const displayModel =
                entry.model === 'unknown' ? t('usage.unknownModel') : compactModelLabel(entry.model);
              const displayAccount = entry.account_name
                ? maskDisplayName(entry.account_name, entry.account_email ?? null, privacyMask)
                : null;
              const isAccountBanned = Boolean(
                entry.account_banned || (entry.account_id && bannedAccountIds.has(entry.account_id)),
              );
              const rowTzBadge = formatTimezoneBadge(activeTz, entry.ts_ms);
              const fullTimeTooltip = `${formatLogTimeFull(entry.ts_ms, locale === 'en' ? 'en' : 'zh', activeTz, !isLegacyTiming)} ${rowTzBadge}${isLegacyTiming ? ` · ${t('logs.legacyTimingHint')}` : ''}`;
              return (
                <tr
                  key={entry.event_key}
                  tabIndex={0}
                  onClick={() => onSelectEntry(entry)}
                  onKeyDown={e => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      onSelectEntry(entry);
                    }
                  }}
                >
                  <td className="logs-col-align-left">
                    <div className="logs-time-cell">
                      <span className="logs-time-main" title={fullTimeTooltip}>
                        {formatLogTimeShort(entry.ts_ms, locale === 'en' ? 'en' : 'zh', activeTz, referenceYear)}
                      </span>
                      <span className="logs-time-sub">
                        <span>{shortHash(entry.event_key, 6)}</span>
                        {entry.source_kind === 'slot' && (
                          <span className="logs-source-badge" data-source="slot">{t('logs.sourceSlotShort')}</span>
                        )}
                        {entry.sidechain && (
                          <span className="logs-source-badge" data-source="subagent">{t('logs.sourceSubagentShort')}</span>
                        )}
                        {isLegacyTiming && (
                          <span className="logs-source-badge" data-source="archived" title={t('logs.legacyTimingHint')}>
                            {t('logs.legacyTimingBadge')}
                          </span>
                        )}
                      </span>
                    </div>
                  </td>
                  <td className="logs-col-align-left">
                    <div className="logs-account-cell">
                      {displayAccount ? (
                        <span className="logs-account-row">
                          <span
                            className="logs-account-name"
                            title={privacyMask ? undefined : entry.account_name ?? undefined}
                          >
                            {displayAccount}
                          </span>
                          {entry.account_plan && (
                            <span
                              className="identity-plan-pill"
                              data-plan-tier={normalizePlanSlug(entry.account_plan)}
                            >
                              {entry.account_plan}
                            </span>
                          )}
                          {isAccountBanned && (
                            <span className="usage-banned-pill" data-logs-account-banned>
                              {t('identities.ban.badge')}
                            </span>
                          )}
                        </span>
                      ) : (
                        <span className="logs-account-unattr" title={t('logs.unattributedNote')}>
                          {t('logs.unattributed')}
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="logs-col-align-left">
                    <div className="logs-model-cell">
                      <span className="logs-model-primary">
                        {family.label && (
                          <em className="usage-model-family" data-family={family.key}>
                            {family.label}
                          </em>
                        )}
                        <span className="logs-model-name" title={entry.model}>
                          {displayModel}
                        </span>
                      </span>
                      {(entry.effort || entry.speed || entry.tool_count > 0) && (
                        <span className="logs-model-tags">
                          {entry.effort && (
                            <span className="usage-effort-badge" data-effort={entry.effort}>
                              {entry.effort}
                            </span>
                          )}
                          {entry.speed && entry.speed !== 'standard' && (
                            <span className="logs-mini-pill" data-speed={entry.speed}>
                              {entry.speed}
                            </span>
                          )}
                          {entry.tool_count > 0 && (
                            <span className="logs-mini-pill" data-tools="true">
                              {t('logs.toolsBadge', {count: entry.tool_count})}
                            </span>
                          )}
                        </span>
                      )}
                    </div>
                  </td>
                  <td
                    className="logs-col-align-right"
                    title={`${formatNumber(entry.total_tokens)} · ${t('usage.input')} ${formatNumber(entry.input_tokens)} · ${t('usage.output')} ${formatNumber(entry.output_tokens)} · ${t('usage.cacheWrite')} ${formatNumber(entry.cache_creation_tokens)} · ${t('usage.cacheRead')} ${formatNumber(entry.cache_read_tokens)}`}
                  >
                    <div className="logs-tokens-cell">
                      <span className="logs-tokens-total">{formatNumber(entry.total_tokens, true)}</span>
                      <span className="logs-tokens-io">
                        {t('usage.output')} {formatNumber(entry.output_tokens, true)}
                      </span>
                    </div>
                  </td>
                  <td
                    className="logs-col-align-right"
                    title={`${t('usage.cacheWrite')}: ${formatNumber(entry.cache_creation_tokens, true)} · ${t('usage.cacheRead')}: ${formatNumber(entry.cache_read_tokens, true)}`}
                  >
                    {formatPercent(entry.cache_hit_rate)}
                  </td>
                  <td
                    className="logs-col-align-right"
                    title={entry.duration_ms == null && isLegacyTiming ? t('logs.legacyTimingHint') : undefined}
                  >
                    {entry.duration_ms != null ? (
                      <span>{formatDurationMs(entry.duration_ms)}</span>
                    ) : (
                      <span className="logs-muted-dash">—</span>
                    )}
                  </td>
                  <td className="logs-col-align-right">
                    {entry.tps != null ? (
                      <span className="logs-tps-pill" data-tier={tpsTier}>
                        {formatTps(entry.tps, false)}
                      </span>
                    ) : (
                      <span className="logs-muted-dash">—</span>
                    )}
                  </td>
                  <td className="logs-cost-cell logs-col-align-right" title={formatPreciseUsd(entry.estimated_cost_usd)}>
                    {formatPreciseUsd(entry.estimated_cost_usd)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {!items.length && (
          <p className="usage-model-empty" role="status">
            {t('logs.empty')}
          </p>
        )}
      </div>

      {totalCount > 0 && (
        <div className="logs-pagination" data-logs-pagination>
          <span className="logs-pagination-info" role="status">
            {t('logs.pageInfo', {
              count: formatNumber(totalCount),
              page: formatNumber(currentPage),
              pages: formatNumber(totalPages),
            })}
          </span>
          <div className="logs-pagination-controls">
            <div className="logs-page-size">
              <span>{t('logs.perPage')}</span>
              <Select
                size="small"
                value={String(pageSize)}
                onValueChange={v => onPageSizeChange(Number(v))}
                aria-label={t('logs.perPage')}
                items={PAGE_SIZES.map(n => ({value: String(n), label: String(n)}))}
              />
            </div>

            <div className="logs-pager-buttons" role="navigation" aria-label={t('logs.tableLabel')}>
              <button
                type="button"
                className="logs-page-btn"
                disabled={currentPage <= 1}
                title={t('logs.firstPage')}
                aria-label={t('logs.firstPage')}
                onClick={() => onGoToPage(1, true)}
              >
                «
              </button>
              <button
                type="button"
                className="logs-page-btn"
                disabled={currentPage <= 1}
                onClick={() => onGoToPage(currentPage - 1, true)}
              >
                {t('usage.previousPage')}
              </button>
              {pageTokens.map((token, idx) =>
                token === 'ellipsis' ? (
                  <span key={`e-${idx}`} className="logs-page-ellipsis" aria-hidden="true">
                    …
                  </span>
                ) : (
                  <button
                    key={token}
                    type="button"
                    className={`logs-page-btn${token === currentPage ? ' is-current' : ''}`}
                    aria-current={token === currentPage ? 'page' : undefined}
                    onClick={() => onGoToPage(token, true)}
                  >
                    {token}
                  </button>
                ),
              )}
              <button
                type="button"
                className="logs-page-btn"
                disabled={currentPage >= totalPages}
                onClick={() => onGoToPage(currentPage + 1, true)}
              >
                {t('usage.nextPage')}
              </button>
              <button
                type="button"
                className="logs-page-btn"
                disabled={currentPage >= totalPages}
                title={t('logs.lastPage')}
                aria-label={t('logs.lastPage')}
                onClick={() => onGoToPage(totalPages, true)}
              >
                »
              </button>
            </div>

            {totalPages > 1 && (
              <form className="logs-page-jump" onSubmit={onSubmitJumpPage}>
                <label htmlFor="logs-jump-input">{t('logs.jumpToPage')}</label>
                <input
                  id="logs-jump-input"
                  type="number"
                  min={1}
                  max={totalPages}
                  inputMode="numeric"
                  className="logs-page-jump-input"
                  placeholder={String(currentPage)}
                  aria-label={t('logs.jumpPageLabel')}
                  value={jumpDraft}
                  onChange={e => onJumpDraftChange(e.target.value)}
                />
                <button
                  type="submit"
                  className="logs-page-btn"
                  disabled={!jumpDraft.trim()}
                >
                  {t('logs.jumpConfirm')}
                </button>
              </form>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
