/**
 * [INPUT]: AppTransport IPC 网关（monitor_window_state / monitor_window_set_open / monitor_window_set_click_through / monitor-window-state）与 floating-monitor-model BroadcastChannel 总线。
 * [OUTPUT]: 共享 Hook useMonitorWindowState，统一管理额度悬浮窗 open/clickThrough 跨窗同步与一键开关/退出幽灵模式交互。
 * [POS]: 共享前端状态原语；收口 identities.tsx 与 settings.tsx 重复复制的悬浮窗订阅代码（Wave 1A 先在 settings.tsx 试点接入）。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useCallback, useEffect, useState} from 'react';
import {
  MONITOR_BUS_CHANNEL,
  postMonitorBusMessage,
  type MonitorBusMessage,
  type MonitorWindowState,
} from '../../floating-monitor-model';
import {
  hasTauriRuntime,
  invokeCommand,
  isCustomTransportActive,
  listenEvent,
  safeIgnoreIpc,
} from '../../ipc/client';

export interface UseMonitorWindowStateOptions {
  enabled?: boolean;
  onError?: (message: string) => void;
}

export interface UseMonitorWindowStateResult {
  open: boolean;
  clickThrough: boolean;
  toggle: () => Promise<void>;
}

export function useMonitorWindowState(
  options: UseMonitorWindowStateOptions = {},
): UseMonitorWindowStateResult {
  const {enabled = true, onError} = options;
  const [open, setOpen] = useState(false);
  const [clickThrough, setClickThrough] = useState(false);

  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let unlisten: (() => void) | null = null;
    const canQueryIpc = isCustomTransportActive() || hasTauriRuntime();

    const applyState = (st: MonitorWindowState | null | undefined) => {
      if (!active || !st || typeof st.open !== 'boolean') return;
      setOpen(Boolean(st.open));
      setClickThrough(Boolean(st.clickThrough));
    };

    if (canQueryIpc) {
      void safeIgnoreIpc(
        invokeCommand<'monitor_window_state', MonitorWindowState | null>('monitor_window_state'),
        'monitor_window_state.read',
        null,
      ).then(applyState);

      void safeIgnoreIpc(
        listenEvent<MonitorWindowState>('monitor-window-state', event => {
          applyState(event.payload);
        }),
        'monitor_window_state.listen',
        null,
      ).then(fn => {
        if (!fn) return;
        if (active) unlisten = fn;
        else fn();
      });
    }

    let channel: BroadcastChannel | null = null;
    if (typeof BroadcastChannel !== 'undefined') {
      try {
        channel = new BroadcastChannel(MONITOR_BUS_CHANNEL);
        channel.onmessage = (event: MessageEvent<MonitorBusMessage>) => {
          const msg = event.data;
          if (msg && typeof msg === 'object' && msg.type === 'window-state' && active) {
            applyState(msg.state);
          }
        };
      } catch {
        channel = null;
      }
    }

    return () => {
      active = false;
      if (unlisten) unlisten();
      if (channel) channel.close();
    };
  }, [enabled]);

  const toggle = useCallback(async () => {
    if (open && clickThrough) {
      setClickThrough(false);
      try {
        const state = await invokeCommand<'monitor_window_set_click_through', MonitorWindowState>(
          'monitor_window_set_click_through',
          {clickThrough: false},
        );
        setOpen(Boolean(state.open));
        setClickThrough(Boolean(state.clickThrough));
        postMonitorBusMessage({type: 'window-state', state});
      } catch (err) {
        setClickThrough(true);
        onError?.(String(err));
      }
      return;
    }

    const next = !open;
    setOpen(next);
    try {
      const state = await invokeCommand<'monitor_window_set_open', MonitorWindowState>(
        'monitor_window_set_open',
        {open: next},
      );
      setOpen(Boolean(state.open));
      setClickThrough(Boolean(state.clickThrough));
      postMonitorBusMessage({type: 'window-state', state});
    } catch (err) {
      setOpen(!next);
      onError?.(String(err));
    }
  }, [open, clickThrough, onError]);

  return {open, clickThrough, toggle};
}
