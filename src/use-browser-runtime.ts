/**
 * [INPUT]: Selected browser slot, visible-page lifecycle (document.hidden / focus) and read-only browser_runtime_read IPC.
 * [OUTPUT]: Runtime samples (3s focused, 15s when the desktop window is visible but unfocused, paused while hidden with one catch-up read on restore) with structural equality deduplication and no overlapping requests or late/old-slot updates.
 * [POS]: Shared desktop runtime hook; never refreshes identities, profile caches or OAuth usage.
 * [PROTOCOL]: Update this header and src/CLAUDE.md when changing polling or invalidation.
 */
import {useCallback, useEffect, useRef, useState} from 'react';
import {invokeCommand} from './ipc/client';
import {browserRuntimeStatus, type BrowserRuntime} from './browser-runtime';
import {canSyncNativeSmartRelay} from './smart-relay-model';

const FOCUSED_POLL_MS = 3000;
const UNFOCUSED_POLL_MS = 15000;
const WAKE_COALESCE_MS = 150;

export function useBrowserRuntime(selectedSlot: string | null | undefined, enabled = true) {
  const [sample, setSample] = useState<BrowserRuntime | null>(null);
  const inFlight = useRef(false), generation = useRef(0), queued = useRef(false);
  const refreshRef = useRef<() => void>(() => {});
  const refresh = useCallback(() => refreshRef.current(), []);
  const invalidate = useCallback(() => { generation.current++; setSample(null); }, []);

  useEffect(() => {
    let live = true;
    let timer: number | undefined;
    let wakeTimer: number | undefined;
    generation.current++;
    setSample(null);
    const visible = () => live && enabled && !!selectedSlot && !document.hidden && document.visibilityState !== 'hidden';
    const clearTimer = () => { window.clearTimeout(timer); timer = undefined; };
    const clearWakeTimer = () => { window.clearTimeout(wakeTimer); wakeTimer = undefined; };
    // Only the real desktop shell slows down when unfocused; fixtures and previews keep the fast cadence.
    const pollDelay = () => (canSyncNativeSmartRelay() && !document.hasFocus() ? UNFOCUSED_POLL_MS : FOCUSED_POLL_MS);
    const schedule = () => { clearTimer(); if (visible()) timer = window.setTimeout(poll, pollDelay()); };
    async function poll() {
      clearTimer();
      clearWakeTimer();
      if (!visible()) return;
      if (inFlight.current) { queued.current = true; return; }
      inFlight.current = true;
      queued.current = false;
      const version = generation.current;
      try {
        const next = await invokeCommand<'browser_runtime_read', BrowserRuntime>('browser_runtime_read');
        if (visible() && version === generation.current) {
          const matched = next?.slot === selectedSlot ? next : null;
          setSample(prev =>
            prev?.slot === matched?.slot &&
            prev?.running === matched?.running &&
            prev?.window_open === matched?.window_open
              ? prev
              : matched,
          );
        }
      } catch {
        if (visible() && version === generation.current) setSample(prev => (prev === null ? prev : null));
      } finally {
        inFlight.current = false;
        if (live && queued.current) { queued.current = false; refreshRef.current(); }
        else if (live) schedule();
      }
    }
    const trigger = () => { if (visible()) void poll(); };
    // Coalesce back-to-back visibilitychange + focus events into a single refresh without wiping valid samples on hide.
    const scheduleWake = () => {
      if (!visible()) return;
      clearTimer();
      clearWakeTimer();
      wakeTimer = window.setTimeout(trigger, WAKE_COALESCE_MS);
    };
    const visibility = () => {
      clearTimer();
      clearWakeTimer();
      if (visible()) scheduleWake();
    };
    refreshRef.current = trigger;
    window.addEventListener('focus', scheduleWake);
    document.addEventListener('visibilitychange', visibility);
    trigger();
    return () => {
      live = false;
      generation.current++;
      clearTimer();
      clearWakeTimer();
      refreshRef.current = () => {};
      window.removeEventListener('focus', scheduleWake);
      document.removeEventListener('visibilitychange', visibility);
    };
  }, [selectedSlot, enabled]);

  const runtime = enabled && sample?.slot === selectedSlot ? sample : null;
  return {runtime, status: browserRuntimeStatus(runtime, selectedSlot), refresh, invalidate};
}
