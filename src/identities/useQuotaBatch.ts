/**
 * [INPUT]: 原生批量查额 IPC/事件（identities_refresh_all_quotas / identities_quota_batch_state / identities_cancel_quota_batch / quota-batch-progress / quota-batch-finished）、目标集合、身份快照 ref 与前台调度器 ref。
 * [OUTPUT]: useQuotaBatch Hook，封装可恢复在线查额批次状态机、目标变化自动隔离取消、进度聚合节流与最近在线验证判定。
 * [POS]: identities.tsx 子模块；严守原生任务所有权与防跨号污染校验 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useEffect, useRef, useState, type MutableRefObject} from 'react';
import {invokeCommand, listenEvent} from '../ipc/client';
import type {TranslateFn} from '../i18n';
import {connectionHistory, isValidQuotaTargetSubset} from '../identity-connections';
import type {IdentityState} from '../identity-model';
import {
  aggregateBatchProgress,
  buildBatchTargets,
  formatBatchProgress,
  formatOnlineQuotaStatus,
  generateBatchRequestId,
  isMatchingBatchTarget,
  isTerminalBatchState,
  summarizeBatchResult,
  type BatchProgressSummary,
  type BatchQuotaResult,
  type ForegroundQuotaScheduler,
  type OnlineQuotaResult,
  type OnlineQuotaStatus,
  type QuotaBatchProgress,
  type QuotaBatchTarget,
} from '../identity-online-quota';
import {noteRelayAccountRateLimited, noteRelayAccountsRateLimited} from '../smart-relay-model';
import type {QuotaFeedbackEntry} from './IdentityCardPrimitives';

export interface CardQuotaStatusEntry {
  status: OnlineQuotaStatus;
  message: string;
  isError: boolean;
  observedAtMs?: number;
  result: OnlineQuotaResult;
  expectedIdentity: string;
}

export interface UseQuotaBatchOptions {
  stateRef: MutableRefObject<IdentityState | null>;
  unbannedStateRef: MutableRefObject<IdentityState | null>;
  quotaTargets: QuotaBatchTarget[];
  currentTargetSetKey: string;
  readReady: boolean;
  onlinePanelOpen: boolean;
  mountedRef: MutableRefObject<boolean>;
  busyRef: MutableRefObject<boolean>;
  actionLockedRef: MutableRefObject<boolean>;
  tRef: MutableRefObject<TranslateFn>;
  schedulerRef: MutableRefObject<ForegroundQuotaScheduler | null>;
  setForegroundAutoRefresh: (enabled: boolean) => void;
  setQuotaFeedback: (entry: QuotaFeedbackEntry) => void;
  read: (showSpinner?: boolean) => Promise<boolean>;
  resolveRelayAccountId: (accountId: string, expectedIdentity?: string | null) => string;
}

export function useQuotaBatch(options: UseQuotaBatchOptions) {
  const {
    stateRef,
    unbannedStateRef,
    quotaTargets,
    currentTargetSetKey,
    readReady,
    onlinePanelOpen,
    mountedRef,
    busyRef,
    actionLockedRef,
    tRef,
    schedulerRef,
    setForegroundAutoRefresh,
    setQuotaFeedback,
    read,
    resolveRelayAccountId,
  } = options;

  const [batchBusy, setBatchBusy] = useState(false);
  const batchBusyRef = useRef(false);
  batchBusyRef.current = batchBusy;
  const [batchCanceling, setBatchCanceling] = useState(false);
  const [batchSummary, setBatchSummary] = useState<BatchProgressSummary>({
    inProgress: false,
    requestId: null,
    total: 0,
    completed: 0,
    successCount: 0,
    authRequiredCount: 0,
    errorCount: 0,
  });
  const [cardStatusMap, setCardStatusMap] = useState<Record<string, CardQuotaStatusEntry>>({});
  const currentBatchRequestIdRef = useRef<string | null>(null);
  const frozenBatchTargetsRef = useRef<QuotaBatchTarget[]>([]);
  const batchCancelingRef = useRef(false);
  const lastAdoptedBatchSigRef = useRef<string | null>(null);
  const prevTargetSetKeyRef = useRef<string | null>(null);
  const adoptedTerminalBatchIdRef = useRef<string | null>(null);
  const batchResultsMapRef = useRef<Record<string, OnlineQuotaResult>>({});
  const batchSummaryRef = useRef(batchSummary);
  batchSummaryRef.current = batchSummary;

  function currentFingerprint(accountId: string): string | null | undefined {
    return accountId === 'current'
      ? stateRef.current?.current?.quota_identity
      : stateRef.current?.summaries?.[accountId]?.quota_identity;
  }

  function hasRecentOnlineVerification(accountId: string, fingerprint: string | null | undefined): boolean {
    const record = cardStatusMap[accountId];
    const verifiedAt = record?.result.verified_at_ms;
    return !!fingerprint && record?.expectedIdentity.toLowerCase() === fingerprint.toLowerCase() &&
      typeof verifiedAt === 'number' && Number.isFinite(verifiedAt) && verifiedAt > 0 && verifiedAt <= Date.now();
  }

  async function cancelBatchForTargetChange(requestId: string): Promise<void> {
    try {
      await invokeCommand<'identities_cancel_quota_batch', BatchQuotaResult>('identities_cancel_quota_batch', {requestId});
    } catch {
      // The native task may already have reached a terminal state; the new target set is still isolated in the UI.
    }
  }

  function adoptBatchSnapshot(batch: BatchQuotaResult, restore: boolean): void {
    if (!batch || !/^[0-9a-f]{32}$/i.test(batch.request_id) || !Array.isArray(batch.targets) || !Array.isArray(batch.results)) return;
    if (!restore && currentBatchRequestIdRef.current !== batch.request_id) return;
    const currentTargets = buildBatchTargets(unbannedStateRef.current).targets;
    const targetSetMatches = isValidQuotaTargetSubset(batch.targets, currentTargets);
    if (!targetSetMatches) {
      if (!restore && batch.state !== 'cancelled' && batch.state !== 'deadline_exceeded' && batch.state !== 'completed') {
        void cancelBatchForTargetChange(batch.request_id);
      }
      return;
    }
    if (restore || currentBatchRequestIdRef.current === null) {
      currentBatchRequestIdRef.current = batch.request_id;
      frozenBatchTargetsRef.current = batch.targets.map(target => ({...target}));
    }
    if (currentBatchRequestIdRef.current !== batch.request_id) return;

    const validResults = batch.results.filter(item => {
      const frozen = frozenBatchTargetsRef.current.find(target => target.account_id === item.account_id);
      return !!frozen && frozen.expected_identity.toLowerCase() === item.expected_identity.toLowerCase() &&
        isMatchingBatchTarget(frozen, currentFingerprint(item.account_id));
    });
    const activeTask = !isTerminalBatchState(batch.state);
    const snapSig = `${batch.request_id}:${batch.state}:${batch.completed}:${validResults.length}`;
    if (!restore && lastAdoptedBatchSigRef.current === snapSig) {
      batchBusyRef.current = activeTask;
      setBatchBusy(activeTask);
      if (!activeTask) {
        batchCancelingRef.current = false;
        setBatchCanceling(false);
      }
      return;
    }
    lastAdoptedBatchSigRef.current = snapSig;
    connectionHistory.merge(batch.targets, validResults.map(item => ({
      target: {account_id: item.account_id, expected_identity: item.expected_identity},
      result: item.result,
    })), currentTargets);
    const resultsById = Object.fromEntries(validResults.map(item => [item.account_id, item.result]));
    batchResultsMapRef.current = resultsById;
    const rateLimitedBatch: Array<{accountId: string; retryAtMs?: number | null}> = [];
    for (const item of validResults) {
      if (item.result.status === 'rate_limited' || item.result.reason === 'rate_limited') {
        rateLimitedBatch.push({
          accountId: resolveRelayAccountId(item.account_id, item.expected_identity),
          retryAtMs: item.result.retry_at_ms,
        });
      }
    }
    if (rateLimitedBatch.length > 0) {
      noteRelayAccountsRateLimited(rateLimitedBatch);
    }
    setCardStatusMap(previous => {
      const next = {...previous};
      for (const item of validResults) {
        const statusInfo = formatOnlineQuotaStatus(item.result, Date.now(), tRef.current);
        next[item.account_id] = {
          status: item.result.status,
          message: statusInfo.message,
          isError: statusInfo.isError,
          observedAtMs: item.result.verified_at_ms ?? item.result.observed_at_ms ?? item.result.last_observed_at_ms,
          result: item.result,
          expectedIdentity: item.expected_identity,
        };
      }
      return next;
    });
    const nextSummary = summarizeBatchResult({...batch, results: validResults});
    batchSummaryRef.current = nextSummary;
    setBatchSummary(nextSummary);
    batchBusyRef.current = activeTask;
    setBatchBusy(activeTask);
    if (!activeTask) {
      batchCancelingRef.current = false;
      setBatchCanceling(false);
    }
  }

  async function cancelBatch(): Promise<void> {
    const requestId = currentBatchRequestIdRef.current;
    if (!requestId || batchCancelingRef.current) return;
    batchCancelingRef.current = true;
    setBatchCanceling(true);
    setQuotaFeedback('quotaOnline.cancelling');
    try {
      const result = await invokeCommand<'identities_cancel_quota_batch', BatchQuotaResult>('identities_cancel_quota_batch', {requestId});
      adoptBatchSnapshot(result, false);
    } catch (e) {
      setQuotaFeedback(String(e));
      batchCancelingRef.current = false;
      if (mountedRef.current) setBatchCanceling(false);
    }
  }

  async function refreshAllQuotas(allowBrowserFallback = true, requestedTargets?: QuotaBatchTarget[]): Promise<void> {
    if (actionLockedRef.current || busyRef.current) return;
    if (batchBusyRef.current) return;
    const inventory = buildBatchTargets(unbannedStateRef.current).targets;
    const targets = requestedTargets ?? inventory;
    if (requestedTargets && !isValidQuotaTargetSubset(requestedTargets, inventory)) {
      setQuotaFeedback('quotaOnline.accountMismatch');
      return;
    }
    if (targets.length === 0) {
      setQuotaFeedback('quotaOnline.noValidTargets');
      return;
    }

    const reqId = generateBatchRequestId();
    currentBatchRequestIdRef.current = reqId;
    lastAdoptedBatchSigRef.current = null;
    frozenBatchTargetsRef.current = targets.map(target => ({...target}));
    batchResultsMapRef.current = {};
    batchCancelingRef.current = false;
    setBatchCanceling(false);
    batchBusyRef.current = true;
    setBatchBusy(true);

    const initialSummary: BatchProgressSummary = {
      inProgress: true,
      requestId: reqId,
      state: 'queued',
      total: targets.length,
      completed: 0,
      successCount: 0,
      authRequiredCount: 0,
      errorCount: 0,
    };
    batchSummaryRef.current = initialSummary;
    setBatchSummary(initialSummary);
    setQuotaFeedback('');

    try {
      const res = await invokeCommand<'identities_refresh_all_quotas', BatchQuotaResult>('identities_refresh_all_quotas', {
        targets,
        requestId: reqId,
        allowBrowserFallback,
      });

      if (currentBatchRequestIdRef.current !== reqId) return;
      adoptBatchSnapshot(res, false);
      if (mountedRef.current) await read(false);
      const batchSummarySnapshot = summarizeBatchResult(res);
      setQuotaFeedback({render: tr => formatBatchProgress(batchSummarySnapshot, tr)});
    } catch (e) {
      setQuotaFeedback(String(e));
    } finally {
      if (currentBatchRequestIdRef.current === reqId) {
        try {
          const latest = await invokeCommand<'identities_quota_batch_state', BatchQuotaResult | null>('identities_quota_batch_state', {requestId: reqId});
          if (latest) adoptBatchSnapshot(latest, false);
          else if (batchBusyRef.current) {
            batchCancelingRef.current = false;
            setBatchCanceling(false);
            batchBusyRef.current = false;
            setBatchBusy(false);
            batchSummaryRef.current = {...batchSummaryRef.current, inProgress: false, state: 'cancelled'};
            setBatchSummary(batchSummaryRef.current);
          }
        } catch { /* periodic state recovery remains active while the panel is mounted */ }
      }
    }
  }

  useEffect(() => {
    if (prevTargetSetKeyRef.current !== null && prevTargetSetKeyRef.current !== currentTargetSetKey) {
      setForegroundAutoRefresh(false);
      schedulerRef.current?.setEnabled(false, false);
      schedulerRef.current?.invalidate();
      const frozenStillValid = frozenBatchTargetsRef.current.length === 0 ||
        isValidQuotaTargetSubset(frozenBatchTargetsRef.current, quotaTargets);
      if (batchBusyRef.current && currentBatchRequestIdRef.current && !frozenStillValid) {
        void cancelBatchForTargetChange(currentBatchRequestIdRef.current);
        currentBatchRequestIdRef.current = null;
        frozenBatchTargetsRef.current = [];
        lastAdoptedBatchSigRef.current = null;
        batchCancelingRef.current = false;
        setBatchCanceling(false);
        batchBusyRef.current = false;
        setBatchBusy(false);
        batchSummaryRef.current = {
          ...batchSummaryRef.current,
          inProgress: false,
          state: 'cancelled',
          notRunCount: Math.max(0, batchSummaryRef.current.total - batchSummaryRef.current.completed),
        };
        setBatchSummary(batchSummaryRef.current);
        setQuotaFeedback('quotaOnline.targetSetChanged');
      }
      setCardStatusMap({});
    }
    prevTargetSetKeyRef.current = currentTargetSetKey;
  }, [currentTargetSetKey]);

  useEffect(() => {
    let unlistenProgress: (() => void) | undefined;
    let unlistenFinished: (() => void) | undefined;
    let active = true;
    let progressReadTimer: number | null = null;
    let lastProgressReadAt = 0;
    const scheduleBatchRead = (immediate: boolean) => {
      if (!active || !mountedRef.current) return;
      const flush = () => {
        if (progressReadTimer !== null) {
          window.clearTimeout(progressReadTimer);
          progressReadTimer = null;
        }
        lastProgressReadAt = Date.now();
        if (active && mountedRef.current && !busyRef.current) void read(false);
      };
      if (immediate) {
        flush();
        return;
      }
      const elapsed = Date.now() - lastProgressReadAt;
      if (elapsed >= 800) {
        flush();
      } else if (progressReadTimer === null) {
        progressReadTimer = window.setTimeout(flush, 800 - elapsed);
      }
    };
    void listenEvent<QuotaBatchProgress>('quota-batch-progress', event => {
      if (!active || !mountedRef.current) return;
      const payload = event.payload;
      if (!payload || payload.request_id !== currentBatchRequestIdRef.current) return;
      const frozenTarget = frozenBatchTargetsRef.current.find(target => target.account_id === payload.account_id);
      const expectedFp = payload.account_id === 'current'
        ? stateRef.current?.current?.quota_identity
        : stateRef.current?.summaries?.[payload.account_id]?.quota_identity;
      if (!frozenTarget || frozenTarget.expected_identity !== payload.expected_identity ||
          !isMatchingBatchTarget(frozenTarget, expectedFp)) return;
      connectionHistory.merge(frozenBatchTargetsRef.current, [{target: frozenTarget, result: payload.result}],
        buildBatchTargets(unbannedStateRef.current).targets);

      const {nextSummary, updatedResultsMap} = aggregateBatchProgress(
        batchSummaryRef.current,
        batchResultsMapRef.current,
        payload,
      );
      batchResultsMapRef.current = updatedResultsMap;
      batchSummaryRef.current = nextSummary;
      setBatchSummary(nextSummary);

      const statusInfo = formatOnlineQuotaStatus(payload.result, Date.now(), tRef.current);
      if (payload.result.status === 'rate_limited' || payload.result.reason === 'rate_limited') {
        const relayAccId = resolveRelayAccountId(payload.account_id, payload.expected_identity);
        noteRelayAccountRateLimited(relayAccId, payload.result.retry_at_ms);
      }
      setCardStatusMap(prev => ({
        ...prev,
        [payload.account_id]: {
          status: payload.result.status,
          message: statusInfo.message,
          isError: statusInfo.isError,
          observedAtMs: payload.result.observed_at_ms ?? payload.result.last_observed_at_ms,
          result: payload.result,
          expectedIdentity: payload.expected_identity,
        },
      }));

      scheduleBatchRead(false);
    })
      .then(fn => {
        if (!active || !mountedRef.current) fn();
        else unlistenProgress = fn;
      })
      .catch(() => {});
    void listenEvent<{request_id?: string}>('quota-batch-finished', event => {
      if (!active || !mountedRef.current) return;
      if (event.payload?.request_id && event.payload.request_id !== currentBatchRequestIdRef.current) return;
      scheduleBatchRead(true);
    })
      .then(fn => {
        if (!active || !mountedRef.current) fn();
        else unlistenFinished = fn;
      })
      .catch(() => {});
    return () => {
      active = false;
      if (progressReadTimer !== null) window.clearTimeout(progressReadTimer);
      if (unlistenProgress) unlistenProgress();
      if (unlistenFinished) unlistenFinished();
    };
  }, []);

  useEffect(() => {
    if (!readReady) return;
    if (onlinePanelOpen && adoptedTerminalBatchIdRef.current !== null && !batchBusyRef.current) return;
    let live = true;
    void invokeCommand<'identities_quota_batch_state', BatchQuotaResult | null>('identities_quota_batch_state', {requestId: null})
      .then(batch => {
        if (!live || !batch) return;
        if (!isTerminalBatchState(batch.state)) {
          adoptedTerminalBatchIdRef.current = null;
          adoptBatchSnapshot(batch, true);
        } else if (onlinePanelOpen && adoptedTerminalBatchIdRef.current !== batch.request_id) {
          adoptedTerminalBatchIdRef.current = batch.request_id;
          adoptBatchSnapshot(batch, true);
        }
      })
      .catch(() => {});
    return () => { live = false; };
  }, [readReady, onlinePanelOpen]);

  useEffect(() => {
    const requestId = currentBatchRequestIdRef.current;
    if (!batchBusy || !requestId) return;
    let live = true;
    const poll = async () => {
      try {
        const snapshot = await invokeCommand<'identities_quota_batch_state', BatchQuotaResult | null>('identities_quota_batch_state', {requestId});
        if (live && snapshot) adoptBatchSnapshot(snapshot, false);
      } catch {
        // The native task remains authoritative; a transient state-read error cannot unlock destructive actions.
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 1500);
    return () => { live = false; window.clearInterval(timer); };
  }, [batchBusy, batchSummary.requestId]);

  return {
    batchBusy,
    batchBusyRef,
    batchCanceling,
    batchSummary,
    cardStatusMap,
    hasRecentOnlineVerification,
    cancelBatch,
    refreshAllQuotas,
  };
}
