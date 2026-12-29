/**
 * [INPUT]: 原生 monitor_live_telemetry 零轮询本地遥测、monitor-window-state 原生事件、当前外观/壁纸/玻璃/字体/隐私偏好与 BroadcastChannel 跨窗同步消息。
 * [OUTPUT]: 无边框置顶多态「实时额度悬浮监控窗」（FloatingMonitorApp），支持隐藏态零轮询休眠、原生智能接力/子代理槽位/重置卡遥测与本地后备同步、置顶固定、位置锁定、鼠标穿透幽灵模式、边缘磁吸、键盘无障碍贴边胶囊及 Ultra/5h/7d 额度与时间步调刻度线；共享账本展示当前已确认账号的Token构成、10分钟均值速率、去重响应及最近实际模型。
 * [POS]: 独立桌面悬浮 HUD 视图（?window=monitor）；100% 本地只读遥测，零后台 OAuth 请求，零跨进程内存读取。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {useCallback, useEffect, useRef, useState} from 'react';
import {getCurrentAppWindow, invokeCommand, listenEvent, safeIgnoreIpc} from './ipc/client';
import {useI18n, setLocale, type Locale} from './i18n';
import {
  initializeAppearancePreferences,
  initializePrivacyPreference,
  maskDisplayName,
  maskEmailAddress,
  reloadPreferencesFromStorage,
  stepUiScale,
  usePreferences,
} from './settings-model';
import {
  evaluateQuota,
  evaluateWeeklyPace,
  formatCompactEta,
} from './identity-quota';
import {
  clampMonitorOpacityPct,
  computeMonitorBarFillPct,
  computeMonitorWindowBar,
  computeWindowTimePace,
  cycleMonitorOpacityPct,
  deriveMonitorActivityMode,
  formatCompactCount,
  formatMonitorCacheStats,
  formatTruthfulPercent,
  formatVelocityLabel,
  formatWindowPaceBadge,
  formatWindowResetLabel,
  monitorTokenComposition,
  MONITOR_BUS_CHANNEL,
  MONITOR_OPACITY_PRESETS,
  postMonitorBusMessage,
  readMonitorOpacityPct,
  readMonitorRelayStandbyHint,
  recommendedMonitorPollIntervalMs,
  writeMonitorOpacityPct,
  type MonitorBusMessage,
  type MonitorDockEdge,
  type MonitorLiveTelemetry,
  type MonitorRelayStandbyHint,
  type MonitorWindowState,
} from './floating-monitor-model';
import {
  initializeCustomWallpaper,
  reloadCustomWallpaperFromStorage,
  syncCustomWallpaperToDom,
} from './wallpaper-store';
import './floating-monitor.css';

type ExtendedMonitorLiveTelemetry = MonitorLiveTelemetry & {
  activeSlotCount?: number;
  manualResetsRemaining?: number;
  poolManualResetsRemaining?: number;
  awaitingResetCount?: number;
  relayEnabled?: boolean;
  relayStrategy?: string;
  nextRelayName?: string | null;
  nextRelayEmail?: string | null;
  nextRelayRemPct?: number | null;
  shouldRelayNow?: boolean;
  currentBanned?: boolean;
  bannedNames?: string[];
  current: MonitorLiveTelemetry['current'] & {
    manual_resets_remaining?: number;
    banned?: boolean;
  };
};

export function FloatingMonitorApp() {
  const {t, locale} = useI18n();
  const prefs = usePreferences();
  const [telemetry, setTelemetry] = useState<ExtendedMonitorLiveTelemetry | null>(null);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));
  const [windowOpen, setWindowOpen] = useState(false);
  const [alwaysOnTop, setAlwaysOnTop] = useState(true);
  const [compact, setCompact] = useState(false);
  const [locked, setLocked] = useState(false);
  const [clickThrough, setClickThrough] = useState(false);
  const [autoHide, setAutoHide] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [dockedEdge, setDockedEdge] = useState<MonitorDockEdge | null>(null);
  const [opacityPct, setOpacityPct] = useState<number>(readMonitorOpacityPct);
  const [opacityMenuOpen, setOpacityMenuOpen] = useState(false);
  const [relayHint, setRelayHint] = useState<MonitorRelayStandbyHint | null>(readMonitorRelayStandbyHint);
  const collapseTimerRef = useRef<number | null>(null);
  const edgeSnapTimerRef = useRef<number | null>(null);
  const telemetryPendingRef = useRef(false);
  const mountedRef = useRef(true);
  const windowOpenRef = useRef(windowOpen);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (edgeSnapTimerRef.current !== null) {
        window.clearTimeout(edgeSnapTimerRef.current);
        edgeSnapTimerRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    windowOpenRef.current = windowOpen;
  }, [windowOpen]);

  const applyWindowState = useCallback((w: MonitorWindowState) => {
    const nextOpen = Boolean(w.open);
    windowOpenRef.current = nextOpen;
    setWindowOpen(nextOpen);
    setAlwaysOnTop(w.alwaysOnTop);
    setCompact(w.compact);
    if (typeof w.locked === 'boolean') setLocked(w.locked);
    if (typeof w.clickThrough === 'boolean') setClickThrough(w.clickThrough);
    if (typeof w.autoHide === 'boolean') setAutoHide(w.autoHide);
    if (typeof w.collapsed === 'boolean') setCollapsed(w.collapsed);
    if (w.dockedEdge !== undefined) setDockedEdge(w.dockedEdge ?? null);
  }, []);

  const fetchTelemetry = useCallback(async () => {
    if (telemetryPendingRef.current) return;
    telemetryPendingRef.current = true;
    try {
      const snap = await invokeCommand<'monitor_live_telemetry', ExtendedMonitorLiveTelemetry>('monitor_live_telemetry');
      setTelemetry(snap);
      applyWindowState(snap.window);
      setNowSec(Math.floor(Date.now() / 1000));
    } catch {
      // Keep last known snapshot on transient local read contention
    } finally {
      telemetryPendingRef.current = false;
    }
  }, [applyWindowState]);

  useEffect(() => {
    syncCustomWallpaperToDom();
    void initializeAppearancePreferences();
    void initializeCustomWallpaper();
    void initializePrivacyPreference();
    void safeIgnoreIpc(
      invokeCommand<'ui_language_read', Locale | null>('ui_language_read'),
      'monitor.ui_language_read',
      null,
    ).then(next => {
      if (next) setLocale(next);
    });
    void fetchTelemetry();
  }, [fetchTelemetry]);

  const activityMode = deriveMonitorActivityMode(
    telemetry?.running ?? false,
    telemetry?.metrics?.latestTurnAtSec,
    nowSec,
  );
  const pollIntervalMs = recommendedMonitorPollIntervalMs(activityMode);

  useEffect(() => {
    if (!windowOpen) return;
    void fetchTelemetry();
    const id = window.setInterval(() => {
      void fetchTelemetry();
    }, pollIntervalMs);
    return () => window.clearInterval(id);
  }, [fetchTelemetry, pollIntervalMs, windowOpen]);

  useEffect(() => {
    if (!windowOpen) return;
    setNowSec(Math.floor(Date.now() / 1000));
    const clockId = window.setInterval(() => {
      setNowSec(Math.floor(Date.now() / 1000));
    }, 15_000);
    return () => window.clearInterval(clockId);
  }, [windowOpen]);

  useEffect(() => {
    let active = true;
    const unlistenPromise = listenEvent<MonitorWindowState>('monitor-window-state', event => {
      if (!active || !mountedRef.current) return;
      applyWindowState(event.payload);
      if (event.payload.open) {
        void fetchTelemetry();
      }
    });
    return () => {
      active = false;
      void unlistenPromise.then(unlisten => unlisten());
    };
  }, [applyWindowState, fetchTelemetry]);

  useEffect(() => {
    const onStorage = () => {
      reloadPreferencesFromStorage();
      reloadCustomWallpaperFromStorage();
      setOpacityPct(readMonitorOpacityPct());
      setRelayHint(readMonitorRelayStandbyHint());
    };
    window.addEventListener('storage', onStorage);
    let channel: BroadcastChannel | null = null;
    if (typeof BroadcastChannel !== 'undefined') {
      try {
        channel = new BroadcastChannel(MONITOR_BUS_CHANNEL);
        channel.onmessage = (event: MessageEvent<MonitorBusMessage>) => {
          const msg = event.data;
          if (!msg || typeof msg !== 'object') return;
          if (msg.type === 'language-updated') {
            setLocale(msg.language);
            return;
          }
          if (msg.type === 'appearance-updated' || msg.type === 'privacy-updated') {
            reloadPreferencesFromStorage();
            reloadCustomWallpaperFromStorage();
            return;
          }
          if (msg.type === 'window-state') {
            applyWindowState(msg.state);
            return;
          }
          if (msg.type === 'relay-standby-updated') {
            setRelayHint(msg.hint);
            return;
          }
          if (
            msg.type === 'quota-ledger-updated' ||
            msg.type === 'identity-switched' ||
            msg.type === 'telemetry-updated'
          ) {
            if (windowOpenRef.current) {
              void fetchTelemetry();
            }
          }
        };
      } catch {
        channel = null;
      }
    }
    return () => {
      window.removeEventListener('storage', onStorage);
      if (channel) channel.close();
    };
  }, [applyWindowState, fetchTelemetry]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target;
      const editableTarget =
        target instanceof HTMLElement &&
        (target.isContentEditable ||
          !!target.closest('[contenteditable="true"],input,textarea,select,[role="textbox"]'));
      if (event.key === 'Escape' && !event.isComposing) {
        event.preventDefault();
        if (opacityMenuOpen) {
          setOpacityMenuOpen(false);
        } else {
          void handleClose();
        }
        return;
      }
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.isComposing && !editableTarget) {
        if (event.key === '=' || event.key === '+' || event.code === 'NumpadAdd') {
          event.preventDefault();
          stepUiScale('in');
          return;
        }
        if (event.key === '-' || event.key === '_' || event.code === 'NumpadSubtract') {
          event.preventDefault();
          stepUiScale('out');
          return;
        }
        if (event.key === '0' || event.code === 'Numpad0') {
          event.preventDefault();
          stepUiScale('reset');
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [opacityMenuOpen]);

  useEffect(() => {
    return () => {
      if (collapseTimerRef.current !== null) {
        window.clearTimeout(collapseTimerRef.current);
      }
    };
  }, []);

  const handleTogglePin = async () => {
    const next = !alwaysOnTop;
    setAlwaysOnTop(next);
    try {
      const state = await invokeCommand<'monitor_window_set_always_on_top', MonitorWindowState>('monitor_window_set_always_on_top', {
        alwaysOnTop: next,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setAlwaysOnTop(!next);
    }
  };

  const handleToggleLock = async () => {
    const next = !locked;
    setLocked(next);
    try {
      const state = await invokeCommand<'monitor_window_set_locked', MonitorWindowState>('monitor_window_set_locked', {
        locked: next,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setLocked(!next);
    }
  };

  const handleToggleClickThrough = async () => {
    const next = !clickThrough;
    setClickThrough(next);
    try {
      const state = await invokeCommand<'monitor_window_set_click_through', MonitorWindowState>('monitor_window_set_click_through', {
        clickThrough: next,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setClickThrough(!next);
    }
  };

  const handleToggleAutoHide = async () => {
    const next = !autoHide;
    setAutoHide(next);
    try {
      const state = await invokeCommand<'monitor_window_set_auto_hide', MonitorWindowState>('monitor_window_set_auto_hide', {
        autoHide: next,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setAutoHide(!next);
    }
  };

  const handleSetCollapsed = async (nextCollapsed: boolean) => {
    if (collapseTimerRef.current !== null) {
      window.clearTimeout(collapseTimerRef.current);
      collapseTimerRef.current = null;
    }
    setCollapsed(nextCollapsed);
    if (nextCollapsed) setOpacityMenuOpen(false);
    try {
      const state = await invokeCommand<'monitor_window_set_collapsed', MonitorWindowState>('monitor_window_set_collapsed', {
        collapsed: nextCollapsed,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setCollapsed(!nextCollapsed);
    }
  };

  const handleToggleCompact = async () => {
    const next = !compact;
    setCompact(next);
    try {
      const state = await invokeCommand<'monitor_window_set_compact', MonitorWindowState>('monitor_window_set_compact', {
        compact: next,
      });
      applyWindowState(state);
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      setCompact(!next);
    }
  };

  const handleClose = async () => {
    try {
      const state = await invokeCommand<'monitor_window_set_open', MonitorWindowState>('monitor_window_set_open', {
        open: false,
      });
      postMonitorBusMessage({type: 'window-state', state});
    } catch {
      void getCurrentAppWindow().hide();
    }
  };

  const handleUpdateOpacity = (nextPct: number) => {
    const saved = writeMonitorOpacityPct(clampMonitorOpacityPct(nextPct));
    setOpacityPct(saved);
  };

  const handleDragMouseDown = (event: React.MouseEvent<HTMLDivElement>) => {
    if (locked || collapsed) return;
    if (event.button !== 0 || event.detail > 1) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest('button, input, [data-no-drag]')) return;
    setOpacityMenuOpen(false);
    const triggerEdgeSnap = () => {
      window.removeEventListener('mouseup', triggerEdgeSnap);
      window.removeEventListener('blur', triggerEdgeSnap);
      if (edgeSnapTimerRef.current !== null) {
        window.clearTimeout(edgeSnapTimerRef.current);
      }
      edgeSnapTimerRef.current = window.setTimeout(() => {
        edgeSnapTimerRef.current = null;
        if (!mountedRef.current) return;
        void safeIgnoreIpc(invokeCommand<'monitor_window_snap_edge', MonitorWindowState | null>('monitor_window_snap_edge'), 'monitor.snap_edge', null)
          .then(state => {
            if (!mountedRef.current || !state) return;
            applyWindowState(state);
            postMonitorBusMessage({type: 'window-state', state});
          });
      }, 90);
    };
    window.addEventListener('mouseup', triggerEdgeSnap, {once: true});
    window.addEventListener('blur', triggerEdgeSnap, {once: true});
    void invokeCommand('monitor_window_start_drag').catch(() => {
      void getCurrentAppWindow().startDragging();
    });
  };

  const handleShellMouseEnter = () => {
    if (collapseTimerRef.current !== null) {
      window.clearTimeout(collapseTimerRef.current);
      collapseTimerRef.current = null;
    }
    if (collapsed) {
      void handleSetCollapsed(false);
    }
  };

  const handleShellMouseLeave = () => {
    if (!collapsed && autoHide && !opacityMenuOpen && (dockedEdge === 'left' || dockedEdge === 'right')) {
      if (collapseTimerRef.current !== null) {
        window.clearTimeout(collapseTimerRef.current);
      }
      collapseTimerRef.current = window.setTimeout(() => {
        void handleSetCollapsed(true);
      }, 420);
    }
  };

  const handleBlockDoubleClick = (event: React.MouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
  };

  const current = telemetry?.current;
  const metrics = telemetry?.metrics;
  const hideAccount = prefs.privacyMask;
  const displayMode = prefs.quotaDisplay;

  const rawTitle =
    telemetry?.activeName ||
    current?.display_name ||
    current?.email ||
    t('monitor.noActiveAccount');
  const maskedTitle = current?.present
    ? current.email && rawTitle === current.email
      ? maskEmailAddress(rawTitle, hideAccount)
      : maskDisplayName(rawTitle, current.email, hideAccount)
    : t('monitor.noActiveAccount');
  const avatarInitial = (maskedTitle.trim().charAt(0) || 'C').toUpperCase();
  const maskedEmail =
    current?.present && current.email && rawTitle !== current.email
      ? maskEmailAddress(current.email, hideAccount)
      : null;

  const evaluated = evaluateQuota(current, nowSec);
  const bar5h = computeMonitorWindowBar(
    evaluated?.known5h ? evaluated.used5h : null,
  );
  const bar7d = computeMonitorWindowBar(
    evaluated?.known7d ? evaluated.used7d : null,
  );

  const no5hLimit = Boolean(evaluated?.no5hLimit);
  const pctValue5h = no5hLimit
    ? t('identityCard.unlimited')
    : bar5h.used === null
      ? '—'
      : displayMode === 'used'
        ? bar5h.usedLabel
        : bar5h.remainingLabel;

  const pctValue7d =
    bar7d.used === null
      ? '—'
      : displayMode === 'used'
        ? bar7d.usedLabel
        : bar7d.remainingLabel;

  const pctLabel5h = no5hLimit
    ? t('identityCard.unlimited')
    : bar5h.used === null
      ? '—'
      : displayMode === 'used'
        ? `${t('identityCard.used')} ${bar5h.usedLabel}`
        : `${t('identityCard.remaining')} ${bar5h.remainingLabel}`;

  const pctLabel7d =
    bar7d.used === null
      ? '—'
      : displayMode === 'used'
        ? `${t('identityCard.used')} ${bar7d.usedLabel}`
        : `${t('identityCard.remaining')} ${bar7d.remainingLabel}`;

  const reset5hCountdown =
    evaluated?.r5 && evaluated.r5 > nowSec
      ? formatCompactEta(evaluated.r5, nowSec)
      : '';
  const reset5hInferred = Boolean(
    evaluated?.inferred5h || current?.quota_5h_source === 'reset_inferred',
  );
  const reset5hLabel = formatWindowResetLabel(
    reset5hCountdown,
    reset5hInferred,
    '5h',
    locale,
  );

  const reset7dCountdown =
    evaluated?.r7 && evaluated.r7 > nowSec
      ? formatCompactEta(evaluated.r7, nowSec)
      : '';
  const reset7dInferred = Boolean(
    evaluated?.inferred7d || current?.quota_7d_source === 'reset_inferred',
  );
  const reset7dLabel = formatWindowResetLabel(
    reset7dCountdown,
    reset7dInferred,
    '7d',
    locale,
  );

  const weeklyPace =
    bar7d.used !== null && evaluated?.r7
      ? evaluateWeeklyPace(bar7d.used, evaluated.r7, nowSec)
      : null;

  const pace5h = computeWindowTimePace(evaluated?.r5, 5 * 3600, bar5h.used, nowSec);
  const pace7d = computeWindowTimePace(evaluated?.r7, 7 * 86400, bar7d.used, nowSec);
  const pace5hBadge = formatWindowPaceBadge(pace5h, locale);

  const formatPaceTooltip = (
    pace: ReturnType<typeof computeWindowTimePace>,
    bar: ReturnType<typeof computeMonitorWindowBar>,
  ) => {
    if (!pace.available || pace.elapsedPct === null) return '';
    if (pace.projectedEndPct !== null) {
      return t('monitor.paceTickTooltip', {
        elapsed: pace.elapsedPct,
        used: bar.usedLabel,
        projected: pace.projectedEndPct,
      });
    }
    return t('monitor.paceTickTooltipNoProj', {
      elapsed: pace.elapsedPct,
      used: bar.usedLabel,
    });
  };

  const usageAvailable = metrics?.available === true;
  const velocityText = formatVelocityLabel(usageAvailable ? metrics.tokensPerMin : undefined);
  const totalText = usageAvailable ? formatCompactCount(metrics.tokens5hTotal) : '—';
  const cacheStats = formatMonitorCacheStats(usageAvailable ? metrics : undefined);
  const sessionModelLabel = usageAvailable && metrics.latestModel
    ? metrics.latestModel
    : t(usageAvailable ? 'monitor.noModel' : 'monitor.accountUsageUnavailable');
  const composition = monitorTokenComposition(usageAvailable ? metrics : undefined);
  const partLabelKeys: Record<typeof composition[number]['kind'], 'monitor.inputShort' | 'monitor.outputShort' | 'monitor.cacheWriteShort' | 'monitor.cacheReadShort'> = {
    input: 'monitor.inputShort',
    output: 'monitor.outputShort',
    cacheWrite: 'monitor.cacheWriteShort',
    cacheRead: 'monitor.cacheReadShort',
  };
  const partLabel = (kind: typeof composition[number]['kind']) => t(partLabelKeys[kind]);
  const usageScopeTitle = t('monitor.localUsageScope');

  const activeSlotCount =
    typeof telemetry?.activeSlotCount === 'number' && telemetry.activeSlotCount > 0
      ? Math.floor(telemetry.activeSlotCount)
      : 0;
  const awaitingResetCount =
    typeof telemetry?.awaitingResetCount === 'number' && telemetry.awaitingResetCount > 0
      ? Math.floor(telemetry.awaitingResetCount)
      : 0;
  const rawResets =
    telemetry?.poolManualResetsRemaining ??
    telemetry?.manualResetsRemaining ??
    current?.manual_resets_remaining ??
    0;
  const effectiveResetCards =
    typeof rawResets === 'number' && Number.isFinite(rawResets) && rawResets > 0
      ? Math.floor(rawResets)
      : 0;

  const resolvedRelay = (() => {
    if (typeof telemetry?.relayEnabled === 'boolean') {
      const candName =
        typeof telemetry.nextRelayName === 'string' && telemetry.nextRelayName.trim()
          ? telemetry.nextRelayName.trim()
          : null;
      return {
        enabled: telemetry.relayEnabled,
        candidateName: candName,
        candidateEmail: telemetry.nextRelayEmail ?? null,
        effectiveRemPct:
          typeof telemetry.nextRelayRemPct === 'number' && Number.isFinite(telemetry.nextRelayRemPct)
            ? telemetry.nextRelayRemPct
            : null,
        shouldRelayNow: Boolean(telemetry.shouldRelayNow),
      };
    }
    if (relayHint?.enabled && relayHint.candidateName) {
      const normCand = relayHint.candidateName.trim().toLowerCase();
      const normActive = (telemetry?.activeName || '').trim().toLowerCase();
      const normDisp = (current?.display_name || '').trim().toLowerCase();
      const isHintBanned = Boolean(
        telemetry?.bannedNames?.some(name => name.trim().toLowerCase() === normCand),
      );
      if (normCand && !isHintBanned && normCand !== normActive && normCand !== normDisp) {
        return relayHint;
      }
    }
    return null;
  })();
  const showRelayStandby = Boolean(resolvedRelay?.enabled && resolvedRelay.candidateName);
  const maskedStandbyName =
    showRelayStandby && resolvedRelay?.candidateName
      ? maskDisplayName(resolvedRelay.candidateName, resolvedRelay.candidateEmail, hideAccount)
      : null;

  const shellStyle = {
    '--monitor-opacity': String(opacityPct / 100),
  } as React.CSSProperties;

  if (collapsed) {
    return (
      <div
        className={`monitor-hud-shell fm-viewport fm-shell is-collapsed${clickThrough ? ' is-click-through' : ''} dock-${dockedEdge || 'right'}`}
        style={shellStyle}
        onMouseEnter={handleShellMouseEnter}
        onClick={() => void handleSetCollapsed(false)}
        onKeyDown={e => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            void handleSetCollapsed(false);
          }
        }}
        onDoubleClick={handleBlockDoubleClick}
        role="button"
        tabIndex={0}
        aria-label={t('monitor.expandEdge')}
        title={t('monitor.expandEdge')}
      >
        <div className="monitor-collapsed-top">
          <span className="monitor-hud-brand-mark" aria-hidden="true">
            <svg viewBox="0 0 16 16" width="13" height="13" fill="none">
              <path
                d="M8 1.25v13.5M1.25 8h13.5M3.22 3.22l9.56 9.56M12.78 3.22L3.22 12.78"
                stroke="currentColor"
                strokeWidth="1.5"
                strokeLinecap="round"
              />
            </svg>
          </span>
          <span
            className={`monitor-hud-dot${activityMode === 'active' ? ' is-active' : ''}`}
            aria-hidden="true"
          />
        </div>
        <div className="monitor-collapsed-pills">
          <div className={`monitor-collapsed-pill tone-${bar5h.tone}`}>
            <small>5h</small>
            <strong>{pctValue5h}</strong>
          </div>
          <div className={`monitor-collapsed-pill tone-${bar7d.tone}`}>
            <small>7d</small>
            <strong>{pctValue7d}</strong>
          </div>
        </div>
        <span className="monitor-collapsed-chevron" aria-hidden="true">
          {dockedEdge === 'left' ? '›' : '‹'}
        </span>
      </div>
    );
  }

  return (
    <div
      className={`monitor-hud-shell fm-viewport fm-shell${locked ? ' is-locked' : ''}${clickThrough ? ' is-click-through' : ''}${dockedEdge ? ` dock-${dockedEdge}` : ''}`}
      data-compact={compact ? 'true' : 'false'}
      data-has-relay={!compact && showRelayStandby ? 'true' : undefined}
      style={shellStyle}
      onMouseEnter={handleShellMouseEnter}
      onMouseLeave={handleShellMouseLeave}
      onDoubleClick={handleBlockDoubleClick}
    >
      <header
        className="monitor-hud-header"
        onMouseDown={handleDragMouseDown}
        onDoubleClick={handleBlockDoubleClick}
      >
        <div className="monitor-hud-status">
          {!dockedEdge && (
            <span className="monitor-hud-brand-mark" aria-hidden="true">
              <svg viewBox="0 0 16 16" width="13" height="13" fill="none">
                <path
                  d="M8 1.25v13.5M1.25 8h13.5M3.22 3.22l9.56 9.56M12.78 3.22L3.22 12.78M5.42 1.76l5.16 12.48M1.76 10.58l12.48-5.16"
                  stroke="currentColor"
                  strokeWidth="1.45"
                  strokeLinecap="round"
                />
              </svg>
            </span>
          )}
          <span
            className={`monitor-hud-dot${activityMode === 'active' ? ' is-active' : ''}`}
            aria-hidden="true"
          />
          <span
            className="monitor-hud-status-text"
            title={
              activityMode === 'active'
                ? `${t('monitor.statusActive')}${telemetry?.clientLabel ? ` · ${telemetry.clientLabel}` : ''}`
                : t('monitor.statusIdle')
            }
          >
            {activityMode === 'active' ? t('monitor.statusActive') : t('monitor.statusIdle')}
          </span>
        </div>
        <div className="monitor-hud-controls fm-controls" data-no-drag>
          <button
            type="button"
            className={`monitor-hud-icon-btn${opacityMenuOpen || opacityPct < 94 ? ' is-active-mode' : ''}`}
            title={`${t('monitor.opacityLabel')} ${opacityPct}%`}
            aria-label={t('monitor.opacityLabel')}
            onClick={() => setOpacityMenuOpen(prev => !prev)}
            onContextMenu={e => {
              e.preventDefault();
              handleUpdateOpacity(cycleMonitorOpacityPct(opacityPct));
            }}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <circle cx="8" cy="8" r="5.4" stroke="currentColor" strokeWidth="1.35" />
              <path d="M8 2.6a5.4 5.4 0 0 1 0 10.8V2.6Z" fill="currentColor" opacity="0.65" />
            </svg>
          </button>
          <button
            type="button"
            className={`monitor-hud-icon-btn${autoHide ? ' is-active-mode' : ''}`}
            title={t(autoHide ? 'monitor.autoHideOn' : 'monitor.autoHideOff')}
            aria-label={t(autoHide ? 'monitor.autoHideOn' : 'monitor.autoHideOff')}
            onClick={() => void handleToggleAutoHide()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M13.25 2.75v10.5M3.25 8h7.25M7.75 5.25 10.5 8l-2.75 2.75"
                stroke="currentColor"
                strokeWidth="1.35"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <button
            type="button"
            className="monitor-hud-icon-btn"
            title={t('monitor.collapseToEdge')}
            aria-label={t('monitor.collapseToEdge')}
            onClick={() => void handleSetCollapsed(true)}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M5.5 3.75 9.75 8 5.5 12.25M12.25 3.5v9"
                stroke="currentColor"
                strokeWidth="1.35"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <button
            type="button"
            className={`monitor-hud-icon-btn${locked ? ' is-pinned' : ''}`}
            title={t(locked ? 'monitor.unlockPosition' : 'monitor.lockPosition')}
            aria-label={t(locked ? 'monitor.unlockPosition' : 'monitor.lockPosition')}
            onClick={() => void handleToggleLock()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <rect x="3.5" y="7.2" width="9" height="6.2" rx="1.6" stroke="currentColor" strokeWidth="1.35" />
              <path
                d={locked ? 'M5.5 7.2V5.3a2.5 2.5 0 0 1 5 0v1.9' : 'M5.5 7.2V5.1a2.5 2.5 0 0 1 4.6-1.3'}
                stroke="currentColor"
                strokeWidth="1.35"
                strokeLinecap="round"
              />
            </svg>
          </button>
          <button
            type="button"
            className={`monitor-hud-icon-btn fm-icon-btn${clickThrough ? ' is-active is-active-mode' : ''}`}
            title={t(clickThrough ? 'monitor.clickThroughOn' : 'monitor.clickThroughOff')}
            aria-label={t(clickThrough ? 'monitor.clickThroughOn' : 'monitor.clickThroughOff')}
            onClick={() => void handleToggleClickThrough()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M4.2 2.4 12.1 7.6 8.6 8.5 10.4 12.5 8.8 13.2 7 9.2 4.2 11.4V2.4Z"
                stroke="currentColor"
                strokeWidth="1.3"
                strokeLinejoin="round"
                strokeDasharray={clickThrough ? '1.8 1.4' : undefined}
              />
            </svg>
          </button>
          <button
            type="button"
            className={`monitor-hud-icon-btn${alwaysOnTop ? ' is-pinned' : ''}`}
            title={t(alwaysOnTop ? 'monitor.unpinTop' : 'monitor.pinTop')}
            aria-label={t(alwaysOnTop ? 'monitor.unpinTop' : 'monitor.pinTop')}
            onClick={() => void handleTogglePin()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M9.8 2.4 13.6 6.2 12.2 7.6 10.4 6.8 7.5 9.7 8.3 11.5 6.9 12.9 4.5 10.5 2.1 12.9M6.3 5.6 9.8 2.4"
                stroke="currentColor"
                strokeWidth="1.35"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <button
            type="button"
            className={`monitor-hud-icon-btn${compact ? ' is-active-mode' : ''}`}
            title={t(compact ? 'monitor.expandedMode' : 'monitor.compactMode')}
            aria-label={t(compact ? 'monitor.expandedMode' : 'monitor.compactMode')}
            onClick={() => void handleToggleCompact()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              {compact ? (
                <path
                  d="M2.5 4.25h11M2.5 8h11M2.5 11.75h11"
                  stroke="currentColor"
                  strokeWidth="1.4"
                  strokeLinecap="round"
                />
              ) : (
                <rect
                  x="2.5"
                  y="3.5"
                  width="11"
                  height="9"
                  rx="2"
                  stroke="currentColor"
                  strokeWidth="1.4"
                />
              )}
            </svg>
          </button>
          <button
            type="button"
            className="monitor-hud-icon-btn"
            title={t('monitor.refreshNow')}
            aria-label={t('monitor.refreshNow')}
            onClick={() => void fetchTelemetry()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M13.25 8A5.25 5.25 0 1 1 11.7 4.28M13.25 2.75v2.6h-2.6"
                stroke="currentColor"
                strokeWidth="1.4"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <button
            type="button"
            className="monitor-hud-icon-btn"
            title={t('monitor.closeWindow')}
            aria-label={t('monitor.closeWindow')}
            onClick={() => void handleClose()}
          >
            <svg viewBox="0 0 16 16" width="12" height="12" fill="none">
              <path
                d="M4 4l8 8M12 4l-8 8"
                stroke="currentColor"
                strokeWidth="1.45"
                strokeLinecap="round"
              />
            </svg>
          </button>
        </div>
      </header>

      {opacityMenuOpen && (
        <div className="monitor-opacity-popover" data-no-drag>
          <span className="monitor-opacity-title">{t('monitor.opacityLabel')}</span>
          <input
            type="range"
            min={50}
            max={100}
            step={2}
            value={opacityPct}
            onChange={e => handleUpdateOpacity(Number(e.currentTarget.value))}
            aria-label={t('monitor.opacityLabel')}
          />
          <div className="monitor-opacity-presets">
            {MONITOR_OPACITY_PRESETS.map(preset => (
              <button
                key={preset}
                type="button"
                className={Math.abs(opacityPct - preset) <= 2 ? 'is-selected' : ''}
                onClick={() => handleUpdateOpacity(preset)}
              >
                {preset}%
              </button>
            ))}
          </div>
        </div>
      )}

      <div
        className="monitor-hud-account-row"
        onMouseDown={handleDragMouseDown}
        onDoubleClick={handleBlockDoubleClick}
      >
        <div className="monitor-hud-account-ident">
          {current?.present && (
            <span className="monitor-hud-avatar" aria-hidden="true">
              {avatarInitial}
            </span>
          )}
          <span className="monitor-hud-account-name" title={maskedTitle}>
            {maskedTitle}
          </span>
          {current?.present && (
            <span className="monitor-hud-account-check" aria-hidden="true">
              ✓
            </span>
          )}
          {current?.plan && <span className="monitor-hud-badge">{current.plan}</span>}
          {(telemetry?.currentBanned || current?.banned) && (
            <span className="monitor-hud-micro-pill is-awaiting" data-monitor-current-banned>
              {t('identities.ban.badge')}
            </span>
          )}
        </div>
        <div className="monitor-hud-badges">
          {activeSlotCount > 0 && (
            <span
              className="monitor-hud-micro-pill is-slot"
              data-monitor-slot-count={activeSlotCount}
              title={t('relay.slotLiveCount', {count: activeSlotCount})}
            >
              ⚡{activeSlotCount}
            </span>
          )}
          {awaitingResetCount > 0 ? (
            <span
              className="monitor-hud-micro-pill is-awaiting"
              data-monitor-awaiting-reset={awaitingResetCount}
              title={t('relay.awaitingResetBadge')}
            >
              {t('monitor.awaitingResetShort', {count: awaitingResetCount})}
            </span>
          ) : effectiveResetCards > 0 ? (
            <span
              className="monitor-hud-micro-pill is-reset"
              data-monitor-reset-cards={effectiveResetCards}
              title={t('relay.resetCardBadge', {count: effectiveResetCards})}
            >
              ↻{effectiveResetCards}
            </span>
          ) : null}
          {maskedEmail ? (
            <span className="monitor-hud-account-email" title={maskedEmail}>
              {maskedEmail}
            </span>
          ) : telemetry?.routeProtected ? (
            <span className="monitor-hud-route-pill" title={t('monitor.routeProtectedHint')}>
              {t('monitor.routeProtected')}
            </span>
          ) : null}
        </div>
      </div>

      <section className="monitor-limit-windows" aria-label={t('monitor.title')}>
        <div className={`monitor-limit-window tone-${bar5h.tone}`}>
          <div className="monitor-limit-text">
            <span className="monitor-limit-label">5h</span>
            <span className="monitor-limit-pct">{pctLabel5h}</span>
          </div>
          <div className="monitor-hud-track fm-bar-track">
            <div
              className={`monitor-hud-fill tone-${bar5h.tone}`}
              style={{
                width: `${computeMonitorBarFillPct(bar5h, displayMode)}%`,
              }}
            />
            {pace5h.available && pace5h.elapsedPct !== null && (
              <span
                className={`monitor-hud-pace-tick fm-bar-pace-tick tone-${pace5h.tone}`}
                title={formatPaceTooltip(pace5h, bar5h)}
                style={{
                  left: `${pace5h.elapsedPct}%`,
                }}
              />
            )}
          </div>
          <div className="monitor-limit-reset">
            <span className="monitor-limit-reset-text" title={reset5hLabel}>
              {reset5hLabel}
            </span>
            {pace5hBadge && (
              <span
                className={`monitor-hud-burn-tag${pace5h.tone === 'ahead' ? ' is-ahead' : ''}`}
                title={formatPaceTooltip(pace5h, bar5h) || pace5hBadge}
              >
                {pace5hBadge}
              </span>
            )}
          </div>
        </div>

        <div className={`monitor-limit-window tone-${bar7d.tone}`}>
          <div className="monitor-limit-text">
            <span className="monitor-limit-label">7d</span>
            <span className="monitor-limit-pct">{pctLabel7d}</span>
          </div>
          <div className="monitor-hud-track fm-bar-track">
            <div
              className={`monitor-hud-fill tone-${bar7d.tone}`}
              style={{
                width: `${computeMonitorBarFillPct(bar7d, displayMode)}%`,
              }}
            />
            {pace7d.available && pace7d.elapsedPct !== null && (
              <span
                className={`monitor-hud-pace-tick fm-bar-pace-tick tone-${pace7d.tone}`}
                title={formatPaceTooltip(pace7d, bar7d)}
                style={{
                  left: `${pace7d.elapsedPct}%`,
                }}
              />
            )}
          </div>
          <div className="monitor-limit-reset">
            <span className="monitor-limit-reset-text" title={reset7dLabel}>
              {reset7dLabel}
            </span>
            {weeklyPace && !weeklyPace.suppressed && (
              <span className={`monitor-hud-burn-tag${weeklyPace.ahead ? ' is-ahead' : ''}`}>
                {weeklyPace.deltaUsedPct >= 0 ? `+${weeklyPace.deltaUsedPct}%` : `${weeklyPace.deltaUsedPct}%`}
              </span>
            )}
          </div>
        </div>
      </section>

      {!compact && showRelayStandby && maskedStandbyName && (
        <div
          className={`monitor-relay-standby-pill${resolvedRelay?.shouldRelayNow ? ' is-urgent' : ''}`}
          data-monitor-relay-standby
        >
          <span className="monitor-relay-standby-label">
            {t('monitor.nextRelay')}
          </span>
          <strong className="monitor-relay-standby-name">
            {maskedStandbyName}
          </strong>
          {resolvedRelay?.effectiveRemPct !== null && resolvedRelay?.effectiveRemPct !== undefined && (
            <span className="monitor-relay-standby-rem">
              {formatTruthfulPercent(resolvedRelay.effectiveRemPct)}
            </span>
          )}
        </div>
      )}

      {!compact ? (
        <div className="monitor-hud-detail-body">
          <div className="monitor-feathered-divider" aria-hidden="true" />
          <div className="monitor-session-strip">
            <div className="monitor-session-left">
              <span
                className={`monitor-session-glyph${activityMode === 'active' ? ' is-active' : ''}`}
                aria-hidden="true"
              >
                {activityMode === 'active' ? '✻' : '⊙'}
              </span>
              <span className="monitor-session-model" title={`${t('monitor.latestModel')}: ${sessionModelLabel}`}>
                {sessionModelLabel}
              </span>
            </div>
            <span className="monitor-session-cache" title={t('monitor.cacheHitTitle')}>
              {t('monitor.cacheHit')} <strong>{cacheStats.hitPctText}</strong>
              {cacheStats.reuseRatioText ? <em> · {cacheStats.reuseRatioText}</em> : null}
            </span>
          </div>

          <div className="monitor-token-composition" title={usageScopeTitle}>
            <div className="monitor-token-track" aria-hidden="true">
              {composition.map(part => (
                <span key={part.kind} className={`token-${part.kind}`} style={{width: `${part.share * 100}%`}} />
              ))}
            </div>
            <div className="monitor-token-legend">
              {composition.map(part => (
                <span key={part.kind} className="monitor-token-part" title={`${partLabel(part.kind)}: ${usageAvailable ? part.tokens.toLocaleString(locale === 'zh' ? 'zh-CN' : 'en-US') : '—'}`}>
                  <span className="monitor-token-part-label"><i className={`token-${part.kind}`} />{partLabel(part.kind)}</span>
                  <strong>{usageAvailable ? formatCompactCount(part.tokens) : '—'}</strong>
                </span>
              ))}
            </div>
          </div>

          <div className="monitor-usage-tiles" title={usageScopeTitle}>
            <div className="monitor-usage-tile">
              <span className="monitor-usage-label">{t('monitor.tokens5h')}</span>
              <span className="monitor-usage-value">{totalText}</span>
            </div>
            <div className="monitor-usage-tile">
              <span className="monitor-usage-label">{t('monitor.velocity')}</span>
              <span className="monitor-usage-value">{velocityText}</span>
            </div>
            <div className="monitor-usage-tile">
              <span className="monitor-usage-label">{t('monitor.responses5h')}</span>
              <span className="monitor-usage-value">{usageAvailable ? formatCompactCount(metrics.requests5h) : '—'}</span>
            </div>
          </div>
        </div>
      ) : (
        <div className="monitor-hud-compact-footer" title={usageScopeTitle}>
          <span
            className="monitor-compact-shield"
            title={
              maskedStandbyName
                ? `${sessionModelLabel} · ${t('monitor.compactNextRelay', {name: maskedStandbyName})}`
                : sessionModelLabel
            }
          >
            <span className={`monitor-session-glyph${activityMode === 'active' ? ' is-active' : ''}`}>
              {activityMode === 'active' ? '✻' : '⊙'}
            </span>{' '}
            {maskedStandbyName
              ? `${t('monitor.compactNextRelay', {name: maskedStandbyName})}${resolvedRelay?.effectiveRemPct != null ? ` ${formatTruthfulPercent(resolvedRelay.effectiveRemPct)}` : ''}`
              : sessionModelLabel}
          </span>
          <span className="monitor-compact-velocity">
            5h {totalText} · {velocityText}
          </span>
        </div>
      )}
    </div>
  );
}
