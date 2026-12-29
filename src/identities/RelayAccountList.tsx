/**
 * [INPUT]: 智能接力评估候选列表、身份快照、代理草稿与同步回调、privacyMask 隐私开关及共享 <SensitiveValue kind="proxy" />。
 * [OUTPUT]: <RelayAccountList /> 账号池管理分区（含一键按浏览器锁定代理、同出口集群警告、槽位代理展开编辑与双向对齐、重置卡徽章与冷却/防回切锁解除）。
 * [POS]: SmartRelayModal.tsx 子模块，保持全部既有 data-relay-* 属性与无障碍行为 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import type {Dispatch, MutableRefObject, SetStateAction} from 'react';
import {Checkbox} from 'cromma-ui';
import {useI18n, tNativeError} from '../i18n';
import type {IdentityState} from '../identity-model';
import {formatCompactEta} from '../identity-quota';
import {toCliHttpProxy} from '../risk-model';
import {maskDisplayName} from '../settings-model';
import {formatSensitiveText} from '../shared/components/SensitiveValue';
import {
  browserProxyToSlotHttpProxy,
  clearAccountCooldown,
  computeResetCardExpiryUrgency,
  formatCompactProxyEndpoint,
  formatTruthfulPercent,
  isSlotBrowserProxyAligned,
  normalizePlanSlug,
  resolveEffectiveSlotCliProxy,
  updateSmartRelayConfig,
  validateSlotHttpProxy,
  type HandoffSummary,
  type RelayCandidate,
  type RelayEvaluation,
  type SameExitClusterSummary,
  type SmartRelayConfig,
} from '../smart-relay-model';

export interface RelayAccountListProps {
  relayEval: RelayEvaluation;
  smartRelay: SmartRelayConfig;
  state: IdentityState | null;
  current: IdentityState['current'] | undefined;
  cliDefaultProxy: string | null | undefined;
  latestHandoff: HandoffSummary | null;
  sameExitCluster: SameExitClusterSummary | null;
  browserLockCandidatesCount: number;
  nowSec: number;
  privacyMask: boolean;
  quotaDisplay: 'used' | 'remaining';
  busy: boolean;
  batchBusy: boolean;
  loading: boolean;
  blocked: boolean;
  syncingAccountIds: Record<string, boolean>;
  slotProxyDrafts: Record<string, string>;
  slotProxyErrors: Record<string, string>;
  expandedProxyIds: Record<string, boolean>;
  browserProxySyncFeedback: Record<string, {text: string; isError?: boolean}>;
  syncingBrowserProxyIds: Record<string, boolean>;
  activeCliApplyFeedback: {text: string; isError?: boolean} | null;
  applyingActiveCliProxy: boolean;
  mountedRef: MutableRefObject<boolean>;
  slotProxyDraftsRef: MutableRefObject<Record<string, string>>;
  latestSlotProxiesRef: MutableRefObject<Record<string, string>>;
  focusedSlotProxyIdRef: MutableRefObject<string | null>;
  setSlotProxyDrafts: Dispatch<SetStateAction<Record<string, string>>>;
  setSlotProxyErrors: Dispatch<SetStateAction<Record<string, string>>>;
  setExpandedProxyIds: Dispatch<SetStateAction<Record<string, boolean>>>;
  setActiveCliApplyFeedback: Dispatch<SetStateAction<{text: string; isError?: boolean} | null>>;
  setCliWrappersFeedback: Dispatch<SetStateAction<{text: string; isError?: boolean} | null>>;
  lockProxiesFromBrowser: () => void;
  openRelayAccountUsage: (acc: RelayCandidate) => Promise<void>;
  onVerifyReset: (
    accountId: string | undefined,
    expectedIdentity: string | undefined,
    onFeedback: (fb: {text: string; isError?: boolean} | null) => void,
  ) => Promise<void>;
  flushPendingSlotProxies: () => void;
  commitSlotProxy: (accountId: string, rawVal: string) => void;
  applyActiveSlotProxyToCli: (accountId: string, draftValue: string) => Promise<void>;
  adoptBrowserSlotProxy: (accountId: string, browserHttpProxy: string) => void;
  syncSlotBrowserProxy: (accountId: string, draftValue: string) => Promise<void>;
  onCloseModal: () => void;
  onRequestBanAccount?: (id: string, name: string, email: string | null, reason: 'manual' | 'auth_failure') => void;
}

export function RelayAccountList(props: RelayAccountListProps) {
  const {
    relayEval,
    smartRelay,
    state,
    current,
    cliDefaultProxy,
    latestHandoff,
    sameExitCluster,
    browserLockCandidatesCount,
    nowSec,
    privacyMask,
    quotaDisplay,
    busy,
    batchBusy,
    loading,
    blocked,
    syncingAccountIds,
    slotProxyDrafts,
    slotProxyErrors,
    expandedProxyIds,
    browserProxySyncFeedback,
    syncingBrowserProxyIds,
    activeCliApplyFeedback,
    applyingActiveCliProxy,
    mountedRef,
    slotProxyDraftsRef,
    latestSlotProxiesRef,
    focusedSlotProxyIdRef,
    setSlotProxyDrafts,
    setSlotProxyErrors,
    setExpandedProxyIds,
    setActiveCliApplyFeedback,
    setCliWrappersFeedback,
    lockProxiesFromBrowser,
    openRelayAccountUsage,
    onVerifyReset,
    flushPendingSlotProxies,
    commitSlotProxy,
    applyActiveSlotProxyToCli,
    adoptBrowserSlotProxy,
    syncSlotBrowserProxy,
    onCloseModal,
    onRequestBanAccount,
  } = props;
  const {t} = useI18n();
  const maskedProxyText = t('identities.ban.proxyMasked');

  return (
    <section className="identity-relay-section" aria-label={t('relay.accountsLabel')}>
      <div className="identity-relay-section-head">
        <h3>{t('relay.accountsLabel')}</h3>
        <div className="identity-relay-preferred-controls">
          {browserLockCandidatesCount > 0 && (
            <button
              type="button"
              className="identity-relay-set-preferred identity-relay-lock-browser-btn"
              data-relay-lock-browser-proxies=""
              title={t('relay.lockBrowserProxiesHint', {count: browserLockCandidatesCount})}
              onClick={lockProxiesFromBrowser}
            >
              {t('relay.lockBrowserProxiesBtn', {count: browserLockCandidatesCount})}
            </button>
          )}
          <label className="identity-relay-return-preferred">
            <Checkbox
              label={t('settings.relayPreferredReturnLabel')}
              checked={smartRelay.returnToPreferred}
              onCheckedChange={v => updateSmartRelayConfig({returnToPreferred: v === true})}
            />
          </label>
          {smartRelay.returnToPreferred && (
            <div
              className="identity-wakeup-presets identity-relay-return-thresh"
              role="group"
              aria-label={t('relay.preferredReturnThresholdLabel')}
            >
              {([80, 85, 90] as const).map(pct => (
                <button
                  key={pct}
                  type="button"
                  data-relay-return-threshold={pct}
                  className={`wakeup-preset-chip${smartRelay.preferredReturnThresholdPct === pct ? ' active' : ''}`}
                  onClick={() => updateSmartRelayConfig({preferredReturnThresholdPct: pct})}
                >
                  ≤{pct}%
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      {sameExitCluster && (
        <div className="identity-unsaved-pool-hint identity-relay-cluster-hint" role="note" data-relay-exit-cluster-hint>
          <span>
            {sameExitCluster.clusterCount && sameExitCluster.clusterCount > 1 && sameExitCluster.clusters
              ? t('relay.sameExitMultiClusterHint', {
                  clusterCount: sameExitCluster.clusterCount,
                  count: sameExitCluster.count,
                  endpoint: privacyMask ? maskedProxyText : sameExitCluster.endpoint,
                  endpoints: sameExitCluster.clusters
                    .map(c => `${privacyMask ? maskedProxyText : c.endpoint} (${c.count})`)
                    .join(', '),
                })
              : t('relay.sameExitClusterHint', {
                  count: sameExitCluster.count,
                  endpoint: privacyMask ? maskedProxyText : sameExitCluster.endpoint,
                })}
          </span>
        </div>
      )}
      <div className="identity-relay-account-list">
        {[...relayEval.candidates]
          .sort((a, b) => a.listIndex - b.listIndex)
          .map(acc => {
            const isExcluded = !acc.isIncluded;
            const isPreferred = smartRelay.preferredAccountId === acc.id;
            const isRecommendedNext = !acc.isCurrent && relayEval.recommended?.id === acc.id;
            const used5h = acc.known5h && !acc.no5hLimit ? acc.used5h : 0;
            const used7d = acc.known7d ? acc.used7d : 0;
            const shown5hPct = quotaDisplay === 'used' ? acc.used5h : acc.rem5h;
            const shown7dPct = quotaDisplay === 'used' ? acc.used7d : acc.rem7d;
            const bar5hWidth = acc.no5hLimit ? 100 : acc.known5h ? Math.min(100, Math.max(4, shown5hPct)) : 0;
            const bar7dWidth = acc.known7d ? Math.min(100, Math.max(4, shown7dPct)) : 0;
            const fill5hClass = acc.no5hLimit
              ? ' is-unlimited'
              : used5h >= 95
                ? ' is-empty'
                : used5h >= 80
                  ? ' is-warn'
                  : '';
            const fill7dClass = used7d >= 95 ? ' is-empty' : used7d >= 80 ? ' is-warn' : '';
            const quotaPrefix = t(quotaDisplay === 'used' ? 'identityCard.used' : 'identityCard.remaining');
            const syncKey = acc.isCurrent ? 'current' : acc.id;
            const isSyncingAcc = Boolean(syncingAccountIds[syncKey]);
            const displayLabel = maskDisplayName(acc.name, acc.email, privacyMask);
            const accSlotSessions = state?.slot_sessions?.[acc.id] ?? [];
            const accSummary = acc.isCurrent ? current : state?.summaries?.[acc.id];
            const accIdentity = accSummary?.quota_identity;
            const isUnsavedCurrent = acc.id === 'current';
            const cliFallbackHttp = cliDefaultProxy ? toCliHttpProxy(cliDefaultProxy) : '';
            const summaryHttpProxy = accSummary?.proxy ? toCliHttpProxy(accSummary.proxy) : '';
            const inheritedCliHttp =
              cliDefaultProxy !== undefined ? cliFallbackHttp : summaryHttpProxy;
            const proxyPlaceholder = inheritedCliHttp || 'http://127.0.0.1:7899';
            const savedSlotProxy = isUnsavedCurrent ? '' : (smartRelay.slotProxies[acc.id] ?? '');
            const effectiveCliProxy = resolveEffectiveSlotCliProxy(
              acc.id,
              accSummary?.proxy,
              smartRelay.slotProxies,
              cliDefaultProxy,
            );
            const slotBrowserProxy =
              acc.id && !isUnsavedCurrent ? state?.slot_browser_proxies?.[acc.id] : undefined;
            const browserHttpProxy = slotBrowserProxy
              ? browserProxyToSlotHttpProxy(slotBrowserProxy.proxy)
              : '';
            const browserEndpointShort = formatCompactProxyEndpoint(browserHttpProxy);
            const hasBrowserProxyMismatch = Boolean(
              slotBrowserProxy && !isSlotBrowserProxyAligned(slotBrowserProxy.proxy, effectiveCliProxy),
            );
            const browserSyncFeedback = browserProxySyncFeedback[acc.id];
            const slotProxyDraft = isUnsavedCurrent ? '' : (slotProxyDrafts[acc.id] ?? savedSlotProxy);
            const slotProxyError = slotProxyErrors[acc.id];
            const draftValidation = validateSlotHttpProxy(slotProxyDraft);
            const explicitValidCliProxy = !isUnsavedCurrent && draftValidation.ok ? draftValidation.normalized : '';
            const explicitCliEndpointShort = formatCompactProxyEndpoint(explicitValidCliProxy);
            const draftEffectiveCliProxy = !isUnsavedCurrent && draftValidation.ok
              ? resolveEffectiveSlotCliProxy(
                  acc.id,
                  accSummary?.proxy,
                  draftValidation.normalized ? {[acc.id]: draftValidation.normalized} : {},
                  cliDefaultProxy,
                )
              : effectiveCliProxy;
            const hasDraftBrowserProxyMismatch = Boolean(
              slotBrowserProxy && !isSlotBrowserProxyAligned(slotBrowserProxy.proxy, draftEffectiveCliProxy),
            );
            const liveCurrentCliDiffers = Boolean(
              acc.isCurrent &&
                !isUnsavedCurrent &&
                !isSlotBrowserProxyAligned(current?.proxy, effectiveCliProxy),
            );
            const liveCurrentCliDraftDiffers = Boolean(
              acc.isCurrent &&
                !isUnsavedCurrent &&
                !isSlotBrowserProxyAligned(current?.proxy, draftEffectiveCliProxy),
            );
            const cliRunningForApply = Boolean(state?.running || state?.cli_running);
            const isProxyExpanded = !isUnsavedCurrent && Boolean(expandedProxyIds[acc.id] || slotProxyError);
            const customEndpointShort = savedSlotProxy
              ? formatCompactProxyEndpoint(savedSlotProxy)
              : '';
            const inheritedPort = inheritedCliHttp.match(/:(\d+)$/)?.[1] ?? '7899';
            const proxyPillLabel = savedSlotProxy
              ? t('relay.proxyCustomPill', {endpoint: privacyMask ? maskedProxyText : customEndpointShort})
              : inheritedCliHttp
                ? privacyMask
                  ? maskedProxyText
                  : t('relay.proxyInheritedPill', {port: inheritedPort})
                : cliDefaultProxy === null
                  ? t('relay.proxyDirectPill')
                  : t('relay.proxyDefaultPill');
            const resetTier = computeResetCardExpiryUrgency(
              acc.earliestResetGrantEndsAt,
              acc.manualResetsRemaining,
              nowSec,
            );
            const resetGrantEta =
              acc.earliestResetGrantEndsAt && acc.earliestResetGrantEndsAt > nowSec
                ? formatCompactEta(acc.earliestResetGrantEndsAt, nowSec)
                : '';
            const isNoReturnLocked =
              !acc.isCurrent &&
              !acc.inCooldown &&
              smartRelay.noReturnAccountId === acc.id &&
              smartRelay.noReturnUntilSec > nowSec;
            const isAuthQuarantined =
              !acc.isCurrent &&
              acc.id !== 'current' &&
              (acc.reasonKey === 'relay.reason.authExpired' ||
                (acc.inCooldown && latestHandoff?.handoffReason === 'auth_failure_quarantined'));
            return (
              <div
                className={`identity-relay-account-row${isExcluded ? ' is-excluded' : ''}${acc.isCurrent ? ' is-current' : ''}`}
                key={acc.id}
              >
                <div className="identity-relay-account-top">
                  <div className="identity-relay-account-left">
                    <Checkbox
                      label={displayLabel}
                      checked={!isExcluded}
                      onCheckedChange={checked => {
                        const nextExcluded = checked
                          ? smartRelay.excludedAccountIds.filter(id => id !== acc.id)
                          : [...smartRelay.excludedAccountIds, acc.id];
                        updateSmartRelayConfig({excludedAccountIds: nextExcluded});
                      }}
                    />
                    {acc.plan && (
                      <span className="identity-plan-pill" data-plan-tier={normalizePlanSlug(acc.plan)}>
                        {acc.plan}
                      </span>
                    )}
                    {acc.isCurrent && <span className="identity-relay-current-badge">{t('relay.currentBadge')}</span>}
                    {isRecommendedNext && (
                      <span className="identity-relay-recommended-pill">{t('relay.recommendedBadge')}</span>
                    )}
                    {accSlotSessions.length > 0 && (
                      <span
                        className="identity-relay-slot-pill"
                        title={accSlotSessions
                          .map(s => `${s.entrypoint}${s.workspace ? ` · ${s.workspace}` : ''} (PID ${s.pid})`)
                          .join('\n')}
                      >
                        <i className="slot-live-dot" aria-hidden="true" />
                        {accSlotSessions.length > 1
                          ? t('relay.slotLiveCount', {count: accSlotSessions.length})
                          : t('relay.slotLiveBadge')}
                      </span>
                    )}
                  </div>
                  <div className="identity-relay-account-right">
                    {acc.awaitingManualReset && (
                      <>
                        <button
                          type="button"
                          className="identity-relay-quick-reset-btn"
                          disabled={busy || batchBusy || loading || !!state?.recovery || !accIdentity}
                          onClick={() => void openRelayAccountUsage(acc)}
                        >
                          {t('relay.goResetBtn')}
                        </button>
                        <button
                          type="button"
                          className="identity-relay-verify-reset-btn"
                          data-relay-verify-reset={acc.id}
                          disabled={busy || batchBusy || loading || !!state?.recovery || !state?.browser.enabled || !accIdentity || isSyncingAcc}
                          onClick={() =>
                            void onVerifyReset(
                              acc.isCurrent ? undefined : acc.id,
                              accIdentity || undefined,
                              fb => {
                                if (mountedRef.current) setCliWrappersFeedback(fb);
                              },
                            )
                          }
                        >
                          {t('relay.verifyResetBtn')}
                        </button>
                      </>
                    )}
                    {acc.inCooldown && (
                      <button
                        type="button"
                        className="identity-relay-set-preferred"
                        onClick={() => clearAccountCooldown(acc.id, true)}
                      >
                        {t('relay.clearCooldown')}
                      </button>
                    )}
                    {isNoReturnLocked && (
                      <button
                        type="button"
                        className="identity-relay-set-preferred"
                        data-relay-clear-noreturn={acc.id}
                        onClick={() => clearAccountCooldown(acc.id, true)}
                      >
                        {t('relay.clearNoReturn')}
                      </button>
                    )}
                    {isAuthQuarantined && onRequestBanAccount && (
                      <button
                        type="button"
                        className="identity-relay-set-preferred identity-relay-ban-btn"
                        data-relay-ban-account={acc.id}
                        disabled={blocked}
                        onClick={() => {
                          flushPendingSlotProxies();
                          onCloseModal();
                          onRequestBanAccount(acc.id, acc.name, acc.email ?? null, 'auth_failure');
                        }}
                      >
                        {t('identities.ban.moveShortBtn')}
                      </button>
                    )}
                    <button
                      type="button"
                      className={`identity-relay-proxy-pill${savedSlotProxy ? ' is-custom' : ''}${slotProxyError ? ' is-invalid' : ''}${hasBrowserProxyMismatch || liveCurrentCliDiffers ? ' is-mismatch' : ''}`}
                      data-relay-proxy-toggle={acc.id}
                      data-relay-proxy-mismatch={hasBrowserProxyMismatch || liveCurrentCliDiffers ? 'true' : undefined}
                      disabled={isUnsavedCurrent}
                      title={
                        isUnsavedCurrent
                          ? t('relay.proxyUnsavedCurrentHint')
                          : privacyMask
                            ? `${t('relay.slotProxyLabel')}: ${maskedProxyText}`
                            : hasBrowserProxyMismatch && slotBrowserProxy
                              ? `${t('relay.slotProxyLabel')}: ${effectiveCliProxy || t('relay.browserSlotDirect')} · ${t('relay.browserSlotMismatchHint', {browserProxy: slotBrowserProxy.proxy || t('relay.browserSlotDirect')})}`
                              : `${t('relay.slotProxyLabel')}: ${savedSlotProxy || proxyPlaceholder}`
                      }
                      onClick={() => {
                        if (isUnsavedCurrent) return;
                        setExpandedProxyIds(prev => ({
                          ...prev,
                          [acc.id]: !isProxyExpanded,
                        }));
                      }}
                    >
                      {proxyPillLabel}
                      {(hasBrowserProxyMismatch || liveCurrentCliDiffers) && (
                        <span
                          className="identity-relay-proxy-warn-dot"
                          aria-label={t('relay.browserSlotMismatchBadge')}
                        >
                          !
                        </span>
                      )}
                    </button>
                    {isPreferred ? (
                      <button
                        type="button"
                        className="identity-relay-preferred-pill is-clickable"
                        title={t('relay.unsetPreferredTooltip')}
                        aria-label={t('relay.unsetPreferredTooltip')}
                        data-relay-unset-preferred={acc.id}
                        onClick={() => updateSmartRelayConfig({preferredAccountId: null})}
                      >
                        {t('relay.preferredBadge')}
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="identity-relay-set-preferred"
                        data-relay-set-preferred={acc.id}
                        onClick={() => updateSmartRelayConfig({preferredAccountId: acc.id})}
                      >
                        {t('relay.setPreferred')}
                      </button>
                    )}
                  </div>
                </div>
                <div className="identity-relay-account-bars">
                  <div className="identity-relay-bars-tracks">
                    <div className="identity-relay-mini-quota">
                      <span>{t('relay.window5hShort')}</span>
                      <div className="identity-relay-mini-track">
                        <div
                          className={`identity-relay-mini-fill${fill5hClass}`}
                          style={{width: `${bar5hWidth}%`}}
                        />
                      </div>
                      <strong>
                        {acc.no5hLimit
                          ? t('identityCard.unlimited')
                          : acc.known5h
                            ? `${quotaPrefix} ${formatTruthfulPercent(shown5hPct)}`
                            : '—'}
                      </strong>
                    </div>
                    <div className="identity-relay-account-bars-sep" />
                    <div className="identity-relay-mini-quota">
                      <span>{t('relay.window7dShort')}</span>
                      <div className="identity-relay-mini-track">
                        <div
                          className={`identity-relay-mini-fill${fill7dClass}`}
                          style={{width: `${bar7dWidth}%`}}
                        />
                      </div>
                      <strong>
                        {acc.known7d ? `${quotaPrefix} ${formatTruthfulPercent(shown7dPct)}` : '—'}
                      </strong>
                    </div>
                  </div>
                  {(acc.manualResetsRemaining > 0 ||
                    acc.awaitingManualReset ||
                    acc.inCooldown ||
                    isNoReturnLocked ||
                    (acc.known5h && !acc.no5hLimit && Math.abs(acc.pace5hDeltaPct) >= 10)) && (
                    <div className="identity-relay-bars-badges">
                      {acc.manualResetsRemaining > 0 && (
                        <span
                          className={`identity-relay-reset-pill${resetTier && resetTier !== 'normal' ? ` tier-${resetTier}` : ''}`}
                          data-reset-tier={resetTier || undefined}
                          title={resetGrantEta ? t('relay.resetCardExpiringTitle', {eta: resetGrantEta}) : undefined}
                        >
                          {t('relay.resetCardBadge', {count: acc.manualResetsRemaining})}
                          {resetTier && resetTier !== 'normal' && resetGrantEta ? ` · ${resetGrantEta}` : ''}
                        </span>
                      )}
                      {acc.awaitingManualReset && (
                        <span className="identity-relay-awaiting-pill">{t('relay.awaitingResetBadge')}</span>
                      )}
                      {acc.inCooldown && (
                        <span className="identity-relay-cooling-pill">{t('relay.coolingBadge')}</span>
                      )}
                      {isNoReturnLocked && (
                        <span className="identity-relay-cooling-pill" data-relay-noreturn-badge={acc.id}>
                          {t('relay.noReturnBadge')}
                        </span>
                      )}
                      {acc.known5h && !acc.no5hLimit && Math.abs(acc.pace5hDeltaPct) >= 10 && (
                        <span className={`identity-relay-pace-pill${acc.pace5hDeltaPct >= 10 ? ' is-ahead' : ' is-safe'}`}>
                          {t(acc.pace5hDeltaPct >= 10 ? 'relay.paceAheadBadge' : 'relay.paceSafeBadge', {
                            delta: Math.abs(Math.round(acc.pace5hDeltaPct)),
                          })}
                        </span>
                      )}
                    </div>
                  )}
                </div>
                {isProxyExpanded && (
                  <div className="identity-relay-account-proxy">
                    <label htmlFor={`relay-slot-proxy-${acc.id}`}>{t('relay.slotProxyLabel')}</label>
                    <input
                      id={`relay-slot-proxy-${acc.id}`}
                      type="text"
                      className={`identity-relay-proxy-input${slotProxyError ? ' is-invalid' : ''}`}
                      placeholder={privacyMask ? maskedProxyText : proxyPlaceholder}
                      value={slotProxyDraft}
                      aria-invalid={slotProxyError ? true : undefined}
                      onChange={e => {
                        const val = e.target.value;
                        slotProxyDraftsRef.current = {...slotProxyDraftsRef.current, [acc.id]: val};
                        setSlotProxyDrafts(prev => ({...prev, [acc.id]: val}));
                        if (acc.isCurrent) {
                          setActiveCliApplyFeedback(null);
                        }
                        const res = validateSlotHttpProxy(val);
                        if (res.ok) {
                          setSlotProxyErrors(prev => {
                            if (!(acc.id in prev)) return prev;
                            const next = {...prev};
                            delete next[acc.id];
                            return next;
                          });
                          if (!res.normalized && latestSlotProxiesRef.current[acc.id]) {
                            const nextSlotProxies = {...latestSlotProxiesRef.current};
                            delete nextSlotProxies[acc.id];
                            latestSlotProxiesRef.current = nextSlotProxies;
                            updateSmartRelayConfig({slotProxies: nextSlotProxies});
                          }
                        } else if (/^socks/i.test(val.trim()) || /[\u0000-\u001f\u007f]/.test(val)) {
                          setSlotProxyErrors(prev => ({
                            ...prev,
                            [acc.id]: res.errorKey || 'relay.proxy.invalidHttp',
                          }));
                        }
                      }}
                      onFocus={() => {
                        focusedSlotProxyIdRef.current = acc.id;
                      }}
                      onBlur={e => {
                        if (focusedSlotProxyIdRef.current === acc.id) {
                          focusedSlotProxyIdRef.current = null;
                        }
                        commitSlotProxy(acc.id, e.currentTarget.value);
                      }}
                      onKeyDown={e => {
                        if (e.key === 'Enter') {
                          e.preventDefault();
                          commitSlotProxy(acc.id, e.currentTarget.value);
                        }
                      }}
                    />
                    {!slotProxyError && (
                      <button
                        type="button"
                        className="identity-relay-set-preferred"
                        onClick={() => {
                          commitSlotProxy(acc.id, slotProxyDraft);
                          setExpandedProxyIds(prev => ({...prev, [acc.id]: false}));
                        }}
                      >
                        {t('relay.proxyHideBtn')}
                      </button>
                    )}
                    {slotProxyError && (
                      <span className="identity-relay-proxy-error" role="alert">
                        {tNativeError(slotProxyError)}
                      </span>
                    )}
                    {acc.isCurrent && !isUnsavedCurrent && (liveCurrentCliDraftDiffers || activeCliApplyFeedback) && (
                      <div className="identity-relay-browser-slot-row" data-relay-apply-active-cli-row={acc.id}>
                        <span className="identity-relay-browser-slot-label">
                          {t('relay.applyActiveCliLabel', {
                            proxy: formatSensitiveText({
                              kind: 'proxy',
                              value: current?.proxy,
                              mask: privacyMask,
                              maskedLabel: maskedProxyText,
                              emptyLabel: t('relay.browserSlotDirect'),
                            }),
                          })}
                        </span>
                        {liveCurrentCliDraftDiffers && (
                          <button
                            type="button"
                            className="identity-relay-set-preferred identity-relay-browser-sync-btn"
                            data-relay-apply-active-cli={acc.id}
                            disabled={
                              cliRunningForApply ||
                              applyingActiveCliProxy ||
                              Boolean(slotProxyError) ||
                              !draftValidation.ok
                            }
                            title={cliRunningForApply ? t('relay.applyActiveCliRunningHint') : undefined}
                            onClick={() => void applyActiveSlotProxyToCli(acc.id, slotProxyDraft)}
                          >
                            {applyingActiveCliProxy
                              ? t('relay.applyActiveCliApplyingBtn')
                              : draftEffectiveCliProxy
                                ? t('relay.applyActiveCliBtn', {
                                    endpoint: privacyMask
                                      ? maskedProxyText
                                      : (formatCompactProxyEndpoint(draftEffectiveCliProxy) || draftEffectiveCliProxy),
                                  })
                                : t('relay.applyActiveCliRestoreBtn')}
                          </button>
                        )}
                        {liveCurrentCliDraftDiffers && cliRunningForApply && (
                          <span className="identity-relay-browser-running-hint">
                            {t('relay.applyActiveCliRunningHint')}
                          </span>
                        )}
                        {activeCliApplyFeedback && (
                          <span
                            className={
                              activeCliApplyFeedback.isError
                                ? 'identity-relay-proxy-error'
                                : 'identity-relay-browser-synced-hint'
                            }
                            role={activeCliApplyFeedback.isError ? 'alert' : 'status'}
                          >
                            {activeCliApplyFeedback.text}
                          </span>
                        )}
                      </div>
                    )}
                    {slotBrowserProxy && (
                      <div className="identity-relay-browser-slot-row" data-relay-browser-slot={acc.id}>
                        <span className="identity-relay-browser-slot-label">
                          {t('relay.browserSlotLabel', {
                            proxy: formatSensitiveText({
                              kind: 'proxy',
                              value: slotBrowserProxy.proxy,
                              mask: privacyMask,
                              maskedLabel: maskedProxyText,
                              emptyLabel: t('relay.browserSlotDirect'),
                            }),
                          })}
                        </span>
                        {hasDraftBrowserProxyMismatch && browserHttpProxy && (
                          <button
                            type="button"
                            className="identity-relay-set-preferred identity-relay-browser-adopt-btn"
                            data-relay-adopt-browser-proxy={acc.id}
                            onClick={() => adoptBrowserSlotProxy(acc.id, browserHttpProxy)}
                          >
                            {t('relay.browserSlotAdoptBtn', {
                              endpoint: privacyMask ? maskedProxyText : (browserEndpointShort || browserHttpProxy),
                            })}
                          </button>
                        )}
                        {hasDraftBrowserProxyMismatch && (
                          <button
                            type="button"
                            className="identity-relay-set-preferred identity-relay-browser-sync-btn"
                            data-relay-sync-browser-proxy={acc.id}
                            disabled={
                              !explicitValidCliProxy ||
                              Boolean(slotProxyError) ||
                              !draftValidation.ok ||
                              slotBrowserProxy.running ||
                              Boolean(syncingBrowserProxyIds[acc.id])
                            }
                            title={
                              slotBrowserProxy.running
                                ? t('relay.browserSlotRunningHint')
                                : !explicitValidCliProxy
                                  ? t('relay.browserSlotSyncNeedsExplicitHint')
                                  : undefined
                            }
                            onClick={() => void syncSlotBrowserProxy(acc.id, slotProxyDraft)}
                          >
                            {syncingBrowserProxyIds[acc.id]
                              ? t('relay.browserSlotSyncingBtn')
                              : explicitCliEndpointShort
                                ? t('relay.browserSlotSyncWithPortBtn', {
                                    endpoint: privacyMask ? maskedProxyText : explicitCliEndpointShort,
                                  })
                                : t('relay.browserSlotSyncBtn')}
                          </button>
                        )}
                        {slotBrowserProxy.running && hasDraftBrowserProxyMismatch && (
                          <span className="identity-relay-browser-running-hint">
                            {t('relay.browserSlotRunningHint')}
                          </span>
                        )}
                        {browserSyncFeedback && (
                          <span
                            className={
                              browserSyncFeedback.isError
                                ? 'identity-relay-proxy-error'
                                : 'identity-relay-browser-synced-hint'
                            }
                            role={browserSyncFeedback.isError ? 'alert' : 'status'}
                          >
                            {browserSyncFeedback.text}
                          </span>
                        )}
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
      </div>
    </section>
  );
}
