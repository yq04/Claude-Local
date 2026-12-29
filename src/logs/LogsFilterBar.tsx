/**
 * [INPUT]: 请求日志周期/账号/模型/来源/推理强度/时区/会话/搜索筛选状态、下拉选项列表及重置回调。
 * [OUTPUT]: <LogsFilterBar /> 顶部筛选卡片与未归属提示横幅。
 * [POS]: request-logs.tsx 子模块；保持全部 data-logs-*、Tabs/Select aria-label 与筛选交互 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button, Select, Tabs} from 'cromma-ui';
import {useI18n, type I18nKeyNoParams} from '../i18n';
import {shortHash, writeLogsTimezonePref, type RequestLogSourceFilter, type RequestLogTimezonePref} from '../request-logs-model';
import type {UsagePeriod} from '../usage-model';

const PERIODS: readonly [UsagePeriod, I18nKeyNoParams][] = [
  ['today', 'usage.today'],
  ['yesterday', 'usage.yesterday'],
  ['week', 'usage.week'],
  ['month', 'usage.month'],
  ['all', 'usage.allTime'],
];

export interface SelectOption {
  value: string;
  label: string;
}

export interface LogsFilterBarProps {
  period: UsagePeriod;
  onPeriodChange: (period: UsagePeriod) => void;
  accountId: string;
  onAccountIdChange: (accountId: string) => void;
  model: string;
  onModelChange: (model: string) => void;
  sourceFilter: RequestLogSourceFilter;
  onSourceFilterChange: (sourceFilter: RequestLogSourceFilter) => void;
  effort: string;
  onEffortChange: (effort: string) => void;
  searchDraft: string;
  onSearchDraftChange: (value: string) => void;
  onClearSearch: () => void;
  sessionKey: string;
  onClearSessionKey: () => void;
  unattributedCount: number;
  onToggleUnattributed: () => void;
  tzPref: RequestLogTimezonePref;
  onTzPrefChange: (tz: RequestLogTimezonePref) => void;
  hasActiveFilters: boolean;
  onResetFilters: () => void;
  accountOptions: SelectOption[];
  modelOptions: SelectOption[];
  sourceOptions: SelectOption[];
  effortOptions: SelectOption[];
  tzOptions: SelectOption[];
  formatNumber: (value: number | null | undefined, compact?: boolean) => string;
}

export function LogsFilterBar(props: LogsFilterBarProps) {
  const {
    period,
    onPeriodChange,
    accountId,
    onAccountIdChange,
    model,
    onModelChange,
    sourceFilter,
    onSourceFilterChange,
    effort,
    onEffortChange,
    searchDraft,
    onSearchDraftChange,
    onClearSearch,
    sessionKey,
    onClearSessionKey,
    unattributedCount,
    onToggleUnattributed,
    tzPref,
    onTzPrefChange,
    hasActiveFilters,
    onResetFilters,
    accountOptions,
    modelOptions,
    sourceOptions,
    effortOptions,
    tzOptions,
    formatNumber,
  } = props;
  const {t} = useI18n();

  return (
    <>
      <div className="settings-card logs-filter-card">
        <div className="logs-filter-row">
          <Tabs
            aria-label={t('usage.periodFilter')}
            className="usage-periods"
            value={period}
            onValueChange={v => onPeriodChange(v as UsagePeriod)}
            tabs={PERIODS.map(([value, key]) => ({value, label: t(key)}))}
          />

          <div className="logs-filter-controls">
            <div className="logs-select-wrap">
              <Select
                size="small"
                value={accountId}
                onValueChange={onAccountIdChange}
                aria-label={t('usage.accountFilter')}
                items={accountOptions}
              />
            </div>
            <div className="logs-select-wrap">
              <Select
                size="small"
                value={model}
                onValueChange={onModelChange}
                aria-label={t('logs.modelFilter')}
                items={modelOptions}
              />
            </div>
            <div className="logs-select-wrap">
              <Select
                size="small"
                value={sourceFilter}
                onValueChange={v => onSourceFilterChange(v as RequestLogSourceFilter)}
                aria-label={t('logs.sourceFilter')}
                items={sourceOptions}
              />
            </div>
            <div className="logs-select-wrap">
              <Select
                size="small"
                value={effort}
                onValueChange={onEffortChange}
                aria-label={t('logs.effortFilter')}
                items={effortOptions}
              />
            </div>
          </div>
        </div>

        <div className="logs-search-row">
          <div className="logs-search-box">
            <span className="logs-search-icon" aria-hidden="true">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <circle cx="11" cy="11" r="7.5" />
                <path d="m20 20-3.5-3.5" />
              </svg>
            </span>
            <input
              type="text"
              className="logs-search-input"
              value={searchDraft}
              onChange={e => onSearchDraftChange(e.target.value)}
              placeholder={t('logs.searchPlaceholder')}
              aria-label={t('logs.searchPlaceholder')}
              maxLength={64}
            />
            {searchDraft && (
              <button
                type="button"
                className="logs-search-clear"
                aria-label={t('logs.clearSearch')}
                onClick={onClearSearch}
              >
                ×
              </button>
            )}
          </div>

          {sessionKey && (
            <span className="logs-session-chip" data-logs-session-filter>
              <span>{t('logs.sessionFilterActive', {hash: shortHash(sessionKey)})}</span>
              <button
                type="button"
                aria-label={t('logs.clearSessionFilter')}
                onClick={onClearSessionKey}
              >
                ×
              </button>
            </span>
          )}

          {unattributedCount > 0 && (
            <button
              type="button"
              className={`logs-unattr-chip${accountId === 'unattributed' ? ' is-active' : ''}`}
              data-logs-unattr-chip
              title={t('logs.unattributedNote')}
              onClick={onToggleUnattributed}
            >
              <span className="logs-unattr-dot" aria-hidden="true" />
              <span>{t('logs.unattributedChip', {count: formatNumber(unattributedCount)})}</span>
            </button>
          )}

          <div className="logs-search-meta">
            <div className="logs-select-wrap logs-tz-select" title={t('logs.tzHint')}>
              <Select
                size="small"
                value={tzPref}
                onValueChange={v => {
                  const next = v as RequestLogTimezonePref;
                  writeLogsTimezonePref(next);
                  onTzPrefChange(next);
                }}
                aria-label={t('logs.tzFilter')}
                items={tzOptions}
              />
            </div>
            {hasActiveFilters && (
              <Button size="small" variant="secondary" onClick={onResetFilters}>
                {t('usage.resetFilters')}
              </Button>
            )}
          </div>
        </div>
      </div>

      {accountId === 'unattributed' && (
        <div className="logs-info-banner" role="note" data-logs-unattr-note>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="9.5" />
            <path d="M12 10v6" />
            <circle cx="12" cy="7.2" r="0.6" fill="currentColor" />
          </svg>
          <span>{t('logs.unattributedNote')}</span>
        </div>
      )}
    </>
  );
}
