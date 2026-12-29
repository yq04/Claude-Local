/**
 * [INPUT]: Smart Relay pool evaluation, slot/browser proxy alignment, CLI launcher/wrapper controls, and parent relay/browser/verification callbacks.
 * [OUTPUT]: Controlled `SmartRelayModal` dialog (`identity-relay-dialog`, width 720) with pool summary, account rows (including cooldown/no-return lock badges & one-click unlock via `clearAccountCooldown(id, true)`), one-click bulk browser-proxy lock, per-slot proxy editors with bidirectional CLI<->browser alignment and active-account safe apply-to-CLI control, routing strategy controls, and CLI handoff/toolchain controls with per-exit concurrency.
 * [POS]: Submodule of `src/identities.tsx`; preserves single-axis layout, `.identity-relay-banner-actions`, `.identity-relay-awaiting-pill`, and `{open ? (...) : null}` lazy mount.
 * [PROTOCOL]: Update this header and `src/identities/CLAUDE.md` when changing Smart Relay modal props or DOM structure.
 */
import {useEffect, useRef, useState} from 'react';
import {invokeCommand, safeIgnoreIpc} from '../ipc/client';
import {Button, Checkbox, Switch} from 'cromma-ui';
import {AppDialog} from '../dialog';
import {formatCompactEta} from '../identity-quota';
import type {Identity, IdentityState} from '../identity-model';
import type {QuotaBatchTarget} from '../identity-online-quota';
import {maskDisplayName} from '../settings-model';
import {RelayAccountList} from './RelayAccountList';
import {RelayStrategyForm} from './RelayStrategyForm';
import {
  browserProxyToSlotHttpProxy,
  buildSubagentMarkdownTemplate,
  canSyncNativeSmartRelay,
  collectBrowserProxyLockCandidates,
  findSameExitClusterWarning,
  findSharedRelayExitPair,
  flushNativeSmartRelaySync,
  formatLaunchDirChip,
  getLastNativeSmartRelaySyncError,
  isSlotBrowserProxyAligned,
  RELAY_CLI_EFFORTS,
  RELAY_CLI_MODELS,
  RELAY_HANDOFF_MODES,
  RELAY_MAX_SAME_EXIT_CONCURRENCIES,
  relayCliModelDisplayLabel,
  removeRelayLaunchDir,
  resetSmartRelayConfig,
  resolveEffectiveSlotCliProxy,
  syncNativeSmartRelayConfigIfLive,
  updateSmartRelayConfig,
  validateSlotHttpProxy,
  type HandoffSummary,
  type RelayCandidate,
  type RelayEvaluation,
  type RelayPoolSummary,
  type SmartRelayConfig,
} from '../smart-relay-model';
import {copyTextWithClipboardFallback, normalizeNativeErrorKey, type QuotaFeedbackEntry, type TranslateFn} from './IdentityCardPrimitives';

export interface SmartRelayModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  state: IdentityState | null;
  current: IdentityState['current'] | undefined;
  active: Identity | undefined;
  smartRelay: SmartRelayConfig;
  cliDefaultProxy: string | null | undefined;
  relayEval: RelayEvaluation;
  relayPoolSummary: RelayPoolSummary;
  sameExitCluster: ReturnType<typeof findSameExitClusterWarning>;
  relayRecommendedSaved: {
    row: Identity;
    effectiveRem: number;
    inferred: boolean;
    isPreferred: boolean;
  } | null;
  recentLaunchDirs: string[];
  launchRelayBusy: boolean;
  launchCwdDraft: string;
  onLaunchCwdDraftChange: (value: string) => void;
  onLaunchRelayTerminal: (
    explicitCwd?: string,
    onRelayFeedback?: (fb: {text: string; isError?: boolean} | null) => void,
  ) => Promise<void>;
  blocked: boolean;
  busy: boolean;
  batchBusy: boolean;
  loading: boolean;
  syncingAccountIds: Record<string, boolean>;
  nowSec: number;
  privacyMask: boolean;
  quotaDisplay: 'remaining' | 'used';
  onCommitRelayBrowserState: (nextState: IdentityState) => void;
  onQuotaFeedback: (entry: QuotaFeedbackEntry) => void;
  onOpenCurrentUsage: (expectedIdentity: string) => Promise<void>;
  onOpenAccountBrowser: (target: QuotaBatchTarget, openMode?: 'usage' | 'claude_ai') => Promise<void>;
  onVerifyReset: (
    accountId: string | undefined,
    expectedIdentity: string | undefined,
    onRelayFeedback: (fb: {text: string; isError?: boolean}) => void,
  ) => Promise<void>;
  onSwitchCandidate: (row: Identity) => void;
  onOpenSnapshot: () => void;
  onRequestBanAccount?: (
    id: string,
    name: string,
    email: string | null,
    reason: 'manual' | 'auth_failure',
  ) => void;
  t: TranslateFn;
}

export function SmartRelayModal({
  open,
  onOpenChange,
  state,
  current,
  active,
  smartRelay,
  cliDefaultProxy,
  relayEval,
  relayPoolSummary,
  sameExitCluster,
  relayRecommendedSaved,
  recentLaunchDirs,
  launchRelayBusy,
  launchCwdDraft,
  onLaunchCwdDraftChange,
  onLaunchRelayTerminal,
  blocked,
  busy,
  batchBusy,
  loading,
  syncingAccountIds,
  nowSec,
  privacyMask,
  quotaDisplay,
  onCommitRelayBrowserState,
  onQuotaFeedback,
  onOpenCurrentUsage,
  onOpenAccountBrowser,
  onVerifyReset,
  onSwitchCandidate,
  onOpenSnapshot,
  onRequestBanAccount,
  t,
}: SmartRelayModalProps) {
  const [cliWrappersBusy, setCliWrappersBusy] = useState(false);
  const [cliWrappersFeedback, setCliWrappersFeedback] = useState<{text: string; isError?: boolean} | null>(null);
  const [slotProxyDrafts, setSlotProxyDrafts] = useState<Record<string, string>>({});
  const [slotProxyErrors, setSlotProxyErrors] = useState<Record<string, string>>({});
  const [expandedProxyIds, setExpandedProxyIds] = useState<Record<string, boolean>>({});
  const [syncingBrowserProxyIds, setSyncingBrowserProxyIds] = useState<Record<string, boolean>>({});
  const [browserProxySyncFeedback, setBrowserProxySyncFeedback] = useState<Record<string, {text: string; isError?: boolean}>>({});
  const [applyingActiveCliProxy, setApplyingActiveCliProxy] = useState(false);
  const [activeCliApplyFeedback, setActiveCliApplyFeedback] = useState<{text: string; isError?: boolean} | null>(null);
  const [latestHandoff, setLatestHandoff] = useState<HandoffSummary | null>(null);
  const focusedSlotProxyIdRef = useRef<string | null>(null);
  const latestSlotProxiesRef = useRef<Record<string, string>>(smartRelay.slotProxies);
  latestSlotProxiesRef.current = smartRelay.slotProxies;
  const slotProxyDraftsRef = useRef<Record<string, string>>(slotProxyDrafts);
  slotProxyDraftsRef.current = slotProxyDrafts;
  const handoffSeqRef = useRef(0);
  const mountedRef = useRef(true);
  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    const seq = ++handoffSeqRef.current;
    if (!open) {
      focusedSlotProxyIdRef.current = null;
      return;
    }
    focusedSlotProxyIdRef.current = null;
    setCliWrappersFeedback(null);
    setBrowserProxySyncFeedback({});
    setActiveCliApplyFeedback(null);
    setLatestHandoff(null);
    setSlotProxyErrors({});
    setSlotProxyDrafts({...smartRelay.slotProxies});
    slotProxyDraftsRef.current = {...smartRelay.slotProxies};
    latestSlotProxiesRef.current = {...smartRelay.slotProxies};
    setExpandedProxyIds({});
    void syncNativeSmartRelayConfigIfLive();
    if (canSyncNativeSmartRelay()) {
      void safeIgnoreIpc(
        invokeCommand<'identities_latest_handoff', HandoffSummary | null>('identities_latest_handoff'),
        'relay.latest_handoff',
        null,
      ).then(res => {
        if (mountedRef.current && handoffSeqRef.current === seq && res && typeof res === 'object') {
          setLatestHandoff(res);
        }
      });
    }
    return () => {
      handoffSeqRef.current += 1;
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    setSlotProxyDrafts(prev => {
      const focusedId = focusedSlotProxyIdRef.current;
      const next: Record<string, string> = {...smartRelay.slotProxies};
      if (focusedId && Object.prototype.hasOwnProperty.call(prev, focusedId)) {
        next[focusedId] = prev[focusedId];
      }
      return next;
    });
  }, [open, smartRelay.slotProxies]);

  async function openRelayAccountUsage(cand: RelayCandidate): Promise<void> {
    const summary = cand.isCurrent ? current : state?.summaries?.[cand.id];
    const expectedIdentity = summary?.quota_identity;
    if (!expectedIdentity) {
      onQuotaFeedback('browser.cliIdentityUnavailable');
      return;
    }
    if (cand.isCurrent) {
      await onOpenCurrentUsage(expectedIdentity);
      return;
    }
    await onOpenAccountBrowser({account_id: cand.id, expected_identity: expectedIdentity}, 'usage');
  }

  function commitSlotProxy(accountId: string, rawValue: string): void {
    if (!accountId || accountId === 'current') return;
    const res = validateSlotHttpProxy(rawValue);
    if (!res.ok) {
      setSlotProxyErrors(prev => ({...prev, [accountId]: res.errorKey || 'relay.proxy.invalidHttp'}));
      return;
    }
    setSlotProxyErrors(prev => {
      if (!(accountId in prev)) return prev;
      const next = {...prev};
      delete next[accountId];
      return next;
    });
    slotProxyDraftsRef.current = {...slotProxyDraftsRef.current, [accountId]: res.normalized};
    setSlotProxyDrafts(prev => ({...prev, [accountId]: res.normalized}));
    const existing = latestSlotProxiesRef.current[accountId] ?? '';
    if (existing === res.normalized) return;
    if (active?.id === accountId) {
      setActiveCliApplyFeedback(null);
    }
    const nextSlotProxies = {...latestSlotProxiesRef.current};
    if (res.normalized) {
      nextSlotProxies[accountId] = res.normalized;
    } else {
      delete nextSlotProxies[accountId];
    }
    latestSlotProxiesRef.current = nextSlotProxies;
    updateSmartRelayConfig({slotProxies: nextSlotProxies});
  }

  function flushPendingSlotProxies(): void {
    let changed = false;
    const nextSlotProxies = {...latestSlotProxiesRef.current};
    for (const [accountId, draft] of Object.entries(slotProxyDraftsRef.current)) {
      if (!accountId || accountId === 'current') continue;
      const res = validateSlotHttpProxy(draft);
      if (!res.ok) continue;
      const existing = nextSlotProxies[accountId] ?? '';
      if (existing === res.normalized) continue;
      changed = true;
      if (res.normalized) {
        nextSlotProxies[accountId] = res.normalized;
      } else {
        delete nextSlotProxies[accountId];
      }
    }
    if (changed) {
      latestSlotProxiesRef.current = nextSlotProxies;
      updateSmartRelayConfig({slotProxies: nextSlotProxies});
    }
  }

  function adoptBrowserSlotProxy(accountId: string, browserHttpProxy: string): void {
    if (!accountId || accountId === 'current' || !browserHttpProxy) return;
    commitSlotProxy(accountId, browserHttpProxy);
    setBrowserProxySyncFeedback(prev => ({
      ...prev,
      [accountId]: {text: tRef.current('relay.browserSlotAdopted')},
    }));
  }

  const browserLockCandidates = collectBrowserProxyLockCandidates(
    relayEval.candidates.map(c => c.id),
    smartRelay.slotProxies,
    state?.slot_browser_proxies,
    state?.banned_accounts,
  );

  function lockProxiesFromBrowser(): void {
    if (browserLockCandidates.length === 0) return;
    const nextSlotProxies = {...smartRelay.slotProxies};
    const lockedIds = new Set<string>();
    for (const item of browserLockCandidates) {
      nextSlotProxies[item.id] = item.httpProxy;
      lockedIds.add(item.id);
    }
    if (active?.id && lockedIds.has(active.id)) {
      setActiveCliApplyFeedback(null);
    }
    setSlotProxyErrors(prev => {
      let changed = false;
      const next = {...prev};
      for (const id of lockedIds) {
        if (id in next) {
          delete next[id];
          changed = true;
        }
      }
      return changed ? next : prev;
    });
    setSlotProxyDrafts(prev => {
      const next = {...prev};
      for (const item of browserLockCandidates) {
        next[item.id] = item.httpProxy;
      }
      slotProxyDraftsRef.current = next;
      return next;
    });
    latestSlotProxiesRef.current = nextSlotProxies;
    updateSmartRelayConfig({slotProxies: nextSlotProxies});
  }

  async function applyActiveSlotProxyToCli(accountId: string, pendingDraft?: string): Promise<void> {
    if (!accountId || accountId === 'current' || applyingActiveCliProxy) return;
    if (pendingDraft !== undefined) {
      const res = validateSlotHttpProxy(pendingDraft);
      if (!res.ok) {
        setSlotProxyErrors(prev => ({...prev, [accountId]: res.errorKey || 'relay.proxy.invalidHttp'}));
        return;
      }
      commitSlotProxy(accountId, pendingDraft);
    }
    setApplyingActiveCliProxy(true);
    setActiveCliApplyFeedback(null);
    try {
      await flushNativeSmartRelaySync();
      const syncErr = getLastNativeSmartRelaySyncError();
      if (syncErr) {
        throw new Error(syncErr);
      }
      const nextState = await invokeCommand<'identities_apply_active_slot_proxy', IdentityState>('identities_apply_active_slot_proxy');
      if (mountedRef.current && nextState && typeof nextState === 'object') {
        onCommitRelayBrowserState(nextState);
        await syncNativeSmartRelayConfigIfLive();
        if (mountedRef.current) {
          setActiveCliApplyFeedback({text: tRef.current('relay.applyActiveCliDone')});
        }
      }
    } catch (err) {
      if (mountedRef.current) {
        const msgKey = normalizeNativeErrorKey(err);
        setActiveCliApplyFeedback({text: tRef.current(msgKey), isError: true});
      }
    } finally {
      if (mountedRef.current) {
        setApplyingActiveCliProxy(false);
      }
    }
  }

  async function syncSlotBrowserProxy(accountId: string, pendingDraft?: string): Promise<void> {
    if (!accountId || accountId === 'current' || syncingBrowserProxyIds[accountId]) return;
    if (pendingDraft !== undefined) {
      const res = validateSlotHttpProxy(pendingDraft);
      if (!res.ok || !res.normalized) {
        setSlotProxyErrors(prev => ({...prev, [accountId]: res.errorKey || 'relay.proxy.invalidHttp'}));
        return;
      }
      commitSlotProxy(accountId, pendingDraft);
    }
    setSyncingBrowserProxyIds(prev => ({...prev, [accountId]: true}));
    setBrowserProxySyncFeedback(prev => {
      if (!(accountId in prev)) return prev;
      const next = {...prev};
      delete next[accountId];
      return next;
    });
    try {
      await flushNativeSmartRelaySync();
      const syncErr = getLastNativeSmartRelaySyncError();
      if (syncErr) {
        throw new Error(syncErr);
      }
      const nextState = await invokeCommand<'identities_sync_browser_proxy', IdentityState>('identities_sync_browser_proxy', {id: accountId});
      if (mountedRef.current && nextState && typeof nextState === 'object') {
        onCommitRelayBrowserState(nextState);
        setBrowserProxySyncFeedback(prev => ({
          ...prev,
          [accountId]: {text: tRef.current('relay.browserSlotSynced')},
        }));
      }
    } catch (err) {
      if (mountedRef.current) {
        const msgKey = normalizeNativeErrorKey(err);
        setBrowserProxySyncFeedback(prev => ({
          ...prev,
          [accountId]: {text: tRef.current(msgKey), isError: true},
        }));
      }
    } finally {
      if (mountedRef.current) {
        setSyncingBrowserProxyIds(prev => {
          const next = {...prev};
          delete next[accountId];
          return next;
        });
      }
    }
  }

  async function installCliWrappers(): Promise<void> {
    if (cliWrappersBusy) return;
    setCliWrappersBusy(true);
    setCliWrappersFeedback(null);
    try {
      await invokeCommand<'identities_install_cli_wrappers', {agent_path?: string | null} | null>('identities_install_cli_wrappers');
      if (mountedRef.current) {
        setCliWrappersFeedback({text: tRef.current('relay.deployCliAndAgentOk')});
      }
    } catch (err) {
      if (mountedRef.current) {
        setCliWrappersFeedback({text: tRef.current(normalizeNativeErrorKey(err)), isError: true});
      }
    } finally {
      if (mountedRef.current) setCliWrappersBusy(false);
    }
  }

  async function copyRelayCommand(): Promise<void> {
    const cmd = smartRelay.autoContinueOnRelay ? 'claude-relay -AutoContinue' : 'claude-relay';
    const ok = await copyTextWithClipboardFallback(cmd);
    if (mountedRef.current) {
      setCliWrappersFeedback(
        ok
          ? {text: tRef.current('relay.copiedRelayCmd', {cmd})}
          : {text: tRef.current('relay.copyFailed'), isError: true},
      );
    }
  }

  async function copySubagentTemplate(): Promise<void> {
    const ok = await copyTextWithClipboardFallback(buildSubagentMarkdownTemplate());
    if (mountedRef.current) {
      setCliWrappersFeedback(
        ok
          ? {text: tRef.current('relay.copiedSubagentTpl')}
          : {text: tRef.current('relay.copyFailed'), isError: true},
      );
    }
  }

  return (
    <AppDialog
      open={open}
      onOpenChange={nextOpen => {
        if (!nextOpen) flushPendingSlotProxies();
        onOpenChange(nextOpen);
      }}
      title={t('relay.dialogTitle')}
      description={t('relay.dialogDesc')}
      width={720}
      className="identity-relay-dialog"
      footer={
        <div className="identity-dialog-footer-spread">
          <Button
            variant="ghost"
            size="small"
            onClick={() => {
              resetSmartRelayConfig();
              latestSlotProxiesRef.current = {};
              slotProxyDraftsRef.current = {};
              setSlotProxyDrafts({});
              setSlotProxyErrors({});
            }}
          >
            {t('settings.relayResetBtn')}
          </Button>
          <div className="identity-relay-banner-actions">
            {relayRecommendedSaved && (
              <Button
                variant="secondary"
                size="small"
                disabled={blocked}
                onClick={() => {
                  flushPendingSlotProxies();
                  onOpenChange(false);
                  onSwitchCandidate(relayRecommendedSaved.row);
                }}
              >
                {t('relay.relaySwitchNow', {
                  target: maskDisplayName(
                    relayRecommendedSaved.row.name,
                    state?.summaries?.[relayRecommendedSaved.row.id]?.email,
                    privacyMask,
                  ),
                })}
              </Button>
            )}
            <Button
              variant="primary"
              size="small"
              onClick={() => {
                flushPendingSlotProxies();
                onOpenChange(false);
              }}
            >
              {t('关闭')}
            </Button>
          </div>
        </div>
      }
    >
      {open ? (
        <div className="identity-relay-panel">
          <div className="identity-relay-master-row">
            <div>
              <strong>{t('settings.relayEnableLabel')}</strong>
              <p>{t('settings.relayEnableHint')}</p>
            </div>
            <label className="identity-auto-refresh-toggle">
              <Switch
                checked={smartRelay.enabled}
                onCheckedChange={checked => updateSmartRelayConfig({enabled: checked})}
                aria-label={t('settings.relayEnableLabel')}
              />
            </label>
          </div>

          <div className="identity-relay-pool-summary" data-relay-pool-summary>
            <span className="identity-relay-pool-stat">
              <span>{t('relay.pool.ready')}:</span>
              <strong>{relayPoolSummary.readyCount}/{relayPoolSummary.includedCount}</strong>
            </span>
            <span className="identity-relay-pool-stat">
              <span>{t('relay.pool.avg5hRem')}:</span>
              <strong>{relayPoolSummary.avg5hRemainingPct}%</strong>
            </span>
            <span className="identity-relay-pool-stat">
              <span>{t('relay.pool.avg7dRem')}:</span>
              <strong>{relayPoolSummary.avgRem7dPct}%</strong>
            </span>
            <span className="identity-relay-pool-stat">
              <span>{t('relay.pool.manualResets')}:</span>
              <strong>{relayPoolSummary.totalManualResetsRemaining}</strong>
            </span>
            {relayPoolSummary.soonestResetSec && (
              <span className="identity-relay-pool-stat">
                <span>{t('relay.pool.nextReset')}:</span>
                <strong>{formatCompactEta(relayPoolSummary.soonestResetSec, nowSec)}</strong>
              </span>
            )}
            {relayPoolSummary.totalManualResetsRemaining > 0 && smartRelay.strategy !== 'reset_harvest' && (
              <button
                type="button"
                className="identity-relay-harvest-recommend-btn"
                data-relay-recommend-harvest
                onClick={() => updateSmartRelayConfig({enabled: true, strategy: 'reset_harvest'})}
              >
                {t('relay.recommendHarvestChip', {count: relayPoolSummary.totalManualResetsRemaining})}
              </button>
            )}
          </div>

          {current?.present && !active && (
            <div className="identity-unsaved-pool-hint" role="note" data-relay-unsaved-hint>
              <span>{t('identities.unsavedPoolHint')}</span>
              <Button
                variant="secondary"
                size="small"
                disabled={blocked}
                onClick={() => {
                  flushPendingSlotProxies();
                  onOpenChange(false);
                  onOpenSnapshot();
                }}
              >
                {t('identities.unsavedSaveNow')}
              </Button>
            </div>
          )}

          <RelayAccountList
            relayEval={relayEval}
            smartRelay={smartRelay}
            state={state}
            current={current}
            cliDefaultProxy={cliDefaultProxy}
            latestHandoff={latestHandoff}
            sameExitCluster={sameExitCluster}
            browserLockCandidatesCount={browserLockCandidates.length}
            nowSec={nowSec}
            privacyMask={privacyMask}
            quotaDisplay={quotaDisplay}
            busy={busy}
            batchBusy={batchBusy}
            loading={loading}
            blocked={blocked}
            syncingAccountIds={syncingAccountIds}
            slotProxyDrafts={slotProxyDrafts}
            slotProxyErrors={slotProxyErrors}
            expandedProxyIds={expandedProxyIds}
            browserProxySyncFeedback={browserProxySyncFeedback}
            syncingBrowserProxyIds={syncingBrowserProxyIds}
            activeCliApplyFeedback={activeCliApplyFeedback}
            applyingActiveCliProxy={applyingActiveCliProxy}
            mountedRef={mountedRef}
            slotProxyDraftsRef={slotProxyDraftsRef}
            latestSlotProxiesRef={latestSlotProxiesRef}
            focusedSlotProxyIdRef={focusedSlotProxyIdRef}
            setSlotProxyDrafts={setSlotProxyDrafts}
            setSlotProxyErrors={setSlotProxyErrors}
            setExpandedProxyIds={setExpandedProxyIds}
            setActiveCliApplyFeedback={setActiveCliApplyFeedback}
            setCliWrappersFeedback={setCliWrappersFeedback}
            lockProxiesFromBrowser={lockProxiesFromBrowser}
            openRelayAccountUsage={openRelayAccountUsage}
            onVerifyReset={onVerifyReset}
            flushPendingSlotProxies={flushPendingSlotProxies}
            commitSlotProxy={commitSlotProxy}
            applyActiveSlotProxyToCli={applyActiveSlotProxyToCli}
            adoptBrowserSlotProxy={adoptBrowserSlotProxy}
            syncSlotBrowserProxy={syncSlotBrowserProxy}
            onCloseModal={() => onOpenChange(false)}
            onRequestBanAccount={onRequestBanAccount}
          />

          <RelayStrategyForm
            variant="chips"
            config={smartRelay}
            onUpdate={patch => updateSmartRelayConfig(patch)}
          />

          <section className="identity-relay-section identity-relay-cli-section" aria-label={t('relay.cliSectionTitle')}>
            <div className="identity-relay-section-head">
              <h3>{t('relay.cliSectionTitle')}</h3>
              {latestHandoff?.handoffReason && (
                <span
                  className="identity-relay-handoff-reason-pill"
                  data-relay-handoff-reason={latestHandoff.handoffReason}
                  title={t('relay.handoffReasonTooltip')}
                >
                  {(() => {
                    const reason = latestHandoff.handoffReason;
                    const reasonKeyMap: Record<string, string> = {
                      threshold_reached: 'relay.handoffReason.threshold_reached',
                      rate_limited: 'relay.handoffReason.rate_limited',
                      auth_failure_quarantined: 'relay.handoffReason.auth_failure_quarantined',
                      preferred_recovered: 'relay.handoffReason.preferred_recovered',
                      awaiting_manual_reset: 'relay.handoffReason.awaiting_manual_reset',
                      external_worker_timeout: 'relay.handoffReason.external_worker_timeout',
                      forced_stop: 'relay.handoffReason.forced_stop',
                    };
                    return reasonKeyMap[reason] ? t(reasonKeyMap[reason]) : reason;
                  })()}
                </span>
              )}
            </div>
            <div className="identity-relay-form-rows identity-relay-cli-rows">
              <div className="identity-relay-form-row" data-relay-cli-model-row>
                <span className="identity-relay-form-label">{t('relay.cliModelLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-wakeup-presets">
                    {RELAY_CLI_MODELS.map(model => (
                      <button
                        key={model || 'follow'}
                        type="button"
                        data-relay-cli-model={model || 'follow'}
                        title={model === 'opusplan' ? t('relay.cliModelOpusPlanDesc') : undefined}
                        className={`wakeup-preset-chip${smartRelay.defaultCliModel === model ? ' active' : ''}`}
                        onClick={() => updateSmartRelayConfig({defaultCliModel: model})}
                      >
                        {relayCliModelDisplayLabel(model, t('relay.cliFollowSettings'))}
                      </button>
                    ))}
                  </div>
                  <p className="identity-relay-form-desc">
                    {t(smartRelay.defaultCliModel === 'opusplan' ? 'relay.cliModelOpusPlanDesc' : 'relay.cliModelDesc')}
                  </p>
                </div>
              </div>

              <div className="identity-relay-form-row" data-relay-cli-effort-row>
                <span className="identity-relay-form-label">{t('relay.cliEffortLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-wakeup-presets">
                    {RELAY_CLI_EFFORTS.map(effort => (
                      <button
                        key={effort || 'follow'}
                        type="button"
                        data-relay-cli-effort={effort || 'follow'}
                        className={`wakeup-preset-chip${smartRelay.defaultCliEffort === effort ? ' active' : ''}`}
                        onClick={() => updateSmartRelayConfig({defaultCliEffort: effort})}
                      >
                        {effort || t('relay.cliFollowSettings')}
                      </button>
                    ))}
                  </div>
                  <p className="identity-relay-form-desc">
                    {t(smartRelay.defaultCliEffort === 'max' ? 'relay.cliEffortMaxDesc' : 'relay.cliEffortDesc')}
                  </p>
                </div>
              </div>

              <div className="identity-relay-form-row">
                <span className="identity-relay-form-label">{t('relay.continuationModeLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-wakeup-presets">
                    <button
                      type="button"
                      className={`wakeup-preset-chip${!smartRelay.autoContinueOnRelay ? ' active' : ''}`}
                      onClick={() => updateSmartRelayConfig({autoContinueOnRelay: false})}
                    >
                      {t('relay.autoContinueOff')}
                    </button>
                    <button
                      type="button"
                      className={`wakeup-preset-chip${smartRelay.autoContinueOnRelay ? ' active' : ''}`}
                      onClick={() => updateSmartRelayConfig({autoContinueOnRelay: true})}
                    >
                      {t('relay.autoContinueOn')}
                    </button>
                  </div>
                  <p className="identity-relay-form-desc">
                    {t(smartRelay.autoContinueOnRelay ? 'relay.autoContinueOnDesc' : 'relay.autoContinueOffDesc')}
                  </p>
                </div>
              </div>

              <div className="identity-relay-form-row">
                <span className="identity-relay-form-label">{t('identities.smartRelay.maxSameExitConcurrency')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-wakeup-presets" role="group" aria-label={t('identities.smartRelay.maxSameExitConcurrency')}>
                    {RELAY_MAX_SAME_EXIT_CONCURRENCIES.map(limit => (
                      <button
                        key={limit}
                        type="button"
                        aria-pressed={smartRelay.maxSameExitConcurrency === limit}
                        className={`wakeup-preset-chip${smartRelay.maxSameExitConcurrency === limit ? ' active' : ''}`}
                        onClick={() => updateSmartRelayConfig({maxSameExitConcurrency: limit})}
                      >
                        {limit}
                      </button>
                    ))}
                  </div>
                  <p className="identity-relay-form-desc">{t('identities.smartRelay.maxSameExitConcurrencyDesc')}</p>
                </div>
              </div>

              <div className="identity-relay-form-row" data-relay-handoff-mode-row>
                <span className="identity-relay-form-label">{t('relay.handoffModeLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-wakeup-presets" role="group" aria-label={t('relay.handoffModeLabel')}>
                    {RELAY_HANDOFF_MODES.map(mode => (
                      <button
                        key={mode}
                        type="button"
                        data-relay-handoff-mode={mode}
                        aria-pressed={smartRelay.relayHandoffMode === mode}
                        className={`wakeup-preset-chip${smartRelay.relayHandoffMode === mode ? ' active' : ''}`}
                        onClick={() => updateSmartRelayConfig({relayHandoffMode: mode})}
                      >
                        {t(mode === 'clean_handoff' ? 'relay.handoffModeClean' : 'relay.handoffModeFork')}
                      </button>
                    ))}
                  </div>
                  <p className="identity-relay-form-desc">
                    {t(smartRelay.relayHandoffMode === 'fork_resume' ? 'relay.handoffModeForkDesc' : 'relay.handoffModeCleanDesc')}
                  </p>
                  {smartRelay.relayHandoffMode === 'fork_resume' && (() => {
                    const sharedExit = findSharedRelayExitPair(
                      relayEval.candidates,
                      smartRelay.slotProxies,
                      cliDefaultProxy,
                      state?.banned_accounts,
                    );
                    return (
                      <div
                        className="identity-unsaved-pool-hint identity-relay-handoff-warn"
                        role="alert"
                        data-relay-handoff-warning
                        data-relay-fork-shared-exit={sharedExit?.endpoint}
                      >
                        <span>
                          <strong>{t('relay.handoffForkWarnTitle')}</strong>
                          <span>
                            {t('relay.handoffForkWarnDesc')}
                            {sharedExit
                              ? ` ${t('relay.handoffForkSharedExitBlocked', {count: sharedExit.count, endpoint: sharedExit.endpoint})}`
                              : ''}
                          </span>
                        </span>
                      </div>
                    );
                  })()}
                </div>
              </div>

              <div className="identity-relay-form-row">
                <span className="identity-relay-form-label">{t('relay.launchTerminalLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-relay-launch-row">
                    <input
                      type="text"
                      className="identity-relay-cwd-input"
                      data-relay-launch-cwd
                      placeholder={t('relay.launchCwdPlaceholder')}
                      aria-label={t('relay.launchCwdPlaceholder')}
                      value={launchCwdDraft}
                      onChange={e => onLaunchCwdDraftChange(e.target.value)}
                      onKeyDown={e => {
                        if (e.key === 'Enter') {
                          e.preventDefault();
                          void onLaunchRelayTerminal(undefined, fb => {
                            if (mountedRef.current) setCliWrappersFeedback(fb);
                          });
                        }
                      }}
                    />
                    <Button
                      variant="secondary"
                      size="small"
                      data-launch-relay-cli
                      loading={launchRelayBusy}
                      disabled={launchRelayBusy}
                      onClick={() =>
                        void onLaunchRelayTerminal(undefined, fb => {
                          if (mountedRef.current) setCliWrappersFeedback(fb);
                        })
                      }
                    >
                      {t('relay.launchTerminalBtn')}
                    </Button>
                  </div>
                  {recentLaunchDirs.length > 0 && (
                    <div className="identity-relay-mru-row" data-relay-recent-dirs>
                      <span className="identity-relay-mru-label">{t('relay.launchRecentLabel')}</span>
                      {recentLaunchDirs.map(dir => {
                        const chip = formatLaunchDirChip(dir);
                        return (
                          <span className="identity-relay-mru-chip" key={dir}>
                            <button
                              type="button"
                              className="identity-relay-mru-open"
                              title={dir}
                              disabled={launchRelayBusy}
                              onClick={() => {
                                onLaunchCwdDraftChange(dir);
                                void onLaunchRelayTerminal(dir, fb => {
                                  if (mountedRef.current) setCliWrappersFeedback(fb);
                                });
                              }}
                            >
                              <strong>{chip.leaf}</strong>
                              {chip.parent && <small>{chip.parent}</small>}
                            </button>
                            <button
                              type="button"
                              className="identity-relay-mru-remove"
                              aria-label={t('relay.removeRecentDir')}
                              title={t('relay.removeRecentDir')}
                              onClick={() => removeRelayLaunchDir(dir)}
                            >
                              ×
                            </button>
                          </span>
                        );
                      })}
                    </div>
                  )}
                </div>
              </div>

              <div className="identity-relay-form-row">
                <span className="identity-relay-form-label">{t('relay.toolchainLabel')}</span>
                <div className="identity-relay-form-body">
                  <div className="identity-relay-cli-actions">
                    <Button
                      variant="secondary"
                      size="small"
                      loading={cliWrappersBusy}
                      disabled={cliWrappersBusy}
                      onClick={() => void installCliWrappers()}
                    >
                      {t('relay.deployCliAndAgentBtn')}
                    </Button>
                    <Button
                      variant="secondary"
                      size="small"
                      onClick={() => void copyRelayCommand()}
                    >
                      {t('relay.copyRelayCmdBtn')}
                    </Button>
                    <Button
                      variant="secondary"
                      size="small"
                      onClick={() => void copySubagentTemplate()}
                    >
                      {t('relay.copySubagentTplBtn')}
                    </Button>
                  </div>
                  {cliWrappersFeedback && (
                    <p
                      className={`identity-relay-cli-feedback${cliWrappersFeedback.isError ? ' is-error' : ''}`}
                      role={cliWrappersFeedback.isError ? 'alert' : 'status'}
                    >
                      {cliWrappersFeedback.text}
                    </p>
                  )}
                </div>
              </div>
            </div>
          </section>
        </div>
      ) : null}
    </AppDialog>
  );
}
