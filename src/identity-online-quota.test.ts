/**
 * [INPUT]: Pure online result models, persistent synthetic batch snapshots and mock translations.
 * [OUTPUT]: State, account-fingerprint, independent browser failure, no-dispatch scheduler cooldown and display checks.
 * [POS]: No network, real identity, native IPC or user-data access.
 * [PROTOCOL]: Keep this suite aligned with src/CLAUDE.md.
 */
import { expect, test } from 'bun:test';
import {boundedLegacyWakeupState, readNativeWakeupSnapshot, defaultAccountWakeupRuntime} from './identity-online-quota';

test('native scheduler bridge starts disabled without issuing IPC', () => {
  expect(readNativeWakeupSnapshot().config.enabled).toBe(false);
  expect(readNativeWakeupSnapshot().status).toBe('loading');
});

test('scheduler admission reports no-dispatch reason and exact retry independently of POST ambiguity', () => {
  const text = formatOnlineQuotaStatus({status: 'cooldown', stage: 'scheduler', reason: 'backoff_cooldown', retry_at_ms: 61000}, 1000,
    ((key: string, slots?: Record<string, string | number>) => `${key}${slots ? JSON.stringify(slots) : ''}`) as import('./i18n').TranslateFn);
  expect(text.message).toBe('wakeup.gate.backoff_cooldown wakeup.retryIn{"seconds":60}');
  expect(text.message).not.toContain('outcomeUnknown');
  expect(formatOnlineQuotaStatus({status: 'auth_required', browser_fallback_status: 'request_timeout'}, 0, ((key: string) => key) as import('./i18n').TranslateFn).message)
    .toBe('quotaOnline.browserFallback.request_timeout');
  expect(formatOnlineQuotaStatus({status: 'auth_required', browser_fallback_status: 'bridge_version_mismatch'}, 0, ((key: string) => key) as import('./i18n').TranslateFn).message)
    .toBe('quotaOnline.browserFallback.bridge_version_mismatch');
});

test('legacy migration is bounded and never invents successful windows or idle rounds', () => {
  const identity = 'a'.repeat(64);
  const old = {...defaultAccountWakeupRuntime(), unusedStreak: 7, lastWokenForResetSec: 100,
    wokenWindowResetSec: 200, lastAttemptAtMs: 30_000, backoffUntilMs: 60_000, lastStatus: 'auth_required'};
  const migrated = boundedLegacyWakeupState({lastGlobalWakeupAtMs: 30_000, accounts: {[identity]: old, invalid: old}});
  expect(migrated.lastGlobalWakeupAtMs).toBe(30_000);
  expect(migrated.accounts).toEqual({[identity]: {lastAttemptAtMs: 30_000, backoffUntilMs: 60_000, lastStatus: 'auth_required'}});
  expect(boundedLegacyWakeupState({lastGlobalWakeupAtMs: Infinity, accounts: {[identity]: {...old, lastAttemptAtMs: NaN, lastStatus: 'unexpected raw server text'}}})).toEqual({
    lastGlobalWakeupAtMs: 0, accounts: {[identity]: {lastAttemptAtMs: null, backoffUntilMs: 60_000, lastStatus: null}},
  });
});
import { translate, setLocale } from './i18n';
import {
  formatOnlineQuotaStatus,
  formatSubscriptionAndResets,
  ForegroundQuotaScheduler,
  isExpectedCurrentTarget,
  isExpectedSavedTarget,
  buildBatchTargets,
  generateBatchRequestId,
  formatBatchProgress,
  isSuccessfulOnlineResult,
  aggregateBatchProgress,
  summarizeBatchResult,
  isTerminalBatchState,
  isMatchingBatchTarget,
  DEFAULT_AUTO_WAKEUP_CONFIG,
  formatMinuteOfDay,
  parseMinuteOfDay,
  isWithinWakeupTimeWindow,
  computeSameAccountWakeupDelayMs,
  computeCrossAccountSpacingMs,
  evaluateWakeupAccount,
  isConfirmedNewWakeup5h,
  saveAutoWakeupConfig,
  type OnlineQuotaResult,
  type OnlineQuotaStatus,
} from './identity-online-quota';

test('only explicit fresh 5h confirmation counts as a wakeup success', () => {
  expect(isConfirmedNewWakeup5h({status: 'updated', updated_windows: ['7d'], wakeup_effect: 'quota_observed'})).toBe(false);
  expect(isConfirmedNewWakeup5h({status: 'cached', wakeup_effect: 'outcome_unknown', wakeup_5h_reset_at: 2_000_000_000})).toBe(false);
  expect(isConfirmedNewWakeup5h({status: 'updated', updated_windows: ['5h'], wakeup_effect: 'new_5h_confirmed', wakeup_5h_reset_at: 2_000_000_000})).toBe(true);
  expect(isConfirmedNewWakeup5h({status: 'updated', wakeup_effect: 'new_5h_confirmed'})).toBe(false);
});

test('auto-wakeup config persistence failure is reported', () => {
  const prior = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  Object.defineProperty(globalThis, 'localStorage', {configurable: true, value: {setItem() { throw new Error('blocked'); }}});
  try {
    expect(saveAutoWakeupConfig(DEFAULT_AUTO_WAKEUP_CONFIG)).toBe(false);
  } finally {
    if (prior) Object.defineProperty(globalThis, 'localStorage', prior);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  }
});

test('formatOnlineQuotaStatus correctly resolves status and cooldown remaining', () => {
  const dummyT = (k: string, slots?: Record<string, string | number>) => {
    if (slots && 'v0' in slots) return `${k}:${slots.v0}`;
    return k;
  };

  const nowMs = 1_000_000;

  expect(formatOnlineQuotaStatus({ status: 'updated', updated_windows: ['5h'] }, nowMs, dummyT)).toEqual({
    message: 'quotaOnline.status.updated',
    isError: false,
  });

  expect(
    formatOnlineQuotaStatus(
      { status: 'cooldown', retry_at_ms: nowMs + 45_000 },
      nowMs,
      dummyT
    )
  ).toEqual({
    message: 'quotaOnline.status.cooldownWithTime:45',
    isError: false,
  });

  expect(
    formatOnlineQuotaStatus(
      { status: 'rate_limited', retry_at_ms: nowMs + 120_000 },
      nowMs,
      dummyT
    )
  ).toEqual({
    message: 'quotaOnline.status.rateLimitedWithTime:120',
    isError: true,
  });

  expect(
    formatOnlineQuotaStatus({ status: 'auth_required' }, nowMs, dummyT)
  ).toEqual({
    message: 'quotaOnline.status.authRequired',
    isError: true,
  });
});

test('formatSubscriptionAndResets handles absent data without faking 0 or dates', () => {
  const dummyT = (k: string) => k;

  // Empty metadata
  const empty = formatSubscriptionAndResets(null, 'zh', dummyT);
  expect(empty.hasAnyData).toBe(false);
  expect(empty.emptyNotice).toBe('identityCard.noSubscriptionOrResetData');
  expect(empty.billing).toBeUndefined();
  expect(empty.manualResets).toBeUndefined();

  // Partial: only manual resets present
  const resetsOnly = formatSubscriptionAndResets(
    {
      billing_date: null,
      manual_resets_remaining: 3,
      manual_resets_observed_at_ms: 1700000000000,
    },
    'zh',
    dummyT
  );
  expect(resetsOnly.hasAnyData).toBe(true);
  expect(resetsOnly.billing).toBeUndefined();
  expect(resetsOnly.manualResets?.remaining).toBe(3);
  expect(resetsOnly.manualResets?.observedAtMs).toBe(1700000000000);

  // Partial: only billing date present
  const billingOnly = formatSubscriptionAndResets(
    {
      billing_date_kind: 'next_renewal',
      billing_date: 1735689600, // 2025-01-01
      manual_resets_remaining: null,
      billing_observed_at_ms: 1700000000000,
    },
    'zh',
    dummyT
  );
  expect(billingOnly.hasAnyData).toBe(true);
  expect(billingOnly.manualResets).toBeUndefined(); // MUST NOT BE 0
  expect(billingOnly.billing?.kind).toBe('next_renewal');
  expect(billingOnly.billing?.label).toBe('identityCard.nextRenewal');
  expect(billingOnly.billing?.rawDate).toBe(1735689600);

  // Unknown kind with positive date should NOT display billing
  const unknownKind = formatSubscriptionAndResets(
    {
      billing_date_kind: 'unknown',
      billing_date: 1735689600,
      manual_resets_remaining: null,
    },
    'zh',
    dummyT
  );
  expect(unknownKind.hasAnyData).toBe(false);
  expect(unknownKind.billing).toBeUndefined();

  // 0 manual resets is a valid non-negative integer and MUST be retained
  const zeroResets = formatSubscriptionAndResets(
    {
      billing_date: null,
      manual_resets_remaining: 0,
    },
    'zh',
    dummyT
  );
  expect(zeroResets.hasAnyData).toBe(true);
  expect(zeroResets.manualResets?.remaining).toBe(0);
});

test('subscription metadata preserves independent clocks and marks expired manual reset evidence stale', () => {
  const nowMs = 2_000_000_000_000;
  const fresh = formatSubscriptionAndResets({
    billing_date_kind: 'next_renewal',
    billing_date: 2_100_000_000,
    billing_observed_at_ms: nowMs - 31 * 24 * 60 * 60 * 1000,
    manual_resets_remaining: 2,
    manual_resets_observed_at_ms: nowMs - 1000,
    manual_resets_valid_until: Math.floor(nowMs / 1000) + 3600,
  }, 'en', key => key, nowMs);
  expect(fresh.billing?.stale).toBe(true);
  expect(fresh.manualResets?.stale).toBe(false);
  expect(fresh.manualResets?.usable).toBe(true);
  expect(fresh.manualResets?.observedAtMs).toBe(nowMs - 1000);

  const expired = formatSubscriptionAndResets({
    manual_resets_remaining: 0,
    manual_resets_observed_at_ms: nowMs - 1000,
    manual_resets_valid_until: Math.floor(nowMs / 1000),
  }, 'en', key => key, nowMs);
  expect(expired.manualResets?.remaining).toBe(0);
  expect(expired.manualResets?.stale).toBe(true);
  expect(expired.manualResets?.usable).toBe(false);
});

test('manual resets older than the 24h freshness cap need re-sync instead of disappearing', () => {
  const nowMs = 2_000_000_000_000;
  const nowSec = nowMs / 1000;
  const observed = nowMs - 25 * 3600 * 1000;
  // Legacy entry: valid_until equals the observation + 24h cap; real grant end unknown.
  const capped = formatSubscriptionAndResets({
    manual_resets_remaining: 2,
    manual_resets_observed_at_ms: observed,
    manual_resets_valid_until: Math.floor(observed / 1000) + 24 * 3600,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(capped.stale).toBe(true);
  expect(capped.usable).toBe(false);
  expect(capped.ended).toBe(false);
  expect(capped.needsResync).toBe(true);
  expect(capped.realExpiresAt).toBeNull();
  expect(capped.urgency).toBe('normal');

  // New entry with an uncapped grant end still in the future: re-sync, not ended.
  const withGrant = formatSubscriptionAndResets({
    manual_resets_remaining: 2,
    manual_resets_observed_at_ms: observed,
    manual_resets_valid_until: Math.floor(observed / 1000) + 24 * 3600,
    manual_resets_grant_ends_at: nowSec + 10 * 86400,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(withGrant.needsResync).toBe(true);
  expect(withGrant.ended).toBe(false);
  expect(withGrant.realExpiresAt).toBe(nowSec + 10 * 86400);

  // Grant end already passed on the local clock: keep the positive count and ask for re-sync instead of hiding.
  const elapsed = formatSubscriptionAndResets({
    manual_resets_remaining: 2,
    manual_resets_observed_at_ms: observed,
    manual_resets_valid_until: Math.floor(observed / 1000) + 24 * 3600,
    manual_resets_grant_ends_at: nowSec - 60,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(elapsed.remaining).toBe(2);
  expect(elapsed.stale).toBe(true);
  expect(elapsed.usable).toBe(false);
  expect(elapsed.ended).toBe(false);
  expect(elapsed.needsResync).toBe(true);
  expect(elapsed.urgency).toBe('normal');
  expect(elapsed.expiresInSec).toBeNull();

  // A legacy sub-24h valid_until once passed also retains the synced positive balance and requests re-sync.
  const legacyElapsed = formatSubscriptionAndResets({
    manual_resets_remaining: 1,
    manual_resets_observed_at_ms: nowMs - 3 * 3600 * 1000,
    manual_resets_valid_until: nowSec - 60,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(legacyElapsed.remaining).toBe(1);
  expect(legacyElapsed.stale).toBe(true);
  expect(legacyElapsed.usable).toBe(false);
  expect(legacyElapsed.ended).toBe(false);
  expect(legacyElapsed.needsResync).toBe(true);
  expect(legacyElapsed.urgency).toBe('normal');
  expect(legacyElapsed.expiresInSec).toBeNull();

  // Multi-grant slices pick the earliest future expiry while fresh, and keep the full balance if stale.
  const multiFresh = formatSubscriptionAndResets({
    manual_resets_remaining: 4,
    manual_resets_observed_at_ms: nowMs - 60_000,
    manual_resets_valid_until: nowSec + 1800,
    manual_resets_grant_ends_at: nowSec + 20 * 86400,
    manual_resets_grants: [
      { resets_left: 1, ends_at: nowSec + 1800 },
      { resets_left: 3, ends_at: nowSec + 20 * 86400 },
    ],
  }, 'zh', key => key, nowMs).manualResets!;
  expect(multiFresh.remaining).toBe(4);
  expect(multiFresh.usable).toBe(true);
  expect(multiFresh.ended).toBe(false);
  expect(multiFresh.realExpiresAt).toBe(nowSec + 1800);
  expect(multiFresh.expiresInSec).toBe(1800);
  expect(multiFresh.urgency).toBe('critical');

  const multiStaleAfterFirstGrant = formatSubscriptionAndResets({
    manual_resets_remaining: 4,
    manual_resets_observed_at_ms: nowMs - 3600_000,
    manual_resets_valid_until: nowSec - 60,
    manual_resets_grant_ends_at: nowSec + 20 * 86400,
    manual_resets_grants: [
      { resets_left: 1, ends_at: nowSec - 60 },
      { resets_left: 3, ends_at: nowSec + 20 * 86400 },
    ],
  }, 'zh', key => key, nowMs).manualResets!;
  expect(multiStaleAfterFirstGrant.remaining).toBe(4);
  expect(multiStaleAfterFirstGrant.ended).toBe(false);
  expect(multiStaleAfterFirstGrant.usable).toBe(false);
  expect(multiStaleAfterFirstGrant.needsResync).toBe(true);
  expect(multiStaleAfterFirstGrant.urgency).toBe('normal');
  expect(multiStaleAfterFirstGrant.expiresInSec).toBeNull();
  expect(multiStaleAfterFirstGrant.realExpiresAt).toBe(nowSec + 20 * 86400);

  // Unbounded positive grants (ends_at: null) remain usable without a finite expiry or urgency warning.
  const unboundedFresh = formatSubscriptionAndResets({
    manual_resets_remaining: 2,
    manual_resets_observed_at_ms: nowMs - 60_000,
    manual_resets_valid_until: Math.floor((nowMs - 60_000) / 1000) + 24 * 3600,
    manual_resets_grants: [{ resets_left: 2, ends_at: null }],
  }, 'zh', key => key, nowMs).manualResets!;
  expect(unboundedFresh.remaining).toBe(2);
  expect(unboundedFresh.usable).toBe(true);
  expect(unboundedFresh.ended).toBe(false);
  expect(unboundedFresh.realExpiresAt).toBeNull();
  expect(unboundedFresh.expiresInSec).toBeNull();
  expect(unboundedFresh.urgency).toBe('normal');

  // Fresh sync with a far grant end: no false "expiring soon" from the 24h freshness cap.
  const fresh = formatSubscriptionAndResets({
    manual_resets_remaining: 3,
    manual_resets_observed_at_ms: nowMs - 60_000,
    manual_resets_valid_until: Math.floor((nowMs - 60_000) / 1000) + 24 * 3600,
    manual_resets_grant_ends_at: nowSec + 20 * 86400,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(fresh.usable).toBe(true);
  expect(fresh.urgency).toBe('normal');
  expect(fresh.expiresInSec).toBe(20 * 86400);

  // A stale zero balance never "ends"; it only needs re-verification.
  const staleZero = formatSubscriptionAndResets({
    manual_resets_remaining: 0,
    manual_resets_observed_at_ms: observed,
    manual_resets_valid_until: Math.floor(observed / 1000) + 6 * 3600,
  }, 'zh', key => key, nowMs).manualResets!;
  expect(staleZero.ended).toBe(false);
  expect(staleZero.needsResync).toBe(true);
});

test('ForegroundQuotaScheduler pauses when background and respects generation invalidation', async () => {
  let simulatedTime = 10_000;
  let isForeground = true;
  let pollCalls: number[] = [];

  const scheduler = new ForegroundQuotaScheduler({
    intervalMs: 180_000,
    isForeground: () => isForeground,
    now: () => simulatedTime,
    poll: async (gen) => {
      pollCalls.push(gen);
      return { status: 'updated' };
    },
  });

  expect(scheduler.isEnabled()).toBe(false);
  expect(pollCalls.length).toBe(0);

  // Enabling when foreground triggers immediate poll
  scheduler.setEnabled(true, true);
  await new Promise((resolve) => setTimeout(resolve, 10));
  expect(pollCalls).toEqual([0]);

  // Entering background pauses polling
  isForeground = false;
  scheduler.onForegroundChange();

  // Invalidate generation cancels any pending tokens
  scheduler.invalidate();
  expect(scheduler.getGeneration()).toBe(1);

  // Still background: poll should NOT run
  scheduler.onForegroundChange();
  expect(pollCalls.length).toBe(1);

  // Back to foreground
  isForeground = true;
  scheduler.onForegroundChange();
  await new Promise((resolve) => setTimeout(resolve, 10));
  expect(pollCalls).toEqual([0, 1]);

  scheduler.destroy();
  expect(scheduler.isEnabled()).toBe(false);
});

test('isExpectedCurrentTarget and isExpectedSavedTarget enforce strict identity matching', () => {
  const currentValid = {
    active: 'acc_123',
    current: { quota_identity: 'fp_abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890' },
  };

  // Matches exactly
  expect(
    isExpectedCurrentTarget(currentValid, {
      active: 'acc_123',
      expectedIdentity: 'fp_abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890',
    })
  ).toBe(true);

  // Mismatch when account switched
  expect(
    isExpectedCurrentTarget(currentValid, {
      active: 'acc_456',
      expectedIdentity: 'fp_abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890',
    })
  ).toBe(false);

  // Mismatch when fingerprint changed
  expect(
    isExpectedCurrentTarget(currentValid, {
      active: 'acc_123',
      expectedIdentity: 'fp_other_fingerprint',
    })
  ).toBe(false);

  // Saved target matching
  const savedState = {
    summaries: {
      saved_1: { quota_identity: 'fp_saved_1_hash' },
      saved_2: { quota_identity: 'fp_saved_2_hash' },
    },
  };
  expect(
    isExpectedSavedTarget(savedState, { targetId: 'saved_1', expectedIdentity: 'fp_saved_1_hash' })
  ).toBe(true);
  expect(
    isExpectedSavedTarget(savedState, { targetId: 'saved_1', expectedIdentity: 'fp_wrong_hash' })
  ).toBe(false);
});

test('batch target builder and request id generator enforce isolation and change detection', () => {
  const id1 = generateBatchRequestId();
  const id2 = generateBatchRequestId();
  expect(id1.length).toBe(32);
  expect(/^[0-9a-f]{32}$/.test(id1)).toBe(true);
  expect(id1).not.toBe(id2);

  const stateA = {
    current: {
      present: true,
      quota_identity: 'a'.repeat(64),
    },
    records: [
      { id: 'rec_1' },
      { id: 'rec_2' },
    ],
    summaries: {
      rec_1: { quota_identity: 'b'.repeat(64) },
      rec_2: { quota_identity: null }, // unverified
    },
  };

  const builtA = buildBatchTargets(stateA);
  expect(builtA.targets.length).toBe(2);
  expect(builtA.targets[0]).toEqual({ account_id: 'current', expected_identity: 'a'.repeat(64) });
  expect(builtA.targets[1]).toEqual({ account_id: 'rec_1', expected_identity: 'b'.repeat(64) });
  expect(builtA.unverifiedCount).toBe(1);

  // Modifying fingerprint changes the fingerprintSetKey
  const stateB = {
    ...stateA,
    summaries: {
      rec_1: { quota_identity: 'c'.repeat(64) },
      rec_2: { quota_identity: null },
    },
  };
  const builtB = buildBatchTargets(stateB);
  expect(builtB.fingerprintSetKey).not.toBe(builtA.fingerprintSetKey);
});

test('formatBatchProgress formats in-progress and complete progress counts', () => {
  const dummyT = (key: string, slots?: Record<string, string | number>) => {
    if (!slots) return key;
    return `${key}:${slots.completed || slots.total || 0}/${slots.success || 0}/${slots.auth || 0}`;
  };

  const inProgress = formatBatchProgress(
    {
      inProgress: true,
      requestId: 'req_1',
      total: 3,
      completed: 2,
      successCount: 1,
      authRequiredCount: 1,
      errorCount: 0,
    },
    dummyT
  );
  expect(inProgress).toBe('quotaOnline.batchProgress:2/1/1');
});

test('buildBatchTargets enforces 64hex validation, deduplicates active record, and preserves stable key on account switch', () => {
  const fpA = 'a'.repeat(64);
  const fpB = 'b'.repeat(64);
  const fpC = 'c'.repeat(64);

  // 3 accounts where current is active and matches rec_1
  const state1 = {
    active: 'rec_1',
    current: { present: true, quota_identity: fpA },
    records: [
      { id: 'rec_1' }, // should be skipped because current.present && id === active
      { id: 'rec_2' },
      { id: 'rec_3' },
    ],
    summaries: {
      rec_1: { quota_identity: fpA },
      rec_2: { quota_identity: fpB },
      rec_3: { quota_identity: fpC },
    },
  };

  const built1 = buildBatchTargets(state1);
  expect(built1.targets.length).toBe(3); // exactly 3 targets, NOT 4!
  expect(built1.targets.map(t => t.account_id)).toEqual(['current', 'rec_2', 'rec_3']);
  expect(built1.unverifiedCount).toBe(0);

  // Switching active to rec_2: targets list changes account_id mapping, but fingerprintSetKey is STABLE
  const state2 = {
    active: 'rec_2',
    current: { present: true, quota_identity: fpB },
    records: [
      { id: 'rec_1' },
      { id: 'rec_2' }, // skipped because active
      { id: 'rec_3' },
    ],
    summaries: {
      rec_1: { quota_identity: fpA },
      rec_2: { quota_identity: fpB },
      rec_3: { quota_identity: fpC },
    },
  };
  const built2 = buildBatchTargets(state2);
  expect(built2.fingerprintSetKey).toBe(built1.fingerprintSetKey); // STABLE across account switches!

  // Malformed non-64hex fingerprints rejected and counted as unverified
  const stateMalformed = {
    active: 'rec_1',
    current: { present: true, quota_identity: 'short_non_hex' }, // malformed
    records: [{ id: 'rec_2' }],
    summaries: { rec_2: { quota_identity: 'g'.repeat(64) } }, // 'g' is not hex!
  };
  const builtMalformed = buildBatchTargets(stateMalformed);
  expect(builtMalformed.targets.length).toBe(0);
  expect(builtMalformed.unverifiedCount).toBe(2);
});

test('aggregateBatchProgress deduplicates repeat events and handles out of order completions', () => {
  const initialSummary = {
    inProgress: true,
    requestId: 'req_1',
    total: 3,
    completed: 0,
    successCount: 0,
    authRequiredCount: 0,
    errorCount: 0,
  };

  let resultsMap: Record<string, OnlineQuotaResult> = {};
  const step1 = aggregateBatchProgress(initialSummary, resultsMap, {
    request_id: 'req_1',
    account_id: 'acc_1',
    expected_identity: 'a'.repeat(64),
    result: { status: 'updated', source: 'oauth', updated_windows: ['5h'] },
    completed: 1,
    total: 3,
  });
  expect(step1.nextSummary.completed).toBe(1);
  expect(step1.nextSummary.successCount).toBe(1);
  resultsMap = step1.updatedResultsMap;

  // Duplicate event for acc_1 must NOT double-increment successCount
  const step1Duplicate = aggregateBatchProgress(step1.nextSummary, resultsMap, {
    request_id: 'req_1',
    account_id: 'acc_1',
    expected_identity: 'a'.repeat(64),
    result: { status: 'updated', source: 'oauth', updated_windows: ['5h'] },
    completed: 1,
    total: 3,
  });
  expect(step1Duplicate.nextSummary.successCount).toBe(1);
  expect(step1Duplicate.isNewResult).toBe(false);

  // Corrupted source must not be treated as success
  expect(isSuccessfulOnlineResult({ status: 'updated', source: 'bad_source' as any })).toBe(false);
  expect(isSuccessfulOnlineResult({ status: 'updated', source: 'oauth', updated_windows: ['5h'] })).toBe(true);
  expect(isSuccessfulOnlineResult({ status: 'updated', source: 'oauth', updated_windows: [] })).toBe(false);
  expect(isSuccessfulOnlineResult({ status: 'cached', source: 'browser' })).toBe(true);
});

test('persistent batch snapshots keep cooldowns separate from fresh updates and expose terminal unrun targets', () => {
  const base = {
    request_id: 'a'.repeat(32),
    targets: [
      {account_id: 'current', expected_identity: '1'.repeat(64)},
      {account_id: 'saved', expected_identity: '2'.repeat(64)},
      {account_id: 'later', expected_identity: '3'.repeat(64)},
    ],
    started_at_ms: 100,
    deadline_at_ms: 120100,
    completed: 3,
    total: 3,
  };
  const summary = summarizeBatchResult({...base, state: 'deadline_exceeded', results: [
    {account_id: 'current', expected_identity: '1'.repeat(64), result: {status: 'updated', updated_windows: ['5h'], verified_at_ms: 110}},
    {account_id: 'saved', expected_identity: '2'.repeat(64), result: {status: 'cooldown', retry_scope: 'oauth', reason: 'auth_required', last_observed_at_ms: 90}},
    {account_id: 'later', expected_identity: '3'.repeat(64), result: {status: 'not_run'}},
  ]});
  expect(summary.successCount).toBe(1);
  expect(summary.cooldownCount).toBe(1);
  expect(summary.errorCount).toBe(0);
  expect(summary.notRunCount).toBe(1);
  expect(summary.inProgress).toBe(false);
  expect(isTerminalBatchState(summary.state)).toBe(true);

  const limited = summarizeBatchResult({...base, state: 'completed', results: [
    {account_id: 'current', expected_identity: '1'.repeat(64), result: {status: 'rate_limited', retry_scope: 'all', reason: 'rate_limited'}},
  ]});
  expect(limited.cooldownCount).toBe(1);
  expect(limited.successCount).toBe(0);
  expect(limited.errorCount).toBe(0);
});

test('batch result acceptance requires a matching frozen fingerprint and whitelisted runtime messages', () => {
  const target = {account_id: 'fixture', expected_identity: 'a'.repeat(64)};
  expect(isMatchingBatchTarget(target, 'A'.repeat(64))).toBe(true);
  expect(isMatchingBatchTarget(target, 'b'.repeat(64))).toBe(false);
  expect(isMatchingBatchTarget(target, null)).toBe(false);
  expect(formatOnlineQuotaStatus({status: 'unavailable', runtime_stage: 'probe', runtime_reason: 'no_compatible_runtime'}, 0, ((key: string) => key) as import('./i18n').TranslateFn).message)
    .toBe('quotaOnline.runtime.probe.noCompatibleRuntime');
  expect(formatOnlineQuotaStatus({status: 'route_unavailable', reason: 'unsupported_proxy'}, 0, ((key: string) => key) as import('./i18n').TranslateFn).message)
    .toBe('quotaOnline.reason.unsupportedProxy');
});
test('formatOnlineQuotaStatus and formatSubscriptionAndResets resolve real bilingual translations without raw keys or leaked slots', () => {
  const checkNoRawKeyOrLeakedSlot = (text: string, locale: 'zh' | 'en') => {
    expect(text.length).toBeGreaterThan(0);
    expect(text).not.toMatch(/^[a-zA-Z0-9_-]+\.[a-zA-Z0-9_.-]+$/);
    expect(text).not.toMatch(/\{[a-zA-Z0-9_]+\}/);
    if (locale === 'en') {
      expect(/[\u3400-\u9fff]/.test(text)).toBe(false);
    } else {
      expect(/[\u3400-\u9fff]/.test(text)).toBe(true);
    }
  };

  const allStatuses: OnlineQuotaStatus[] = [
    'updated',
    'cached',
    'cooldown',
    'rate_limited',
    'auth_required',
    'account_mismatch',
    'route_unavailable',
    'cancelled',
    'not_run',
    'deadline_exceeded',
    'network_error',
    'invalid_response',
    'unavailable',
  ];

  for (const lang of ['zh', 'en'] as const) {
    setLocale(lang);
    const t = (k: string, slots?: Record<string, string | number>) => translate(k, slots, lang);

    for (const status of allStatuses) {
      const res = formatOnlineQuotaStatus(
        {
          status,
          updated_windows: status === 'updated' ? ['5h'] : undefined,
          retry_at_ms: status === 'cooldown' || status === 'rate_limited' ? Date.now() + 60_000 : undefined,
        },
        Date.now(),
        t
      );
      checkNoRawKeyOrLeakedSlot(res.message, lang);
      if (status === 'updated' || status === 'cached' || status === 'cancelled' || status === 'not_run' || status === 'cooldown') {
        expect(res.isError).toBe(false);
      } else {
        expect(res.isError).toBe(true);
      }
    }

    const cdZero = formatOnlineQuotaStatus({ status: 'cooldown' }, Date.now(), t);
    checkNoRawKeyOrLeakedSlot(cdZero.message, lang);
    expect(cdZero.isError).toBe(false);

    const rlZero = formatOnlineQuotaStatus({ status: 'rate_limited' }, Date.now(), t);
    checkNoRawKeyOrLeakedSlot(rlZero.message, lang);
    expect(rlZero.isError).toBe(true);

    const emptyUpdated = formatOnlineQuotaStatus({ status: 'updated', updated_windows: [] }, Date.now(), t);
    checkNoRawKeyOrLeakedSlot(emptyUpdated.message, lang);
    expect(emptyUpdated.isError).toBe(true);

    const stages = ['probe', 'execute'] as const;
    const runtimeReasons = [
      'missing_resource',
      'no_compatible_runtime',
      'missing_dependency',
      'probe_failed',
      'timeout',
      'invalid_response',
    ] as const;

    for (const stage of stages) {
      for (const reason of runtimeReasons) {
        const res = formatOnlineQuotaStatus(
          { status: 'unavailable', runtime_stage: stage, runtime_reason: reason },
          Date.now(),
          t
        );
        checkNoRawKeyOrLeakedSlot(res.message, lang);
        expect(res.isError).toBe(true);
      }
    }

    const reasons = ['unsupported_proxy', 'route_changed', 'auth_required', 'rate_limited'] as const;
    for (const reason of reasons) {
      const res = formatOnlineQuotaStatus(
        { status: 'unavailable', reason },
        Date.now(),
        t
      );
      checkNoRawKeyOrLeakedSlot(res.message, lang);
    }

    const empty = formatSubscriptionAndResets(null, lang, t);
    expect(empty.hasAnyData).toBe(false);
    checkNoRawKeyOrLeakedSlot(empty.emptyNotice!, lang);

    const renewal = formatSubscriptionAndResets(
      { billing_date_kind: 'next_renewal', billing_date: 1735689600 },
      lang,
      t
    );
    expect(renewal.hasAnyData).toBe(true);
    checkNoRawKeyOrLeakedSlot(renewal.billing!.label, lang);

    const access = formatSubscriptionAndResets(
      { billing_date_kind: 'access_until', billing_date: 1735689600 },
      lang,
      t
    );
    expect(access.hasAnyData).toBe(true);
    checkNoRawKeyOrLeakedSlot(access.billing!.label, lang);

    const resets = formatSubscriptionAndResets(
      { manual_resets_remaining: 3 },
      lang,
      t
    );
    expect(resets.hasAnyData).toBe(true);
    checkNoRawKeyOrLeakedSlot(resets.manualResets!.label, lang);

    const mismatchFallback = formatOnlineQuotaStatus(
      { status: 'auth_required', browser_fallback_status: 'bridge_version_mismatch' },
      Date.now(),
      t
    );
    expect(mismatchFallback.isError).toBe(true);
    checkNoRawKeyOrLeakedSlot(mismatchFallback.message, lang);
    checkNoRawKeyOrLeakedSlot(t('quotaOnline.bridgeVersionMismatch'), lang);
  }
  setLocale('zh');
});

test('auto-wakeup custom time window handles normal and cross-midnight ranges', () => {
  expect(formatMinuteOfDay(480)).toBe('08:00');
  expect(formatMinuteOfDay(1410)).toBe('23:30');
  expect(parseMinuteOfDay('08:30')).toBe(510);
  expect(parseMinuteOfDay('invalid', 480)).toBe(480);

  const dayCfg = { ...DEFAULT_AUTO_WAKEUP_CONFIG, enabled: true, useTimeWindow: true, startMinute: 8 * 60, endMinute: 23 * 60 };
  expect(isWithinWakeupTimeWindow(dayCfg, new Date('2026-10-25T07:59:00'))).toBe(false);
  expect(isWithinWakeupTimeWindow(dayCfg, new Date('2026-10-25T08:00:00'))).toBe(true);
  expect(isWithinWakeupTimeWindow(dayCfg, new Date('2026-10-25T22:59:00'))).toBe(true);
  expect(isWithinWakeupTimeWindow(dayCfg, new Date('2026-10-25T23:00:00'))).toBe(false);

  const nightCfg = { ...dayCfg, startMinute: 21 * 60, endMinute: 2 * 60 };
  expect(isWithinWakeupTimeWindow(nightCfg, new Date('2026-10-25T20:30:00'))).toBe(false);
  expect(isWithinWakeupTimeWindow(nightCfg, new Date('2026-10-25T22:15:00'))).toBe(true);
  expect(isWithinWakeupTimeWindow(nightCfg, new Date('2026-10-25T01:30:00'))).toBe(true);
  expect(isWithinWakeupTimeWindow(nightCfg, new Date('2026-10-25T02:05:00'))).toBe(false);
});

test('auto-wakeup progressive same-account backoff, cross-account spacing and standby prewarm', () => {
  expect(computeSameAccountWakeupDelayMs(0, () => 0)).toBe(180_000);
  expect(computeSameAccountWakeupDelayMs(0, () => 1)).toBe(600_000);
  expect(computeSameAccountWakeupDelayMs(1, () => 0)).toBe(1_500_000);
  expect(computeSameAccountWakeupDelayMs(1, () => 1)).toBe(3_600_000);

  expect(computeCrossAccountSpacingMs(true, () => 0)).toBe(150_000);
  expect(computeCrossAccountSpacingMs(false, () => 0)).toBe(360_000);

  const cfg = { ...DEFAULT_AUTO_WAKEUP_CONFIG, enabled: true };
  const fp = 'a'.repeat(64);
  const nowSec = 1_761_400_000;
  const nowMs = nowSec * 1000;
  const baseCandidate = {
    accountId: 'b'.repeat(32),
    expectedIdentity: fp,
    hasDedicatedProxy: true,
    isCurrentRunningCli: false,
    inferred5h: true,
    inferredReset5h: nowSec - 10,
    r5: null,
    used5h: 0,
    rem7d: 75,
    known7d: true,
  };

  // 1st reset (streak=0): schedules 3 min later when random=0
  const eval1 = evaluateWakeupAccount(baseCandidate, undefined, cfg, 80, 0, nowMs, () => 0);
  expect(eval1.decision).toBe('scheduled');
  expect(eval1.unusedStreak).toBe(0);
  expect(eval1.waitRemainingSec).toBe(180);

  // At scheduled time: becomes ready_to_wake
  const evalReady = evaluateWakeupAccount(baseCandidate, eval1.updatedRuntime, cfg, 80, 0, nowMs + 180_000, () => 0);
  expect(evalReady.decision).toBe('ready_to_wake');

  // Simulate wakeup completed, opening a new window at nowSec + 18000, which then expires without user usage (used5h=0)
  const afterWakeRuntime = {
    ...evalReady.updatedRuntime,
    lastWokenForResetSec: baseCandidate.inferredReset5h,
    lastWokenAtMs: nowMs + 180_000,
    wokenWindowResetSec: nowSec + 18000,
    usedDuringWokenWindow: false,
  };
  const nextCycleSec = nowSec + 18010;
  const evalCycle2 = evaluateWakeupAccount(
    { ...baseCandidate, inferredReset5h: nowSec + 18000 },
    afterWakeRuntime,
    cfg,
    80,
    0,
    nextCycleSec * 1000,
    () => 0
  );
  // Streak incremented to 1, and wait time lengthened to 25 minutes (1500s)!
  expect(evalCycle2.unusedStreak).toBe(1);
  expect(evalCycle2.decision).toBe('scheduled');
  expect(evalCycle2.waitRemainingSec).toBe(1500);

  // Simulate 2nd unused cycle expiring -> streak becomes 2 -> enters standby_idle when active account has 80% (>40%)
  const afterWake2Runtime = {
    ...evalCycle2.updatedRuntime,
    lastWokenForResetSec: nowSec + 18000,
    wokenWindowResetSec: nowSec + 36000,
    usedDuringWokenWindow: false,
  };
  const evalCycle3 = evaluateWakeupAccount(
    { ...baseCandidate, inferredReset5h: nowSec + 36000 },
    afterWake2Runtime,
    cfg,
    80,
    0,
    (nowSec + 36010) * 1000,
    () => 0
  );
  expect(evalCycle3.unusedStreak).toBe(2);
  expect(evalCycle3.decision).toBe('standby_idle');

  // When active account drops to 35% (<= 40% threshold), standby account immediately schedules pre-warm!
  const evalPrewarm = evaluateWakeupAccount(
    { ...baseCandidate, inferredReset5h: nowSec + 36000 },
    evalCycle3.updatedRuntime,
    cfg,
    35,
    0,
    (nowSec + 36020) * 1000,
    () => 0
  );
  expect(evalPrewarm.decision).toBe('scheduled');
  expect(evalPrewarm.waitRemainingSec).toBe(90);
});

import {
  addOneCalendarMonthYmd,
  buildStaleOrUnknownBatchTargets,
  epochSecToCalendarYmd,
  formatSubscriptionExpiryBadge,
  formatYmdAsShortMd,
  isValidCalendarYmd,
} from './identity-online-quota';

test('subscription calendar helpers compute +1 month, clamp month ends and format MM/DD badges', () => {
  expect(isValidCalendarYmd('2026-10-05')).toBe(true);
  expect(isValidCalendarYmd('2026-02-29')).toBe(false);
  expect(isValidCalendarYmd('2028-02-29')).toBe(true);
  expect(isValidCalendarYmd('1999-05-01')).toBe(false);
  expect(isValidCalendarYmd('not-a-date')).toBe(false);

  expect(addOneCalendarMonthYmd('2026-10-08')).toBe('2026-11-08');
  expect(addOneCalendarMonthYmd('2026-01-31')).toBe('2026-02-28');
  expect(addOneCalendarMonthYmd('2028-01-31')).toBe('2028-02-29');
  expect(addOneCalendarMonthYmd('2026-03-31')).toBe('2026-04-30');
  expect(addOneCalendarMonthYmd('2026-12-20')).toBe('2027-01-20');

  expect(formatYmdAsShortMd('2026-11-08')).toBe('11/08');
  expect(formatYmdAsShortMd('invalid')).toBeNull();

  // UTC noon anchor (2026-11-08T12:00:00Z = 1794139200) resolves to 2026-11-08 in local timezones
  const utcNoonSec = Math.floor(Date.UTC(2026, 10, 8, 12, 0, 0) / 1000);
  expect(epochSecToCalendarYmd(utcNoonSec)).toBe('2026-11-08');

  expect(formatSubscriptionExpiryBadge(null)).toBeNull();
  expect(formatSubscriptionExpiryBadge({ billing_date_kind: 'unknown', billing_date: utcNoonSec })).toBeNull();

  const manualBadge = formatSubscriptionExpiryBadge({
    subscription_expiry_ymd: '2026-11-08',
    subscription_recharge_ymd: '2026-10-08',
    subscription_date_source: 'manual',
    billing_date_kind: 'next_renewal',
    billing_date: utcNoonSec,
  });
  expect(manualBadge).toEqual({
    shortMd: '11/08',
    fullYmd: '2026-11-08',
    rechargeYmd: '2026-10-08',
    rechargeShortMd: '10/08',
    source: 'manual',
  });

  const browserBadge = formatSubscriptionExpiryBadge({
    billing_date_kind: 'next_renewal',
    billing_date: utcNoonSec,
  });
  expect(browserBadge).toEqual({
    shortMd: '11/08',
    fullYmd: '2026-11-08',
    rechargeYmd: null,
    rechargeShortMd: null,
    source: 'browser',
  });

  const summaryBadge = formatSubscriptionExpiryBadge({
    subscription_expires_at: utcNoonSec,
  });
  expect(summaryBadge?.shortMd).toBe('11/08');
  expect(summaryBadge?.source).toBe('summary');

  for (const lang of ['zh', 'en'] as const) {
    setLocale(lang);
    const keys = [
      ['identityCard.setSubscriptionExpiry', undefined],
      ['identityCard.expiryDialogTitle', { name: 'Synthetic Account' }],
      ['identityCard.expiryDialogDesc', undefined],
      ['identityCard.rechargeDateLabel', undefined],
      ['identityCard.expiryDateLabel', undefined],
      ['identityCard.rechargedToday', undefined],
      ['identityCard.cardPreviewLabel', undefined],
      ['identityCard.clearManualExpiry', undefined],
      ['identityCard.expiryTooltip', { expiry: '2026-11-08' }],
      ['identityCard.expiryTooltipWithRecharge', { expiry: '2026-11-08', recharge: '2026-10-08' }],
      ['identityCard.rechargedNote', { date: '10/08' }],
      ['identityCard.editExpiryShort', undefined],
      ['identityCard.invalidSubscriptionDate', undefined],
      ['无法保存订阅到期设置。', undefined],
    ] as const;
    for (const [key, slots] of keys) {
      const rendered = translate(key, slots);
      expect(rendered.length).toBeGreaterThan(0);
      expect(rendered).not.toContain('{');
      expect(rendered).not.toBe('identityCard.' + key.split('.')[1]);
    }
  }
  setLocale('zh');
});

test('buildStaleOrUnknownBatchTargets filters out fresh known accounts and keeps unknown, inferred, or stale accounts', () => {
  const nowSec = 1_780_000_000;
  const fpFresh = '1'.repeat(64);
  const fpUnknown = '2'.repeat(64);
  const fpInferred = '3'.repeat(64);
  const fpStale = '4'.repeat(64);

  const state = {
    active: 'rec_fresh',
    current: {
      present: true,
      quota_identity: fpFresh,
      quota_source: 'server_anchor' as const,
      quota_observed_at_ms: (nowSec - 1800) * 1000, // 30m ago (fresh)
      quota_5h_used: 25,
      quota_5h_reset_at: nowSec + 3600,
      quota_7d_used: 40,
      quota_7d_reset_at: nowSec + 86400 * 3,
    },
    records: [
      { id: 'rec_fresh' },
      { id: 'rec_unknown' },
      { id: 'rec_inferred' },
      { id: 'rec_stale' },
    ],
    summaries: {
      rec_fresh: {
        quota_identity: fpFresh,
      },
      rec_unknown: {
        quota_identity: fpUnknown,
        quota_source: 'unknown' as const,
      },
      rec_inferred: {
        quota_identity: fpInferred,
        quota_source: 'server_anchor' as const,
        quota_observed_at_ms: (nowSec - 7200) * 1000,
        quota_5h_used: 60,
        quota_5h_reset_at: nowSec - 60, // expired -> inferred5h = true
        quota_7d_used: 30,
        quota_7d_reset_at: nowSec + 86400 * 2,
      },
      rec_stale: {
        quota_identity: fpStale,
        quota_source: 'server_anchor' as const,
        quota_observed_at_ms: (nowSec - 7 * 3600) * 1000, // 7h ago (> 6h staleAfterHours)
        quota_5h_used: 10,
        quota_5h_reset_at: nowSec + 7200,
        quota_7d_used: 20,
        quota_7d_reset_at: nowSec + 86400 * 4,
      },
    },
  };

  const targetsFromState = buildStaleOrUnknownBatchTargets(state, nowSec, 6);
  expect(targetsFromState.map(t => t.account_id)).toEqual([
    'rec_unknown',
    'rec_inferred',
    'rec_stale',
  ]);

  // Also test (current, saved, nowSec, staleAfterHours) signature
  const targetsFromArgs = buildStaleOrUnknownBatchTargets(
    state.current,
    [
      { id: 'rec_unknown', ...state.summaries.rec_unknown },
      { id: 'rec_inferred', ...state.summaries.rec_inferred },
      { id: 'rec_stale', ...state.summaries.rec_stale },
    ],
    nowSec,
    6,
  );
  expect(targetsFromArgs.map(t => t.account_id)).toEqual([
    'rec_unknown',
    'rec_inferred',
    'rec_stale',
  ]);
});

test('formatBatchProgress omits zero-count clauses and formatSubscriptionAndResets classifies expiry urgency', () => {
  const catalog: Record<string, string> = {
    'quotaOnline.batchComplete': 'Query complete {completed}/{total}: {clauses}',
    'quotaOnline.batchClauseSep': ', ',
    'quotaOnline.batchClause.success': 'updated {count}',
    'quotaOnline.batchClause.cached': 'recent observations kept {count}',
    'quotaOnline.batchClause.cooldown': 'waiting to retry {count}',
    'quotaOnline.batchClause.auth': 'reconnect needed {count}',
    'quotaOnline.batchClause.failed': 'other errors {count}',
    'quotaOnline.batchClause.remaining': 'not run {count}',
    'identityCard.manualResetsRemaining': 'Manual resets remaining',
  };
  const realT = (key: string, slots?: Record<string, string | number>) => {
    let tpl = catalog[key] ?? key;
    if (slots) {
      for (const [k, v] of Object.entries(slots)) {
        tpl = tpl.replace(`{${k}}`, String(v));
      }
    }
    return tpl;
  };

  const cleanDone = formatBatchProgress(
    {
      inProgress: false,
      requestId: 'req_done',
      state: 'completed',
      total: 3,
      completed: 3,
      successCount: 2,
      cachedCount: 1,
      cooldownCount: 0,
      authRequiredCount: 0,
      errorCount: 0,
      notRunCount: 0,
    },
    realT
  );
  expect(cleanDone).toBe('Query complete 3/3: updated 2, recent observations kept 1');
  expect(cleanDone).not.toContain('0');

  const nowMs = 1_710_000_000_000;
  const nowSec = Math.floor(nowMs / 1000);
  const critical = formatSubscriptionAndResets(
    {
      manual_resets_remaining: 1,
      manual_resets_valid_until: nowSec + 1800,
      manual_resets_observed_at_ms: nowMs - 60_000,
    },
    'en',
    realT,
    nowMs
  );
  expect(critical.manualResets?.urgency).toBe('critical');
  expect(critical.manualResets?.expiresInSec).toBe(1800);

  const soon = formatSubscriptionAndResets(
    {
      manual_resets_remaining: 2,
      manual_resets_valid_until: nowSec + 12 * 3600,
      manual_resets_observed_at_ms: nowMs - 60_000,
    },
    'en',
    realT,
    nowMs
  );
  expect(soon.manualResets?.urgency).toBe('soon');
});

test('manual reset-card calibration stays fresh past 24h and honors optional expiry', () => {
  const passT = (key: string) => key;
  const nowMs = 1_710_000_000_000;
  const nowSec = Math.floor(nowMs / 1000);
  const oldObservedMs = nowMs - 72 * 3600 * 1000;
  const unbounded = formatSubscriptionAndResets(
    {
      manual_resets_remaining: 4,
      manual_resets_observed_at_ms: oldObservedMs,
      manual_resets_source: 'manual',
      manual_resets_grants: [{ resets_left: 4, ends_at: null }],
    },
    'zh',
    passT,
    nowMs
  );
  expect(unbounded.manualResets?.remaining).toBe(4);
  expect(unbounded.manualResets?.source).toBe('manual');
  expect(unbounded.manualResets?.stale).toBe(false);
  expect(unbounded.manualResets?.usable).toBe(true);
  expect(unbounded.manualResets?.urgency).toBe('normal');

  const withExpirySoon = formatSubscriptionAndResets(
    {
      manual_resets_remaining: 3,
      manual_resets_observed_at_ms: oldObservedMs,
      manual_resets_source: 'manual',
      manual_resets_expiry_ymd: '2026-12-10',
      manual_resets_grant_ends_at: nowSec + 10 * 3600,
      manual_resets_valid_until: nowSec + 10 * 3600,
      manual_resets_grants: [{ resets_left: 3, ends_at: nowSec + 10 * 3600 }],
    },
    'zh',
    passT,
    nowMs
  );
  expect(withExpirySoon.manualResets?.usable).toBe(true);
  expect(withExpirySoon.manualResets?.urgency).toBe('soon');
  expect(withExpirySoon.manualResets?.expiryYmd).toBe('2026-12-10');

  const withElapsedExpiry = formatSubscriptionAndResets(
    {
      manual_resets_remaining: 2,
      manual_resets_observed_at_ms: oldObservedMs,
      manual_resets_source: 'manual',
      manual_resets_expiry_ymd: '2026-11-01',
      manual_resets_grant_ends_at: nowSec - 120,
      manual_resets_valid_until: nowSec - 120,
      manual_resets_grants: [{ resets_left: 2, ends_at: nowSec - 120 }],
    },
    'zh',
    passT,
    nowMs
  );
  expect(withElapsedExpiry.manualResets?.remaining).toBe(2);
  expect(withElapsedExpiry.manualResets?.ended).toBe(false);
  expect(withElapsedExpiry.manualResets?.needsResync).toBe(true);
});



