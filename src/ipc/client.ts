/**
 * [INPUT]: @tauri-apps/api/{core,event,app,window} 与生成的 src/ipc/generated/bindings.ts（112 项命令契约）。
 * [OUTPUT]: 唯一生产级 Tauri IPC 网关 AppTransport（强类型 invokeCommand / listenEvent / getAppVersion / getCurrentAppWindow / IpcChannel / safeIgnoreIpc / isLiveTauri / hasTauriRuntime / isCustomTransportActive / setAppTransportForTest），100% 兼容 Playwright mockIPC 与本地只读预览门禁。
 * [POS]: 前端 IPC 唯一传输入口；全仓生产 src/ 仅允许本文件导入 @tauri-apps/api/*。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {getVersion as tauriGetVersion} from '@tauri-apps/api/app';
import {Channel as TauriChannel, invoke as tauriInvoke, type InvokeArgs} from '@tauri-apps/api/core';
import {listen as tauriListen, type Event, type UnlistenFn} from '@tauri-apps/api/event';
import {getCurrentWindow as tauriGetCurrentWindow} from '@tauri-apps/api/window';
import type {TauriCommandArgs, TauriCommandName} from './generated/bindings';

export type {TauriCommandArgs, TauriCommandName, UnlistenFn};
export {TauriChannel as IpcChannel};

export type IpcEvent<T = unknown> = Event<T>;

/**
 * 将 bindings.ts 中的 Record<string, unknown> 参数槽放宽至 object（含数组元素），
 * 同时严格保留命令名、参数键名、必填/可选语义与基础标量类型检查；
 * 并剔除 Tauri 运行时自动注入的 `webview` 字段（gen_ipc_bindings.py 后续 Wave 同步修复）。
 */
type NormalizeArgValue<V> =
  [Exclude<V, null | undefined>] extends [Record<string, unknown>]
    ? keyof Exclude<V, null | undefined> extends never
      ? V
      : Extract<V, null | undefined> | object
    : [Exclude<V, null | undefined>] extends [Array<Record<string, unknown>>]
      ? Extract<V, null | undefined> | readonly object[]
      : V;

export type ClientCommandArgs<C extends TauriCommandName> = Omit<
  {
    [K in keyof TauriCommandArgs[C]]: NormalizeArgValue<TauriCommandArgs[C][K]>;
  },
  'webview'
>;

export type ClientCommandArgsInput<C extends TauriCommandName> =
  keyof ClientCommandArgs<C> extends never
    ? [args?: Record<string, never>]
    : {} extends ClientCommandArgs<C>
      ? [args?: ClientCommandArgs<C>]
      : [args: ClientCommandArgs<C>];

export interface AppTransport {
  invoke<T = unknown>(command: string, args?: Record<string, unknown>): Promise<T>;
  listen<T = unknown>(event: string, handler: (event: IpcEvent<T>) => void): Promise<UnlistenFn>;
  isLiveTauri(): boolean;
  getVersion?(): Promise<string>;
}

export interface IgnoredIpcRecord {
  reason: string;
  message: string;
  timestampMs: number;
}

const MAX_IGNORED_IPC_RECORDS = 32;
const ignoredIpcRecords: IgnoredIpcRecord[] = [];
let ignoredIpcListener: ((record: IgnoredIpcRecord) => void) | null = null;

type TauriGlobalWindow = Window & {
  __TAURI_INTERNALS__?: {metadata?: unknown};
  __TAURI__?: unknown;
  localPreviewCommands?: unknown;
};

/** 判定当前是否运行于真实 Tauri 窗口且非本地只读预览夹具。 */
export function isLiveTauriWindow(): boolean {
  if (typeof window === 'undefined') return false;
  const win = window as TauriGlobalWindow;
  return Boolean(win.__TAURI_INTERNALS__?.metadata) && !('localPreviewCommands' in win);
}

/** 判定窗口是否存在 Tauri 运行时或 mockIPC 注入句柄。 */
export function hasTauriRuntime(): boolean {
  if (typeof window === 'undefined') return false;
  const win = window as TauriGlobalWindow;
  return ('__TAURI_INTERNALS__' in win && win.__TAURI_INTERNALS__ !== undefined) || '__TAURI__' in win;
}

export const tauriTransport: AppTransport = {
  invoke<T = unknown>(command: string, args?: Record<string, unknown>): Promise<T> {
    return tauriInvoke<T>(command, args as InvokeArgs | undefined);
  },
  listen<T = unknown>(event: string, handler: (event: IpcEvent<T>) => void): Promise<UnlistenFn> {
    return tauriListen<T>(event, handler);
  },
  isLiveTauri: isLiveTauriWindow,
  getVersion(): Promise<string> {
    return tauriGetVersion();
  },
};

let activeTransport: AppTransport = tauriTransport;

export function getAppTransport(): AppTransport {
  return activeTransport;
}

export function isCustomTransportActive(): boolean {
  return activeTransport !== tauriTransport;
}

/** 仅供单元测试或隔离预览注入替代传输层；传入 null 恢复默认 tauriTransport。 */
export function setAppTransportForTest(transport: AppTransport | null): void {
  activeTransport = transport ?? tauriTransport;
}

export function isLiveTauri(): boolean {
  return activeTransport.isLiveTauri();
}

/** 强类型 IPC 调用：在编译期校验 command 名称与参数字段。 */
export function invokeCommand<C extends TauriCommandName, R = unknown>(
  command: C,
  ...args: ClientCommandArgsInput<C>
): Promise<R> {
  return activeTransport.invoke<R>(command, args[0] as Record<string, unknown> | undefined);
}

export function listenEvent<T = unknown>(
  event: string,
  handler: (event: IpcEvent<T>) => void,
): Promise<UnlistenFn> {
  return activeTransport.listen<T>(event, handler);
}

export function getAppVersion(): Promise<string> {
  if (typeof activeTransport.getVersion === 'function') {
    return activeTransport.getVersion();
  }
  return Promise.resolve('');
}

export function getCurrentAppWindow() {
  return tauriGetCurrentWindow();
}

export function setIgnoredIpcListener(listener: ((record: IgnoredIpcRecord) => void) | null): void {
  ignoredIpcListener = listener;
}

export function getIgnoredIpcRecords(): readonly IgnoredIpcRecord[] {
  return ignoredIpcRecords.slice();
}

export function clearIgnoredIpcRecords(): void {
  ignoredIpcRecords.length = 0;
}

function formatErrorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

/**
 * 显式容错包装，用于替代散落的静默 `.catch(() => null)`。
 * 异常仅记录静态原因标签与有界消息到内存环形缓冲区（最多 32 条），不直接输出控制台避免隐私泄露。
 */
export function safeIgnoreIpc<T>(
  promise: Promise<T>,
  reason: string,
  fallback: T,
): Promise<T> {
  return promise.catch(err => {
    const record: IgnoredIpcRecord = {
      reason,
      message: formatErrorMessage(err),
      timestampMs: Date.now(),
    };
    ignoredIpcRecords.push(record);
    if (ignoredIpcRecords.length > MAX_IGNORED_IPC_RECORDS) {
      ignoredIpcRecords.splice(0, ignoredIpcRecords.length - MAX_IGNORED_IPC_RECORDS);
    }
    if (ignoredIpcListener) {
      try {
        ignoredIpcListener(record);
      } catch {
        // 监听回调异常不得影响主流程回退。
      }
    }
    return fallback;
  });
}
