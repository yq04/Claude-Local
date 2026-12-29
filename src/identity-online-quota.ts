/**
 * [INPUT]: 在线额度状态/原因白名单、持久批次结果契约、前台轮询设置与订阅重置元数据（含浏览器自动同步与手动充值/到期日历）。
 * [OUTPUT]: 批次/额度纯模型（含未知/过期目标过滤 buildStaleOrUnknownBatchTargets 与零计数子句过滤）、重置卡到期紧急度分级（<=1h/<=24h，仅按逐份 grant 的真实未过期到期）与重置次数新鲜/待核对双态（正余额不凭本地时钟隐藏）、订阅到期短标签（MM/DD）与 +1 自然月推算、独立浏览器失败与原生调度门禁倒计时、严格新5h确认、单例快照订阅、受限迁移和显式设置IPC。
 * [POS]: 仅原生owner调度唤醒；前端桥不设唤醒timer、不读取凭据或发HTTP，不写额度账本。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {SPEC_ONLINE_QUOTA_FRONTEND_REASONS, type SpecOnlineQuotaReason} from './generated/specs';
import type {I18nKeyNoParams, TranslateFn} from './i18n';
import type { IdentitySubscriptionMetadata, ManualResetGrant } from './identity-model';
import { evaluateQuota, type QuotaInput } from './identity-quota';

const BROWSER_FALLBACK_KEYS: Record<BrowserFallbackStatus, I18nKeyNoParams> = {
  profile_not_running: 'quotaOnline.browserFallback.profile_not_running',
  unavailable: 'quotaOnline.browserFallback.unavailable',
  deadline_exceeded: 'quotaOnline.browserFallback.deadline_exceeded',
  cancelled: 'quotaOnline.browserFallback.cancelled',
  account_mismatch: 'quotaOnline.browserFallback.account_mismatch',
  identity_unavailable: 'quotaOnline.browserFallback.identity_unavailable',
  invalid_response: 'quotaOnline.browserFallback.invalid_response',
  no_quota_update: 'quotaOnline.browserFallback.no_quota_update',
  usage_unavailable: 'quotaOnline.browserFallback.usage_unavailable',
  web_auth_required: 'quotaOnline.browserFallback.web_auth_required',
  web_access_denied: 'quotaOnline.browserFallback.web_access_denied',
  request_timeout: 'quotaOnline.browserFallback.request_timeout',
  bridge_version_mismatch: 'quotaOnline.browserFallback.bridge_version_mismatch',
};

const WAKEUP_GATE_KEYS: Partial<Record<OnlineQuotaReason, I18nKeyNoParams>> = {
  auth_required: 'wakeup.gate.auth_required',
  outcome_unknown: 'wakeup.gate.outcome_unknown',
  cli_active: 'wakeup.gate.cli_active',
  low_7d_quota: 'wakeup.gate.low_7d_quota',
  disabled_by_user: 'wakeup.gate.disabled_by_user',
  capability_blocked: 'wakeup.gate.capability_blocked',
  not_expired: 'wakeup.gate.not_expired',
  already_woken: 'wakeup.gate.already_woken',
  scheduler_busy: 'wakeup.gate.scheduler_busy',
  scheduler_unavailable: 'wakeup.gate.scheduler_unavailable',
  backoff_cooldown: 'wakeup.gate.backoff_cooldown',
  route_required: 'wakeup.gate.route_required',
};

const RUNTIME_REASON_KEYS: Record<'probe' | 'execute', Record<NonNullable<OnlineQuotaResult['runtime_reason']>, I18nKeyNoParams>> = {
  probe: {
    missing_resource: 'quotaOnline.runtime.probe.missingResource',
    no_compatible_runtime: 'quotaOnline.runtime.probe.noCompatibleRuntime',
    missing_dependency: 'quotaOnline.runtime.probe.missingDependency',
    probe_failed: 'quotaOnline.runtime.probe.probeFailed',
    timeout: 'quotaOnline.runtime.probe.timeout',
    invalid_response: 'quotaOnline.runtime.probe.invalidResponse',
  },
  execute: {
    missing_resource: 'quotaOnline.runtime.execute.missingResource',
    no_compatible_runtime: 'quotaOnline.runtime.execute.noCompatibleRuntime',
    missing_dependency: 'quotaOnline.runtime.execute.missingDependency',
    probe_failed: 'quotaOnline.runtime.execute.probeFailed',
    timeout: 'quotaOnline.runtime.execute.timeout',
    invalid_response: 'quotaOnline.runtime.execute.invalidResponse',
  },
};

const ONLINE_REASON_KEYS: Partial<Record<OnlineQuotaReason, I18nKeyNoParams>> = {
  unsupported_proxy: 'quotaOnline.reason.unsupportedProxy',
  route_changed: 'quotaOnline.reason.routeChanged',
  auth_required: 'quotaOnline.reason.authRequired',
  rate_limited: 'quotaOnline.reason.rateLimited',
};

export type OnlineQuotaStatus =
  | 'updated'
  | 'cached'
  | 'cooldown'
  | 'auth_required'
  | 'unavailable'
  | 'rate_limited'
  | 'network_error'
  | 'invalid_response'
  | 'account_mismatch'
  | 'route_unavailable'
  | 'cancelled'
  | 'not_run'
  | 'deadline_exceeded';

export const ONLINE_QUOTA_REASONS = SPEC_ONLINE_QUOTA_FRONTEND_REASONS;
export type OnlineQuotaReason = SpecOnlineQuotaReason;
export type OnlineQuotaStage = 'route' | 'commit' | 'profile' | 'usage' | 'messages' | 'exit_check' | 'scheduler';
export type BrowserFallbackStatus = 'profile_not_running' | 'unavailable' | 'deadline_exceeded' | 'cancelled'
  | 'account_mismatch' | 'identity_unavailable' | 'invalid_response' | 'no_quota_update'
  | 'usage_unavailable' | 'web_auth_required' | 'web_access_denied' | 'request_timeout'
  | 'bridge_version_mismatch';
export type OnlineQuotaRouteMode = 'account_proxy' | 'host_system';
export type OnlineQuotaRetryScope = 'oauth' | 'all';

export interface OnlineQuotaResult {
  status: OnlineQuotaStatus;
  observed_at_ms?: number;
  last_observed_at_ms?: number;
  retry_at_ms?: number;
  updated_windows?: string[];
  source?: 'oauth' | 'browser';
  reason?: OnlineQuotaReason;
  stage?: OnlineQuotaStage;
  route_mode?: OnlineQuotaRouteMode;
  retry_scope?: OnlineQuotaRetryScope;
  browser_fallback_status?: BrowserFallbackStatus;
  verified_at_ms?: number;
  runtime_stage?: 'probe' | 'execute';
  runtime_reason?: 'missing_resource' | 'no_compatible_runtime' | 'missing_dependency' | 'probe_failed' | 'timeout' | 'invalid_response';
  wakeup_effect?: 'request_accepted' | 'quota_observed' | 'new_5h_confirmed' | 'outcome_unknown';
  wakeup_5h_reset_at?: number;
  wakeup_audit_status?: 'written' | 'unavailable';
}

export function formatOnlineQuotaStatus(
  result: OnlineQuotaResult | null | undefined,
  nowMs: number,
  t: TranslateFn
): { message: string; isError: boolean } {
  if (!result) return { message: '', isError: false };

  if (result.browser_fallback_status) {
    return {message: t(BROWSER_FALLBACK_KEYS[result.browser_fallback_status]), isError: true};
  }
  if (result.stage === 'scheduler') {
    const seconds = result.retry_at_ms && result.retry_at_ms > nowMs
      ? Math.ceil((result.retry_at_ms - nowMs) / 1000) : 0;
    const gateKey = (result.reason && WAKEUP_GATE_KEYS[result.reason]) ?? 'wakeup.gate.scheduler_unavailable';
    return {message: `${t(gateKey)}${seconds > 0 ? ` ${t('wakeup.retryIn', {seconds})}` : ''}`, isError: true};
  }

  if (result.runtime_reason) {
    const stage = result.runtime_stage === 'execute' ? 'execute' : 'probe';
    return {message: t(RUNTIME_REASON_KEYS[stage][result.runtime_reason]), isError: true};
  }
  if (result.reason && result.status !== 'cooldown' && result.status !== 'rate_limited') {
    const mappedReason = ONLINE_REASON_KEYS[result.reason];
    if (mappedReason) return {message: t(mappedReason), isError: result.reason !== 'rate_limited' || result.retry_scope !== 'oauth'};
  }
  if (result.status === 'updated' && (!Array.isArray(result.updated_windows) || result.updated_windows.length === 0)) {
    return {message: t('quotaOnline.status.invalidResponse'), isError: true};
  }

  const cooldownSec = result.retry_at_ms && result.retry_at_ms > nowMs
    ? Math.max(1, Math.ceil((result.retry_at_ms - nowMs) / 1000))
    : 0;

  switch (result.status) {
    case 'updated':
      return { message: t('quotaOnline.status.updated'), isError: false };
    case 'cached':
      return { message: t('quotaOnline.status.cached'), isError: false };
    case 'cooldown':
      return {
        message: cooldownSec > 0
          ? t('quotaOnline.status.cooldownWithTime', { v0: cooldownSec })
          : t('quotaOnline.status.cooldown'),
        isError: false,
      };
    case 'rate_limited':
      return {
        message: cooldownSec > 0
          ? t('quotaOnline.status.rateLimitedWithTime', { v0: cooldownSec })
          : t('quotaOnline.status.rateLimited'),
        isError: true,
      };
    case 'auth_required':
      return { message: t('quotaOnline.status.authRequired'), isError: true };
    case 'account_mismatch':
      return { message: t('quotaOnline.status.accountMismatch'), isError: true };
    case 'route_unavailable':
      return { message: t('quotaOnline.status.routeUnavailable'), isError: true };
    case 'cancelled':
      return { message: t('quotaOnline.status.cancelled'), isError: false };
    case 'not_run':
      return { message: t('quotaOnline.status.notRun'), isError: false };
    case 'deadline_exceeded':
      return { message: t('quotaOnline.status.deadlineExceeded'), isError: true };
    case 'network_error':
      return { message: t('quotaOnline.status.networkError'), isError: true };
    case 'invalid_response':
      return { message: t('quotaOnline.status.invalidResponse'), isError: true };
    case 'unavailable':
    default:
      return { message: t('quotaOnline.status.unavailable'), isError: true };
  }
}

export interface SubscriptionResetDisplay {
  hasAnyData: boolean;
  emptyNotice?: string;
  billing?: {
    kind: 'next_renewal' | 'access_until';
    label: string;
    formattedDate: string;
    rawDate: number;
    observedAtMs?: number | null;
    stale: boolean;
  };
  manualResets?: {
    remaining: number;
    label: string;
    observedAtMs?: number | null;
    validUntil?: number | null;
    /** Best known real expiry (seconds): next expiring grant end (null if unbounded), or legacy sub-24h valid_until. */
    realExpiresAt?: number | null;
    source?: 'browser' | 'manual' | null;
    expiryYmd?: string | null;
    stale: boolean;
    usable: boolean;
    /** Kept for compatibility; positive synced resets are never silently hidden locally. */
    ended: boolean;
    /** Stale freshness window or elapsed local expiry: re-sync on claude.ai to confirm. */
    needsResync: boolean;
    expiresInSec?: number | null;
    urgency: 'critical' | 'soon' | 'normal';
  };
}

export function formatSubscriptionAndResets(
  meta: IdentitySubscriptionMetadata | null | undefined,
  locale: string,
  t: (key: string) => string,
  nowMs = Date.now()
): SubscriptionResetDisplay {
  if (!meta) {
    return {
      hasAnyData: false,
      emptyNotice: t('identityCard.noSubscriptionOrResetData'),
    };
  }

  const isKnownKind = meta.billing_date_kind === 'next_renewal' || meta.billing_date_kind === 'access_until';
  const hasBilling = isKnownKind && typeof meta.billing_date === 'number' && Number.isFinite(meta.billing_date) && meta.billing_date > 0;
  const hasResets = typeof meta.manual_resets_remaining === 'number' && Number.isInteger(meta.manual_resets_remaining) && meta.manual_resets_remaining >= 0;

  if (!hasBilling && !hasResets) {
    return {
      hasAnyData: false,
      emptyNotice: t('identityCard.noSubscriptionOrResetData'),
    };
  }

  let billing: SubscriptionResetDisplay['billing'] | undefined;
  if (hasBilling) {
    const kind = meta.billing_date_kind === 'access_until' ? 'access_until' : 'next_renewal';
    const observedAtMs = meta.billing_observed_at_ms ?? meta.metadata_observed_at_ms ?? null;
    const dateObj = new Date(meta.billing_date! * 1000);
    const formattedDate = Number.isFinite(dateObj.getTime())
      ? dateObj.toLocaleDateString(locale === 'zh' ? 'zh-CN' : 'en-US', {
          year: 'numeric',
          month: 'short',
          day: 'numeric',
        })
      : '';
    billing = {
      kind,
      label: kind === 'access_until' ? t('identityCard.accessUntil') : t('identityCard.nextRenewal'),
      formattedDate,
      rawDate: meta.billing_date!,
      observedAtMs,
      stale: !observedAtMs || nowMs - observedAtMs > 30 * 24 * 60 * 60 * 1000,
    };
  }

  let manualResets: SubscriptionResetDisplay['manualResets'] | undefined;
  if (hasResets) {
    const remaining = meta.manual_resets_remaining!;
    const observedAtMs = meta.manual_resets_observed_at_ms ?? meta.metadata_observed_at_ms ?? null;
    const validUntil = meta.manual_resets_valid_until ?? null;
    // valid_until is capped at observation + 24h as a freshness bound. Older syncs without
    // per-grant slices fall back to manual_resets_grant_ends_at or a sub-24h valid_until.
    const grantEndsAt = typeof meta.manual_resets_grant_ends_at === 'number' && Number.isFinite(meta.manual_resets_grant_ends_at) && meta.manual_resets_grant_ends_at > 0
      ? meta.manual_resets_grant_ends_at
      : null;
    const cappedBound = observedAtMs ? Math.floor(observedAtMs / 1000) + 24 * 60 * 60 - 60 : null;
    const legacyExpiresAt = grantEndsAt ?? (validUntil !== null && cappedBound !== null && validUntil < cappedBound ? validUntil : null);
    const validGrants = remaining > 0 && Array.isArray(meta.manual_resets_grants)
      ? meta.manual_resets_grants.filter((g): g is ManualResetGrant =>
          Boolean(g) && typeof g.resets_left === 'number' && Number.isInteger(g.resets_left) && g.resets_left > 0
        )
      : [];
    let realExpiresAt: number | null;
    if (validGrants.length > 0) {
      const finiteEnds = validGrants
        .map(g => g.ends_at)
        .filter((end): end is number => typeof end === 'number' && Number.isFinite(end) && end > 0);
      const futureEnds = finiteEnds.filter(end => end * 1000 > nowMs);
      const hasUnbounded = validGrants.some(g => g.ends_at == null);
      if (futureEnds.length > 0) {
        realExpiresAt = Math.min(...futureEnds);
      } else if (hasUnbounded) {
        realExpiresAt = null;
      } else if (finiteEnds.length > 0) {
        realExpiresAt = Math.max(...finiteEnds);
      } else {
        realExpiresAt = null;
      }
    } else {
      realExpiresAt = remaining > 0 ? legacyExpiresAt : null;
    }
    const isManualSource = meta.manual_resets_source === 'manual';
    const baseStale = isManualSource
      ? false
      : (!observedAtMs || nowMs - observedAtMs > 24 * 60 * 60 * 1000 ||
        !validUntil || validUntil * 1000 <= nowMs);
    const localExpiryElapsed = remaining > 0 && realExpiresAt !== null && realExpiresAt * 1000 <= nowMs;
    const stale = baseStale || localExpiryElapsed;
    // Never silently hide a previously synced positive reset balance based on local clock passage.
    const ended = false;
    const usable = !stale && (isManualSource || remaining === 0 || validUntil !== null);
    const needsResync = stale;
    const expiresInSec =
      usable && remaining > 0 && realExpiresAt !== null && realExpiresAt * 1000 > nowMs
        ? Math.max(1, Math.floor((realExpiresAt * 1000 - nowMs) / 1000))
        : null;
    const urgency: 'critical' | 'soon' | 'normal' =
      expiresInSec === null
        ? 'normal'
        : expiresInSec <= 3600
          ? 'critical'
          : expiresInSec <= 86400
            ? 'soon'
            : 'normal';
    manualResets = {
      remaining,
      label: t('identityCard.manualResetsRemaining'),
      observedAtMs,
      validUntil,
      realExpiresAt,
      source: meta.manual_resets_source ?? null,
      expiryYmd: meta.manual_resets_expiry_ymd ?? null,
      stale,
      usable,
      ended,
      needsResync,
      expiresInSec,
      urgency,
    };
  }

  return {
    hasAnyData: true,
    billing,
    manualResets,
  };
}

function daysInCalendarMonth(year: number, month: number): number {
  if (month === 2) {
    const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
    return leap ? 29 : 28;
  }
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

export function isValidCalendarYmd(ymd: string | null | undefined): ymd is string {
  if (typeof ymd !== 'string') return false;
  const trimmed = ymd.trim();
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(trimmed);
  if (!match) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (year < 2020 || year > 2100 || month < 1 || month > 12) return false;
  return day >= 1 && day <= daysInCalendarMonth(year, month);
}

export function addOneCalendarMonthYmd(ymd: string | null | undefined): string | null {
  if (!isValidCalendarYmd(ymd)) return null;
  const [yStr, mStr, dStr] = ymd.trim().split('-');
  const year = Number(yStr);
  const month = Number(mStr);
  const day = Number(dStr);
  const nextYear = month === 12 ? year + 1 : year;
  const nextMonth = month === 12 ? 1 : month + 1;
  if (nextYear > 2100) return null;
  const nextDay = Math.min(day, daysInCalendarMonth(nextYear, nextMonth));
  return `${String(nextYear).padStart(4, '0')}-${String(nextMonth).padStart(2, '0')}-${String(nextDay).padStart(2, '0')}`;
}

export function formatYmdAsShortMd(ymd: string | null | undefined): string | null {
  if (!isValidCalendarYmd(ymd)) return null;
  const [, mm, dd] = ymd.trim().split('-');
  return `${mm}/${dd}`;
}

export function epochSecToCalendarYmd(epochSec: number | null | undefined): string | null {
  if (typeof epochSec !== 'number' || !Number.isFinite(epochSec) || epochSec <= 0) return null;
  const dt = new Date(epochSec * 1000);
  if (!Number.isFinite(dt.getTime())) return null;
  const year = dt.getFullYear();
  if (year < 2020 || year > 2100) return null;
  const month = String(dt.getMonth() + 1).padStart(2, '0');
  const day = String(dt.getDate()).padStart(2, '0');
  return `${String(year).padStart(4, '0')}-${month}-${day}`;
}

export interface SubscriptionExpiryBadge {
  shortMd: string;
  fullYmd: string;
  rechargeYmd: string | null;
  rechargeShortMd: string | null;
  source: 'browser' | 'manual' | 'summary';
}

export function formatSubscriptionExpiryBadge(
  meta: (IdentitySubscriptionMetadata & { subscription_expires_at?: number | null }) | null | undefined
): SubscriptionExpiryBadge | null {
  if (!meta) return null;
  const rechargeYmd = isValidCalendarYmd(meta.subscription_recharge_ymd)
    ? meta.subscription_recharge_ymd.trim()
    : null;
  const rechargeShortMd = formatYmdAsShortMd(rechargeYmd);

  if (isValidCalendarYmd(meta.subscription_expiry_ymd)) {
    const fullYmd = meta.subscription_expiry_ymd.trim();
    const shortMd = formatYmdAsShortMd(fullYmd);
    if (shortMd) {
      return {
        shortMd,
        fullYmd,
        rechargeYmd,
        rechargeShortMd,
        source: meta.subscription_date_source === 'browser' ? 'browser' : 'manual',
      };
    }
  }

  const isKnownKind = meta.billing_date_kind === 'next_renewal' || meta.billing_date_kind === 'access_until';
  if (isKnownKind && typeof meta.billing_date === 'number' && Number.isFinite(meta.billing_date) && meta.billing_date > 0) {
    const fullYmd = epochSecToCalendarYmd(meta.billing_date);
    const shortMd = formatYmdAsShortMd(fullYmd);
    if (fullYmd && shortMd) {
      return {
        shortMd,
        fullYmd,
        rechargeYmd,
        rechargeShortMd,
        source: meta.subscription_date_source === 'manual' ? 'manual' : 'browser',
      };
    }
  }

  if (typeof meta.subscription_expires_at === 'number' && Number.isFinite(meta.subscription_expires_at) && meta.subscription_expires_at > 0) {
    const fullYmd = epochSecToCalendarYmd(meta.subscription_expires_at);
    const shortMd = formatYmdAsShortMd(fullYmd);
    if (fullYmd && shortMd) {
      return {
        shortMd,
        fullYmd,
        rechargeYmd,
        rechargeShortMd,
        source: 'summary',
      };
    }
  }

  return null;
}

export interface SchedulerOptions {
  intervalMs?: number;
  isForeground: () => boolean;
  poll: (generation: number) => Promise<OnlineQuotaResult | null | undefined>;
  onResult?: (result: OnlineQuotaResult | null | undefined, generation: number) => void;
  now?: () => number;
}

export class ForegroundQuotaScheduler {
  private enabled = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private currentGeneration = 0;
  private destroyed = false;
  private running = false;
  private nextRunAtMs = 0;

  private readonly intervalMs: number;
  private readonly isForeground: () => boolean;
  private readonly poll: (generation: number) => Promise<OnlineQuotaResult | null | undefined>;
  private readonly onResult?: (result: OnlineQuotaResult | null | undefined, generation: number) => void;
  private readonly now: () => number;

  constructor(options: SchedulerOptions) {
    this.intervalMs = options.intervalMs ?? 180_000;
    this.isForeground = options.isForeground;
    this.poll = options.poll;
    this.onResult = options.onResult;
    this.now = options.now ?? (() => Date.now());
  }

  public isEnabled(): boolean {
    return this.enabled;
  }

  public getGeneration(): number {
    return this.currentGeneration;
  }

  public setEnabled(enable: boolean, immediatePoll = true): void {
    if (this.destroyed) return;
    if (this.enabled === enable) return;
    this.enabled = enable;

    if (!enable) {
      this.clearPendingTimer();
    } else {
      if (immediatePoll && this.isForeground()) {
        void this.triggerPoll();
      } else {
        this.scheduleNext(this.intervalMs);
      }
    }
  }

  public onForegroundChange(): void {
    if (this.destroyed || !this.enabled) return;
    if (this.isForeground()) {
      // If we are now foreground and have no pending timer or overdue
      if (!this.running && (!this.timer || this.nextRunAtMs <= this.now())) {
        void this.triggerPoll();
      }
    } else {
      // Background: pause timer
      this.clearPendingTimer();
    }
  }

  public invalidate(): void {
    this.currentGeneration++;
    this.clearPendingTimer();
    if (this.enabled && this.isForeground()) {
      this.scheduleNext(this.intervalMs);
    }
  }

  public destroy(): void {
    this.destroyed = true;
    this.enabled = false;
    this.clearPendingTimer();
    this.currentGeneration++;
  }

  private clearPendingTimer(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }

  private scheduleNext(delayMs: number): void {
    this.clearPendingTimer();
    if (this.destroyed || !this.enabled) return;
    const boundedDelay = Math.max(50, delayMs);
    this.nextRunAtMs = this.now() + boundedDelay;
    this.timer = setTimeout(() => {
      this.timer = null;
      if (!this.destroyed && this.enabled) {
        if (this.isForeground()) {
          void this.triggerPoll();
        } else {
          // Stay paused until foreground
        }
      }
    }, boundedDelay);
  }

  private async triggerPoll(): Promise<void> {
    if (this.destroyed || !this.enabled || this.running) return;
    if (!this.isForeground()) return;

    this.running = true;
    const generation = this.currentGeneration;
    let nextDelay = this.intervalMs;

    try {
      const result = await this.poll(generation);
      if (this.destroyed || generation !== this.currentGeneration) {
        return;
      }
      this.onResult?.(result, generation);

      if (result?.retry_at_ms && result.retry_at_ms > this.now()) {
        const cooldownMs = result.retry_at_ms - this.now();
        // Wait at least cooldown or interval
        nextDelay = Math.max(nextDelay, cooldownMs);
      }
    } catch {
      // On failure, keep existing data and schedule next standard interval
    } finally {
      this.running = false;
      if (!this.destroyed && this.enabled) {
        this.scheduleNext(nextDelay);
      }
    }
  }
}

export function isExpectedCurrentTarget(
  currentState: { active?: string | null; current?: { quota_identity?: string | null } | null } | null | undefined,
  frozen: { active?: string | null; expectedIdentity: string }
): boolean {
  if (!frozen.expectedIdentity || !currentState) return false;
  return (
    currentState.active === frozen.active &&
    currentState.current?.quota_identity === frozen.expectedIdentity
  );
}

export function isExpectedSavedTarget(
  currentState: { summaries?: Record<string, { quota_identity?: string | null }> } | null | undefined,
  frozen: { targetId: string; expectedIdentity: string }
): boolean {
  if (!frozen.expectedIdentity || !currentState?.summaries) return false;
  return currentState.summaries[frozen.targetId]?.quota_identity === frozen.expectedIdentity;
}

export interface QuotaBatchTarget {
  account_id: 'current' | string;
  expected_identity: string;
}

export interface QuotaBatchProgress {
  request_id: string;
  account_id: string;
  expected_identity: string;
  result: OnlineQuotaResult;
  completed: number;
  total: number;
  state?: QuotaBatchState;
}

export interface BatchQuotaResult {
  request_id: string;
  results: Array<{
    account_id: string;
    expected_identity: string;
    result: OnlineQuotaResult;
  }>;
  completed: number;
  total: number;
  state: QuotaBatchState;
  targets: QuotaBatchTarget[];
  started_at_ms: number;
  deadline_at_ms: number;
}

export type QuotaBatchState = 'queued' | 'running' | 'cancelling' | 'completed' | 'cancelled' | 'deadline_exceeded';

export function isTerminalBatchState(state: QuotaBatchState | null | undefined): boolean {
  return state === 'completed' || state === 'cancelled' || state === 'deadline_exceeded';
}

export function isMatchingBatchTarget(
  target: QuotaBatchTarget | null | undefined,
  currentFingerprint: string | null | undefined
): boolean {
  return !!target && /^[0-9a-f]{64}$/i.test(target.expected_identity) &&
    typeof currentFingerprint === 'string' &&
    target.expected_identity.toLowerCase() === currentFingerprint.toLowerCase();
}

export interface BatchProgressSummary {
  inProgress: boolean;
  requestId: string | null;
  state?: QuotaBatchState;
  total: number;
  completed: number;
  successCount: number;
  cachedCount?: number;
  cooldownCount?: number;
  authRequiredCount: number;
  errorCount: number;
  notRunCount?: number;
  deadlineAtMs?: number;
}

export function summarizeBatchResult(batch: BatchQuotaResult): BatchProgressSummary {
  const results = batch.results.map(item => item.result);
  const counts = {
    successCount: results.filter(result => result.status === 'updated' && isSuccessfulOnlineResult(result)).length,
    cachedCount: results.filter(result => result.status === 'cached').length,
    cooldownCount: results.filter(result => result.status === 'cooldown' || result.status === 'rate_limited').length,
    authRequiredCount: results.filter(result => result.status === 'auth_required').length,
    errorCount: results.filter(result => (result.status === 'updated' && !isSuccessfulOnlineResult(result)) ||
      !['updated', 'cached', 'cooldown', 'rate_limited', 'auth_required', 'cancelled', 'not_run'].includes(result.status)).length,
  };
  const notRunCount = batch.results.filter(item => item.result.status === 'not_run').length || Math.max(0, batch.total - batch.completed);
  return {
    inProgress: !isTerminalBatchState(batch.state),
    requestId: batch.request_id,
    state: batch.state,
    total: batch.total,
    completed: batch.completed,
    ...counts,
    notRunCount,
    deadlineAtMs: batch.deadline_at_ms,
  };
}

export function generateBatchRequestId(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
}

export function isSuccessfulOnlineResult(result: OnlineQuotaResult | null | undefined): boolean {
  if (!result) return false;
  const isStatusSuccess = result.status === 'cached' ||
    (result.status === 'updated' && Array.isArray(result.updated_windows) && result.updated_windows.length > 0);
  if (!isStatusSuccess) return false;
  if (result.source !== undefined && result.source !== 'oauth' && result.source !== 'browser') {
    return false;
  }
  return true;
}

export function buildBatchTargets(state: {
  active?: string | null;
  current?: { present?: boolean; quota_identity?: string | null } | null;
  records?: Array<{ id: string }>;
  summaries?: Record<string, { quota_identity?: string | null }>;
} | null | undefined): {
  targets: QuotaBatchTarget[];
  unverifiedCount: number;
  fingerprintSetKey: string;
} {
  if (!state) return { targets: [], unverifiedCount: 0, fingerprintSetKey: '' };

  const targets: QuotaBatchTarget[] = [];
  let unverifiedCount = 0;
  const is64Hex = (str: string | null | undefined): str is string =>
    typeof str === 'string' && /^[0-9a-fA-F]{64}$/.test(str.trim());

  // Current identity
  if (state.current?.present) {
    const rawFp = state.current.quota_identity?.trim();
    if (is64Hex(rawFp)) {
      targets.push({ account_id: 'current', expected_identity: rawFp.toLowerCase() });
    } else {
      unverifiedCount++;
    }
  }

  // Records: skip if current.present and record.id === state.active
  const records = state.records ?? [];
  for (const record of records) {
    if (state.current?.present && state.active && record.id === state.active) {
      continue;
    }
    const rawFp = state.summaries?.[record.id]?.quota_identity?.trim();
    if (is64Hex(rawFp)) {
      targets.push({ account_id: record.id, expected_identity: rawFp.toLowerCase() });
    } else {
      unverifiedCount++;
    }
  }

  // Stable fingerprint set key: unique sorted fingerprints ONLY (no account_id or 'current')
  const uniqueFpList = Array.from(new Set(targets.map(t => t.expected_identity.toLowerCase()))).sort();
  const fingerprintSetKey = uniqueFpList.join(',');

  return { targets, unverifiedCount, fingerprintSetKey };
}

export type StaleOrUnknownAccountInput = QuotaInput & {
  id?: string;
  present?: boolean;
  quota_identity?: string | null;
  observed_at_ms?: number | null;
  quota?: (QuotaInput & { observed_at_ms?: number | null }) | null;
};

export type StaleOrUnknownBatchState = {
  active?: string | null;
  current?: StaleOrUnknownAccountInput | null;
  records?: Array<{ id: string }>;
  summaries?: Record<string, StaleOrUnknownAccountInput>;
};

function isAccountQuotaStaleOrUnknown(
  acc: StaleOrUnknownAccountInput | null | undefined,
  nowSec: number,
  staleAfterHours: number,
): boolean {
  if (!acc) return true;
  const nested = acc.quota ?? null;
  const merged: QuotaInput = {
    ...acc,
    ...(nested ?? {}),
    quota_observed_at_ms:
      nested?.observed_at_ms ??
      nested?.quota_observed_at_ms ??
      acc.quota_observed_at_ms ??
      acc.observed_at_ms ??
      null,
  };
  const q = evaluateQuota(merged, nowSec);
  if (!q || !q.known5h || !q.known7d || q.inferred5h || q.inferred7d) {
    return true;
  }
  const observedMs =
    merged.quota_observed_at_ms ??
    merged.quota_5h_observed_at_ms ??
    merged.quota_7d_observed_at_ms ??
    null;
  if (typeof observedMs !== 'number' || !Number.isFinite(observedMs) || observedMs <= 0) {
    return true;
  }
  const maxAgeMs = Math.max(0, staleAfterHours) * 3600 * 1000;
  return nowSec * 1000 - observedMs > maxAgeMs;
}

export function buildStaleOrUnknownBatchTargets(
  stateOrCurrent: StaleOrUnknownBatchState | StaleOrUnknownAccountInput | null | undefined,
  savedOrNowSec?: readonly StaleOrUnknownAccountInput[] | number,
  nowSecArg?: number,
  staleAfterHoursArg = 6,
): QuotaBatchTarget[] {
  if (!stateOrCurrent && (!Array.isArray(savedOrNowSec) || savedOrNowSec.length === 0)) {
    return [];
  }

  if (Array.isArray(savedOrNowSec)) {
    const currentAcc = stateOrCurrent as StaleOrUnknownAccountInput | null | undefined;
    const savedList = savedOrNowSec;
    const resolvedNowSec =
      typeof nowSecArg === 'number' && Number.isFinite(nowSecArg)
        ? nowSecArg
        : Math.floor(Date.now() / 1000);
    const staleAfterHours =
      typeof staleAfterHoursArg === 'number' && Number.isFinite(staleAfterHoursArg)
        ? staleAfterHoursArg
        : 6;
    const syntheticState: StaleOrUnknownBatchState = {
      current: currentAcc
        ? { ...currentAcc, present: currentAcc.present ?? true }
        : null,
      records: savedList.map((item, idx) => ({ id: item.id || `saved_${idx}` })),
      summaries: Object.fromEntries(
        savedList.map((item, idx) => [item.id || `saved_${idx}`, item]),
      ),
    };
    const baseTargets = buildBatchTargets(syntheticState).targets;
    return baseTargets.filter(target => {
      const summary =
        target.account_id === 'current'
          ? syntheticState.current
          : syntheticState.summaries?.[target.account_id];
      return isAccountQuotaStaleOrUnknown(summary, resolvedNowSec, staleAfterHours);
    });
  }

  const state = stateOrCurrent as StaleOrUnknownBatchState | null | undefined;
  if (!state) return [];
  const resolvedNowSec =
    typeof savedOrNowSec === 'number' && Number.isFinite(savedOrNowSec)
      ? savedOrNowSec
      : Math.floor(Date.now() / 1000);
  const staleAfterHours =
    typeof nowSecArg === 'number' && Number.isFinite(nowSecArg)
      ? nowSecArg
      : staleAfterHoursArg;
  const baseTargets = buildBatchTargets(state).targets;
  return baseTargets.filter(target => {
    const summary =
      target.account_id === 'current'
        ? state.current
        : state.summaries?.[target.account_id];
    return isAccountQuotaStaleOrUnknown(summary, resolvedNowSec, staleAfterHours);
  });
}

export function aggregateBatchProgress(
  prevSummary: BatchProgressSummary,
  resultsMap: Record<string, OnlineQuotaResult>,
  newPayload: QuotaBatchProgress
): {
  nextSummary: BatchProgressSummary;
  updatedResultsMap: Record<string, OnlineQuotaResult>;
  isNewResult: boolean;
} {
  const targetKey = newPayload.account_id;
  const updatedResultsMap = { ...resultsMap, [targetKey]: newPayload.result };

  let successCount = 0;
  let authRequiredCount = 0;
  let errorCount = 0;

  for (const res of Object.values(updatedResultsMap)) {
    if (res.status === 'updated' && isSuccessfulOnlineResult(res)) {
      successCount++;
    } else if (res.status === 'auth_required') {
      authRequiredCount++;
    } else if (!['cached', 'cooldown', 'rate_limited', 'cancelled', 'not_run', 'deadline_exceeded'].includes(res.status)) {
      errorCount++;
    }
  }

  const uniqueCompleted = Object.keys(updatedResultsMap).length;
  const maxCompleted = Math.max(prevSummary.completed, newPayload.completed, uniqueCompleted);

  const nextSummary: BatchProgressSummary = {
    inProgress: maxCompleted < prevSummary.total,
    requestId: newPayload.request_id,
    total: Math.max(prevSummary.total, newPayload.total),
    completed: maxCompleted,
    successCount,
    authRequiredCount,
    errorCount,
  };

  return {
    nextSummary,
    updatedResultsMap,
    isNewResult: !resultsMap[targetKey],
  };
}

export function formatBatchProgress(
  summary: BatchProgressSummary,
  t: (key: string, slots?: Record<string, string | number>) => string
): string {
  if (!summary.inProgress && summary.completed === 0) return '';
  if (summary.state === 'cancelled') {
    return t('quotaOnline.batchCancelled', {completed: summary.completed, total: summary.total, remaining: summary.notRunCount ?? Math.max(0, summary.total - summary.completed)});
  }
  if (summary.state === 'deadline_exceeded') {
    return t('quotaOnline.batchDeadlineExceeded', {completed: summary.completed, total: summary.total, remaining: summary.notRunCount ?? Math.max(0, summary.total - summary.completed)});
  }
  const success = summary.successCount;
  const cached = summary.cachedCount ?? 0;
  const cooldown = summary.cooldownCount ?? 0;
  const auth = summary.authRequiredCount;
  const failed = summary.errorCount;
  const remaining = summary.notRunCount ?? Math.max(0, summary.total - summary.completed);
  const clauseParts: string[] = [];
  if (success > 0) clauseParts.push(t('quotaOnline.batchClause.success', {count: success}));
  if (cached > 0) clauseParts.push(t('quotaOnline.batchClause.cached', {count: cached}));
  if (cooldown > 0) clauseParts.push(t('quotaOnline.batchClause.cooldown', {count: cooldown}));
  if (auth > 0) clauseParts.push(t('quotaOnline.batchClause.auth', {count: auth}));
  if (failed > 0) clauseParts.push(t('quotaOnline.batchClause.failed', {count: failed}));
  if (remaining > 0) clauseParts.push(t('quotaOnline.batchClause.remaining', {count: remaining}));
  if (clauseParts.length === 0) {
    clauseParts.push(t('quotaOnline.batchClause.success', {count: 0}));
  }
  const sepRaw = t('quotaOnline.batchClauseSep');
  const sep = sepRaw === 'quotaOnline.batchClauseSep' ? '，' : sepRaw;
  const shared = {
    completed: summary.completed,
    total: summary.total,
    success,
    cached,
    cooldown,
    auth,
    failed,
    remaining,
    clauses: clauseParts.join(sep),
  };
  if (summary.inProgress) {
    return t('quotaOnline.batchProgress', shared);
  }
  return t('quotaOnline.batchComplete', shared);
}

// ============================================================================
// 5h/7d 窗口到期自动唤醒（自动续杯）与四维防风控调度模型
// ============================================================================

export const AUTO_WAKEUP_CONFIG_KEY = 'claude-local:auto-wakeup-config-v1';
export const AUTO_WAKEUP_STATE_KEY = 'claude-local:auto-wakeup-state-v1';

export interface AutoWakeupConfig {
  /** 总开关：未启用时完全保持现状（false），启用后跨重启自动生效 */
  enabled: boolean;
  /** 是否仅在自定义时间段内触发（默认 true） */
  useTimeWindow: boolean;
  /** 开始时间（距离 00:00 的分钟数，默认 480 = 08:00） */
  startMinute: number;
  /** 结束时间（距离 00:00 的分钟数，默认 1380 = 23:00，支持跨零点如 22:00-02:00） */
  endMinute: number;
  /** 当前主力账号 5h 剩余百分比低于该值时，联动唤醒处于休眠待命的备用号（默认 40%） */
  prewarmThresholdPct: number;
  /** 单独排除自动续杯的账号 quota_identity 列表 */
  excludedIdentities: string[];
}

export const DEFAULT_AUTO_WAKEUP_CONFIG: AutoWakeupConfig = {
  enabled: false,
  useTimeWindow: true,
  startMinute: 8 * 60,
  endMinute: 23 * 60,
  prewarmThresholdPct: 40,
  excludedIdentities: [],
};

/** Native is the sole scheduling owner. This store only migrates and displays IPC snapshots. */
export interface NativeWakeupAccount extends AutoWakeupAccountRuntime {
  decision: string;
  capability: 'http_connect' | 'auth_required' | 'transport_unsupported' | '';
  unknown: boolean;
  authBlocked: boolean;
  recoveryAllowed: boolean;
}
export interface NativeWakeupSnapshot {
  schema: 1;
  migrated: boolean;
  config: AutoWakeupConfig;
  targets: string[];
  lastGlobalWakeupAtMs: number;
  nextGlobalAtMs: number;
  accounts: Record<string, NativeWakeupAccount>;
  status: string;
  runtime: string;
}
let nativeWakeupSnapshot: NativeWakeupSnapshot = {
  schema: 1, migrated: false, config: {...DEFAULT_AUTO_WAKEUP_CONFIG}, targets: [],
  lastGlobalWakeupAtMs: 0, nextGlobalAtMs: 0, accounts: {}, status: 'loading', runtime: 'unknown',
};
let nativeWakeupSerialized = JSON.stringify(nativeWakeupSnapshot);
const wakeupSubscribers = new Set<() => void>();
export function readNativeWakeupSnapshot(): NativeWakeupSnapshot { return nativeWakeupSnapshot; }
export function subscribeNativeWakeup(callback: () => void): () => void {
  wakeupSubscribers.add(callback);
  return () => { wakeupSubscribers.delete(callback); };
}
function publishNativeWakeup(snapshot: NativeWakeupSnapshot): void {
  if (!snapshot || snapshot.schema !== 1 || !snapshot.config || !snapshot.accounts) return;
  const serialized = JSON.stringify(snapshot);
  if (serialized === nativeWakeupSerialized) return;
  nativeWakeupSerialized = serialized;
  nativeWakeupSnapshot = snapshot;
  for (const callback of wakeupSubscribers) callback();
}
let nativeWakeupInitialization: Promise<void> | null = null;
export function initializeNativeWakeupBridge(): Promise<void> {
  // Synthetic pages remain passive unless their explicit native scheduler mock is enabled.
  if (typeof window !== 'undefined' && 'identityFixture' in window
    && !(window as unknown as {__enableNativeWakeupTest?: boolean}).__enableNativeWakeupTest) return Promise.resolve();
  if (nativeWakeupInitialization) return nativeWakeupInitialization;
  nativeWakeupInitialization = (async () => {
    const {invokeCommand, listenEvent} = await import('./ipc/client');
    await listenEvent<NativeWakeupSnapshot>('wakeup-scheduler-state', event => publishNativeWakeup(event.payload));
    const snapshot = await invokeCommand<'identities_wakeup_state', NativeWakeupSnapshot>('identities_wakeup_state');
    publishNativeWakeup(snapshot);
    if (!snapshot.migrated) {
      // Old keys are retained. Only native acknowledgement confirms the enabled switch.
      publishNativeWakeup(await invokeCommand<'identities_wakeup_migrate', NativeWakeupSnapshot>('identities_wakeup_migrate', {
        migration: {schema: 1, config: loadAutoWakeupConfig(), state: boundedLegacyWakeupState(loadAutoWakeupState())},
      }));
    }
  })().catch(error => {
    publishNativeWakeup({...nativeWakeupSnapshot, config: {...nativeWakeupSnapshot.config, enabled: false}, status: String(error) === 'wakeup.runtimeUnavailable' ? 'runtime_unavailable' : 'storage_error'});
  });
  return nativeWakeupInitialization;
}
export interface LegacyWakeupMigrationState {
  lastGlobalWakeupAtMs: number;
  accounts: Record<string, Pick<AutoWakeupAccountRuntime, 'lastAttemptAtMs' | 'backoffUntilMs' | 'lastStatus'>>;
}
export function boundedLegacyWakeupState(state: AutoWakeupStateStore): LegacyWakeupMigrationState {
  const accounts: LegacyWakeupMigrationState['accounts'] = {};
  for (const [identity, value] of Object.entries(state.accounts).slice(0, 256)) {
    if (!/^[0-9a-f]{64}$/.test(identity) || !value || typeof value !== 'object') continue;
    const a: LegacyWakeupMigrationState['accounts'][string] = {lastAttemptAtMs: null, backoffUntilMs: null, lastStatus: null};
    const time = (x: unknown) => typeof x === 'number' && Number.isSafeInteger(x) && x >= 0 && x <= 8_640_000_000_000 ? x : null;
    // Legacy success and idle counters were not reliable evidence; retain only guards.
    a.lastAttemptAtMs = time(value.lastAttemptAtMs);
    a.backoffUntilMs = time(value.backoffUntilMs);
    a.lastStatus = value.lastStatus === 'auth_required' || value.lastStatus === 'outcome_unknown' ? value.lastStatus : null;
    accounts[identity] = a;
  }
  return {lastGlobalWakeupAtMs: Number.isSafeInteger(state.lastGlobalWakeupAtMs) && state.lastGlobalWakeupAtMs >= 0 && state.lastGlobalWakeupAtMs <= 8_640_000_000_000 ? state.lastGlobalWakeupAtMs : 0, accounts};
}
export async function configureNativeWakeup(config: AutoWakeupConfig): Promise<void> {
  const {invokeCommand} = await import('./ipc/client');
  publishNativeWakeup(await invokeCommand<'identities_wakeup_configure', NativeWakeupSnapshot>('identities_wakeup_configure', {config}));
}
export async function resumeNativeWakeup(expectedIdentity: string): Promise<void> {
  const {invokeCommand} = await import('./ipc/client');
  publishNativeWakeup(await invokeCommand<'identities_wakeup_resume', NativeWakeupSnapshot>('identities_wakeup_resume', {expectedIdentity}));
}

export interface AutoWakeupAccountRuntime {
  /** 连续自动唤醒后未实际使用（used5h <= 1%）的轮数：0=刚用过，1=空转1轮，>=2=进入按需待命 */
  unusedStreak: number;
  /** 最近一次已完成自动唤醒所针对的过期 reset_at（秒） */
  lastWokenForResetSec: number | null;
  /** 最近一次自动唤醒成功的时间戳（毫秒） */
  lastWokenAtMs: number | null;
  /** 最近一次真实唤醒调用的时间戳（毫秒），含失败或结果未知 */
  lastAttemptAtMs: number | null;
  /** 最近一次自动唤醒后开启的新 5h 窗口 reset_at（秒），用于追踪该窗口内是否产生真实使用 */
  wokenWindowResetSec: number | null;
  /** 在最近一次自动唤醒开启的窗口期内，用户是否真实使用过该账号（used5h > 1%） */
  usedDuringWokenWindow: boolean;
  /** 当前正在排队的过期 reset_at（秒）及其计划触发时间戳（毫秒） */
  scheduledForResetSec: number | null;
  scheduledAtMs: number | null;
  /** 最近一次状态（'updated' | 'auth_required' | 'rate_limited' | 'error' | null） */
  lastStatus: string | null;
  /** 错误退避截止时间（毫秒） */
  backoffUntilMs: number | null;
}

export interface AutoWakeupStateStore {
  lastGlobalWakeupAtMs: number;
  accounts: Record<string, AutoWakeupAccountRuntime>;
}

export function defaultAccountWakeupRuntime(): AutoWakeupAccountRuntime {
  return {
    unusedStreak: 0,
    lastWokenForResetSec: null,
    lastWokenAtMs: null,
    lastAttemptAtMs: null,
    wokenWindowResetSec: null,
    usedDuringWokenWindow: false,
    scheduledForResetSec: null,
    scheduledAtMs: null,
    lastStatus: null,
    backoffUntilMs: null,
  };
}

export function formatMinuteOfDay(minute: number): string {
  const clamped = Math.max(0, Math.min(1439, Math.floor(Number.isFinite(minute) ? minute : 0)));
  const hh = String(Math.floor(clamped / 60)).padStart(2, '0');
  const mm = String(clamped % 60).padStart(2, '0');
  return `${hh}:${mm}`;
}

export function parseMinuteOfDay(value: string, fallback = 480): number {
  const match = /^(\d{1,2}):(\d{2})$/.exec(String(value || '').trim());
  if (!match) return fallback;
  const hh = Number(match[1]);
  const mm = Number(match[2]);
  if (!Number.isInteger(hh) || !Number.isInteger(mm) || hh < 0 || hh > 23 || mm < 0 || mm > 59) {
    return fallback;
  }
  return hh * 60 + mm;
}

export function isWithinWakeupTimeWindow(config: AutoWakeupConfig, nowDate: Date): boolean {
  if (!config.useTimeWindow) return true;
  const start = Math.max(0, Math.min(1439, Math.floor(config.startMinute)));
  const end = Math.max(0, Math.min(1439, Math.floor(config.endMinute)));
  if (start === end) return true;
  const current = nowDate.getHours() * 60 + nowDate.getMinutes();
  if (start < end) {
    return current >= start && current < end;
  }
  // 跨午夜时段（例如 21:00 - 02:00）
  return current >= start || current < end;
}

export function loadAutoWakeupConfig(): AutoWakeupConfig {
  try {
    if (typeof localStorage === 'undefined') return { ...DEFAULT_AUTO_WAKEUP_CONFIG };
    const raw = localStorage.getItem(AUTO_WAKEUP_CONFIG_KEY);
    if (!raw) return { ...DEFAULT_AUTO_WAKEUP_CONFIG };
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') return { ...DEFAULT_AUTO_WAKEUP_CONFIG };
    return {
      enabled: Boolean(parsed.enabled),
      useTimeWindow: parsed.useTimeWindow !== false,
      startMinute: typeof parsed.startMinute === 'number' && Number.isFinite(parsed.startMinute)
        ? Math.max(0, Math.min(1439, Math.floor(parsed.startMinute)))
        : DEFAULT_AUTO_WAKEUP_CONFIG.startMinute,
      endMinute: typeof parsed.endMinute === 'number' && Number.isFinite(parsed.endMinute)
        ? Math.max(0, Math.min(1439, Math.floor(parsed.endMinute)))
        : DEFAULT_AUTO_WAKEUP_CONFIG.endMinute,
      prewarmThresholdPct: typeof parsed.prewarmThresholdPct === 'number' && Number.isFinite(parsed.prewarmThresholdPct)
        ? Math.max(10, Math.min(80, Math.round(parsed.prewarmThresholdPct)))
        : DEFAULT_AUTO_WAKEUP_CONFIG.prewarmThresholdPct,
      excludedIdentities: Array.isArray(parsed.excludedIdentities)
        ? parsed.excludedIdentities.filter((x: unknown): x is string => typeof x === 'string' && /^[0-9a-f]{64}$/i.test(x))
        : [],
    };
  } catch {
    return { ...DEFAULT_AUTO_WAKEUP_CONFIG };
  }
}

export function saveAutoWakeupConfig(config: AutoWakeupConfig): boolean {
  try {
    if (typeof localStorage === 'undefined') return false;
    localStorage.setItem(AUTO_WAKEUP_CONFIG_KEY, JSON.stringify(config));
    return true;
  } catch {
    return false;
  }
}

export function loadAutoWakeupState(): AutoWakeupStateStore {
  try {
    if (typeof localStorage === 'undefined') return { lastGlobalWakeupAtMs: 0, accounts: {} };
    const raw = localStorage.getItem(AUTO_WAKEUP_STATE_KEY);
    if (!raw) return { lastGlobalWakeupAtMs: 0, accounts: {} };
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') return { lastGlobalWakeupAtMs: 0, accounts: {} };
    return {
      lastGlobalWakeupAtMs: typeof parsed.lastGlobalWakeupAtMs === 'number' && Number.isFinite(parsed.lastGlobalWakeupAtMs)
        ? parsed.lastGlobalWakeupAtMs
        : 0,
      accounts: parsed.accounts && typeof parsed.accounts === 'object' ? parsed.accounts : {},
    };
  } catch {
    return { lastGlobalWakeupAtMs: 0, accounts: {} };
  }
}

export function saveAutoWakeupState(store: AutoWakeupStateStore): boolean {
  try {
    if (typeof localStorage === 'undefined') return false;
    localStorage.setItem(AUTO_WAKEUP_STATE_KEY, JSON.stringify(store));
    return true;
  } catch {
    return false;
  }
}

export function isConfirmedNewWakeup5h(result: OnlineQuotaResult): result is OnlineQuotaResult & {wakeup_5h_reset_at: number} {
  return result.status === 'updated' && Array.isArray(result.updated_windows) && result.updated_windows.includes('5h')
    && result.wakeup_effect === 'new_5h_confirmed' && Number.isSafeInteger(result.wakeup_5h_reset_at)
    && result.wakeup_5h_reset_at! > 0;
}

export interface WakeupCandidateInput {
  accountId: 'current' | string;
  expectedIdentity: string;
  hasDedicatedProxy: boolean;
  isCurrentRunningCli: boolean;
  inferred5h: boolean;
  inferredReset5h: number | null;
  r5: number | null;
  used5h: number;
  rem7d: number;
  known7d: boolean;
}

export type WakeupDecisionState =
  | 'disabled_by_user'
  | 'active_window_running'
  | 'cli_active'
  | 'low_7d_quota'
  | 'auth_blocked'
  | 'backoff_cooldown'
  | 'already_woken'
  | 'standby_idle'
  | 'scheduled'
  | 'ready_to_wake'
  | 'not_expired';

export interface WakeupAccountEvaluation {
  accountId: string;
  expectedIdentity: string;
  decision: WakeupDecisionState;
  unusedStreak: number;
  scheduledAtMs: number | null;
  waitRemainingSec: number;
  updatedRuntime: AutoWakeupAccountRuntime;
}

/**
 * 计算同账号阶梯退避延迟（毫秒）：
 * - streak = 0（上一轮刚真实使用过）：3 ~ 10 分钟随机延迟
 * - streak = 1（已空转 1 轮 5h 未使用）：自动拉长至 25 ~ 60 分钟随机延迟
 * - streak >= 2（主力号 < 阈值触发按需预热）：1.5 ~ 4 分钟短延迟
 */
export function computeSameAccountWakeupDelayMs(
  unusedStreak: number,
  randomFn: () => number = Math.random
): number {
  const r = Math.max(0, Math.min(1, randomFn()));
  if (unusedStreak <= 0) {
    // 180s ~ 600s (3 ~ 10 min)
    return Math.round((180 + r * 420) * 1000);
  }
  if (unusedStreak === 1) {
    // 1500s ~ 3600s (25 ~ 60 min)
    return Math.round((1500 + r * 2100) * 1000);
  }
  // 按需联动预热触发时：90s ~ 240s (1.5 ~ 4 min)
  return Math.round((90 + r * 150) * 1000);
}

/**
 * 计算不同账号之间的最小安全间隔（毫秒）：
 * - 独立专属代理（hasDedicatedProxy=true）：2.5 ~ 5.5 分钟
 * - 共用系统代理（hasDedicatedProxy=false）：6 ~ 13 分钟（同出口 IP 间隔自动翻倍）
 */
export function computeCrossAccountSpacingMs(
  hasDedicatedProxy: boolean,
  randomFn: () => number = Math.random
): number {
  const r = Math.max(0, Math.min(1, randomFn()));
  if (hasDedicatedProxy) {
    return Math.round((150 + r * 180) * 1000);
  }
  return Math.round((360 + r * 420) * 1000);
}

export function evaluateWakeupAccount(
  input: WakeupCandidateInput,
  prevRuntime: AutoWakeupAccountRuntime | undefined,
  config: AutoWakeupConfig,
  activeAccountRem5h: number | null,
  lastGlobalWakeupAtMs: number,
  nowMs: number,
  randomFn: () => number = Math.random
): WakeupAccountEvaluation {
  const runtime: AutoWakeupAccountRuntime = {
    ...defaultAccountWakeupRuntime(),
    ...(prevRuntime ?? {}),
  };

  // 1. 若当前处于活跃 5h 窗口且已用额度 > 1%，说明用户真实使用了该账号，立即清零空转计数
  if (input.r5 && input.r5 * 1000 > nowMs) {
    if (input.used5h > 1) {
      runtime.unusedStreak = 0;
      runtime.usedDuringWokenWindow = true;
    }
    runtime.scheduledForResetSec = null;
    runtime.scheduledAtMs = null;
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'active_window_running',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 2. 用户单独排除了该账号
  if (config.excludedIdentities.some(id => id.toLowerCase() === input.expectedIdentity.toLowerCase())) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'disabled_by_user',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 3. 尚未进入 5h 已重置待激活状态（inferred5h）
  if (!input.inferred5h || !input.inferredReset5h) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'not_expired',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 4. 若刚过期的这个窗口正是上一次自动唤醒开启的窗口，结算空转轮次
  if (runtime.wokenWindowResetSec === input.inferredReset5h) {
    if (runtime.usedDuringWokenWindow || input.used5h > 1) {
      runtime.unusedStreak = 0;
    } else {
      runtime.unusedStreak = Math.min(10, (runtime.unusedStreak || 0) + 1);
    }
    runtime.wokenWindowResetSec = null;
    runtime.usedDuringWokenWindow = false;
  }

  // 5. 同一过期窗口周期严格幂等（绝不重复唤醒同一个 expired reset_at）
  if (runtime.lastWokenForResetSec === input.inferredReset5h) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'already_woken',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 6. 当前活跃账号且 claude.exe 正在运行：无需外部唤醒
  if (input.isCurrentRunningCli) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'cli_active',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 7. 7d 周额度不足 5% 门禁：保护最后周额度，不自动唤醒
  if (input.known7d && input.rem7d <= 5) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'low_7d_quota',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }

  // 8. 401 授权失效或退避冷却门禁
  if (runtime.lastStatus === 'auth_required' && runtime.scheduledForResetSec === input.inferredReset5h) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'auth_blocked',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: null,
      waitRemainingSec: 0,
      updatedRuntime: runtime,
    };
  }
  if (runtime.backoffUntilMs && runtime.backoffUntilMs > nowMs) {
    return {
      accountId: input.accountId,
      expectedIdentity: input.expectedIdentity,
      decision: 'backoff_cooldown',
      unusedStreak: runtime.unusedStreak,
      scheduledAtMs: runtime.backoffUntilMs,
      waitRemainingSec: Math.max(1, Math.ceil((runtime.backoffUntilMs - nowMs) / 1000)),
      updatedRuntime: runtime,
    };
  }

  // 9. 连续空转 >= 2 轮（10h+ 未使用）：进入「按需待命」，仅当主力号 5h 剩余 <= 阈值时才联动唤醒
  if (runtime.unusedStreak >= 2) {
    const needPrewarm =
      activeAccountRem5h !== null &&
      Number.isFinite(activeAccountRem5h) &&
      activeAccountRem5h <= config.prewarmThresholdPct;
    if (!needPrewarm) {
      runtime.scheduledForResetSec = null;
      runtime.scheduledAtMs = null;
      return {
        accountId: input.accountId,
        expectedIdentity: input.expectedIdentity,
        decision: 'standby_idle',
        unusedStreak: runtime.unusedStreak,
        scheduledAtMs: null,
        waitRemainingSec: 0,
        updatedRuntime: runtime,
      };
    }
  }

  // 10. 计算或复用该账号针对当前过期窗口的计划唤醒时间（含同账号阶梯延迟 + 跨账号最小间隔）
  const minCrossAccountNextMs =
    lastGlobalWakeupAtMs > 0
      ? lastGlobalWakeupAtMs + computeCrossAccountSpacingMs(input.hasDedicatedProxy, randomFn)
      : 0;

  if (runtime.scheduledForResetSec !== input.inferredReset5h || !runtime.scheduledAtMs) {
    const baseMs = Math.max(nowMs, input.inferredReset5h * 1000);
    const sameAccountDelayMs = computeSameAccountWakeupDelayMs(runtime.unusedStreak, randomFn);
    runtime.scheduledForResetSec = input.inferredReset5h;
    runtime.scheduledAtMs = Math.max(baseMs + sameAccountDelayMs, minCrossAccountNextMs);
  } else if (minCrossAccountNextMs > runtime.scheduledAtMs) {
    runtime.scheduledAtMs = minCrossAccountNextMs;
  }

  const ready = nowMs >= runtime.scheduledAtMs;
  return {
    accountId: input.accountId,
    expectedIdentity: input.expectedIdentity,
    decision: ready ? 'ready_to_wake' : 'scheduled',
    unusedStreak: runtime.unusedStreak,
    scheduledAtMs: runtime.scheduledAtMs,
    waitRemainingSec: ready ? 0 : Math.max(1, Math.ceil((runtime.scheduledAtMs - nowMs) / 1000)),
    updatedRuntime: runtime,
  };
}

