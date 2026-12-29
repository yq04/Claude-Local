/**
 * [INPUT]: 轮询回调、聚焦/失焦间隔配置与文档可见性/窗口焦点事件。
 * [OUTPUT]: 共享可见性轮询控制器 createVisiblePollController、纯间隔解析 resolvePollIntervalMs 与 React Hook useVisiblePoll：合并 visibilitychange + focus 150ms 防抖、聚焦/失焦/隐藏三态频率、隐藏态零定时器并在卸载时严格清理。
 * [POS]: 共享前端轮询原语；替代 identities.tsx / risk-verification.tsx / use-browser-runtime.ts 等重复手写定时与唤醒防抖逻辑。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useEffect, useRef} from 'react';

export const DEFAULT_WAKE_COALESCE_MS = 150;

export interface VisiblePollScheduleOptions {
  enabled?: boolean;
  focusedMs: number | null;
  unfocusedMs?: number | null;
  wakeCoalesceMs?: number;
  immediate?: boolean;
}

export interface VisiblePollEnvironment {
  isVisible: () => boolean;
  isFocused: () => boolean;
  setTimeout: (fn: () => void, ms: number) => ReturnType<typeof globalThis.setTimeout>;
  clearTimeout: (id: ReturnType<typeof globalThis.setTimeout>) => void;
  setInterval: (fn: () => void, ms: number) => ReturnType<typeof globalThis.setInterval>;
  clearInterval: (id: ReturnType<typeof globalThis.setInterval>) => void;
  subscribeVisibility: (handler: () => void) => () => void;
  subscribeFocus: (handler: () => void) => () => void;
  subscribeBlur: (handler: () => void) => () => void;
}

/** 按可见性与焦点三态解析当前轮询间隔；隐藏态一律返回 null（零定时器）。 */
export function resolvePollIntervalMs(
  visible: boolean,
  focused: boolean,
  focusedMs: number | null,
  unfocusedMs: number | null = focusedMs,
): number | null {
  if (!visible) return null;
  const candidate = focused ? focusedMs : unfocusedMs;
  if (candidate === null || !Number.isFinite(candidate) || candidate <= 0) {
    return null;
  }
  return candidate;
}

export interface VisiblePollController {
  start: () => void;
  stop: () => void;
  refreshState: () => void;
}

/**
 * 与 React 解耦的可测试轮询控制器：
 * - visibilitychange + focus 成对触发时经 wakeCoalesceMs 合并为单次唤醒回调；
 * - 隐藏态立即停止周期定时器，避免后台空转；
 * - stop() 幂等清理全部定时器和事件监听。
 */
export function createVisiblePollController(
  onTick: (reason: 'initial' | 'interval' | 'wake') => void,
  options: VisiblePollScheduleOptions,
  env: VisiblePollEnvironment,
): VisiblePollController {
  const {
    enabled = true,
    focusedMs,
    unfocusedMs = focusedMs,
    wakeCoalesceMs = DEFAULT_WAKE_COALESCE_MS,
    immediate = false,
  } = options;

  let running = false;
  let pollTimer: ReturnType<typeof globalThis.setInterval> | null = null;
  let wakeTimer: ReturnType<typeof globalThis.setTimeout> | null = null;
  let activeIntervalMs: number | null = null;
  let wasVisible = env.isVisible();
  let wasFocused = env.isFocused();
  let unsubs: Array<() => void> = [];

  function clearPollTimer() {
    if (pollTimer !== null) {
      env.clearInterval(pollTimer);
      pollTimer = null;
    }
    activeIntervalMs = null;
  }

  function clearWakeTimer() {
    if (wakeTimer !== null) {
      env.clearTimeout(wakeTimer);
      wakeTimer = null;
    }
  }

  function syncInterval() {
    const visible = env.isVisible();
    const focused = env.isFocused();
    const nextMs = resolvePollIntervalMs(visible, focused, focusedMs, unfocusedMs);
    if (nextMs === activeIntervalMs && (nextMs === null || pollTimer !== null)) {
      return;
    }
    clearPollTimer();
    if (nextMs !== null) {
      activeIntervalMs = nextMs;
      pollTimer = env.setInterval(() => {
        if (!running || !env.isVisible()) return;
        onTick('interval');
      }, nextMs);
    }
  }

  function scheduleWakeTick() {
    if (!running || !env.isVisible()) return;
    if (wakeTimer !== null) {
      env.clearTimeout(wakeTimer);
    }
    wakeTimer = env.setTimeout(() => {
      wakeTimer = null;
      if (!running || !env.isVisible()) return;
      onTick('wake');
    }, Math.max(0, wakeCoalesceMs));
  }

  function handleStateChange(fromWakeEvent: boolean) {
    if (!running) return;
    const visible = env.isVisible();
    const focused = env.isFocused();
    const becameVisible = !wasVisible && visible;
    const becameFocused = !wasFocused && focused && visible;
    wasVisible = visible;
    wasFocused = focused;

    syncInterval();

    if (!visible) {
      clearWakeTimer();
      return;
    }
    if (fromWakeEvent && (becameVisible || becameFocused)) {
      scheduleWakeTick();
    }
  }

  function handleVisibility() {
    handleStateChange(true);
  }

  function handleFocus() {
    if (!running) return;
    const visible = env.isVisible();
    const focused = env.isFocused();
    const woke = visible && (!wasVisible || !wasFocused || focused);
    wasVisible = visible;
    wasFocused = focused;
    syncInterval();
    if (woke) {
      scheduleWakeTick();
    }
  }

  function handleBlur() {
    handleStateChange(false);
  }

  function start() {
    if (running || !enabled) return;
    running = true;
    wasVisible = env.isVisible();
    wasFocused = env.isFocused();

    unsubs = [
      env.subscribeVisibility(handleVisibility),
      env.subscribeFocus(handleFocus),
      env.subscribeBlur(handleBlur),
    ];

    if (immediate && wasVisible) {
      onTick('initial');
    }
    syncInterval();
  }

  function stop() {
    if (!running && pollTimer === null && wakeTimer === null && unsubs.length === 0) {
      return;
    }
    running = false;
    clearPollTimer();
    clearWakeTimer();
    for (const unsub of unsubs) {
      unsub();
    }
    unsubs = [];
  }

  return {
    start,
    stop,
    refreshState: () => handleStateChange(false),
  };
}

function createBrowserPollEnvironment(): VisiblePollEnvironment {
  return {
    isVisible: () => (typeof document === 'undefined' ? true : document.visibilityState !== 'hidden'),
    isFocused: () => (typeof document === 'undefined' ? true : document.hasFocus()),
    setTimeout: (fn, ms) => globalThis.setTimeout(fn, ms),
    clearTimeout: id => globalThis.clearTimeout(id),
    setInterval: (fn, ms) => globalThis.setInterval(fn, ms),
    clearInterval: id => globalThis.clearInterval(id),
    subscribeVisibility: handler => {
      if (typeof document === 'undefined') return () => {};
      document.addEventListener('visibilitychange', handler);
      return () => document.removeEventListener('visibilitychange', handler);
    },
    subscribeFocus: handler => {
      if (typeof window === 'undefined') return () => {};
      window.addEventListener('focus', handler);
      return () => window.removeEventListener('focus', handler);
    },
    subscribeBlur: handler => {
      if (typeof window === 'undefined') return () => {};
      window.addEventListener('blur', handler);
      return () => window.removeEventListener('blur', handler);
    },
  };
}

export function useVisiblePoll(
  onTick: (reason: 'initial' | 'interval' | 'wake') => void,
  options: VisiblePollScheduleOptions,
): void {
  const {
    enabled = true,
    focusedMs,
    unfocusedMs = focusedMs,
    wakeCoalesceMs = DEFAULT_WAKE_COALESCE_MS,
    immediate = false,
  } = options;
  const onTickRef = useRef(onTick);
  onTickRef.current = onTick;

  useEffect(() => {
    if (!enabled) return;
    const controller = createVisiblePollController(
      reason => onTickRef.current(reason),
      {enabled, focusedMs, unfocusedMs, wakeCoalesceMs, immediate},
      createBrowserPollEnvironment(),
    );
    controller.start();
    return () => {
      controller.stop();
    };
  }, [enabled, focusedMs, unfocusedMs, wakeCoalesceMs, immediate]);
}
