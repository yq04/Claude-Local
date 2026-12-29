/**
 * [INPUT]: src/ipc/client.ts 统一 IPC 传输层。
 * [OUTPUT]: 验证自定义 AppTransport 注入、invokeCommand / listenEvent / getAppVersion 路由、safeIgnoreIpc 有界环形缓冲区与回退值以及恢复默认 tauriTransport。
 * [POS]: 前端 IPC 传输基础设施单元测试。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {afterEach, describe, expect, test} from 'bun:test';
import {
  clearIgnoredIpcRecords,
  getAppVersion,
  getIgnoredIpcRecords,
  invokeCommand,
  isCustomTransportActive,
  isLiveTauri,
  listenEvent,
  safeIgnoreIpc,
  setAppTransportForTest,
  setIgnoredIpcListener,
  type AppTransport,
  type IgnoredIpcRecord,
} from './client';

afterEach(() => {
  setAppTransportForTest(null);
  setIgnoredIpcListener(null);
  clearIgnoredIpcRecords();
});

describe('AppTransport client', () => {
  test('routes invokeCommand, listenEvent, isLiveTauri and getAppVersion through injected transport', async () => {
    const calls: Array<{kind: string; name: string; args?: unknown}> = [];
    let unlistenCalls = 0;
    const mockTransport: AppTransport = {
      async invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
        calls.push({kind: 'invoke', name: command, args});
        return {ok: true, command} as T;
      },
      async listen<T>(event: string, handler: (evt: {event: string; id: number; payload: T}) => void) {
        calls.push({kind: 'listen', name: event});
        handler({event, id: 7, payload: {open: true} as T});
        return () => {
          unlistenCalls += 1;
        };
      },
      isLiveTauri: () => true,
      getVersion: async () => '0.4.20',
    };

    expect(isCustomTransportActive()).toBe(false);
    setAppTransportForTest(mockTransport);
    expect(isCustomTransportActive()).toBe(true);
    expect(isLiveTauri()).toBe(true);
    expect(await getAppVersion()).toBe('0.4.20');

    const res = await invokeCommand<'ui_language_write', {ok: boolean; command: string}>(
      'ui_language_write',
      {language: 'en'},
    );
    expect(res).toEqual({ok: true, command: 'ui_language_write'});

    // 编译期护栏：非法命令名或错拼参数键必须被 tsc 拦截
    const verifyCompileTime = () => {
      // @ts-expect-error unknown command name
      void invokeCommand('non_existent_command');
      // @ts-expect-error wrong argument key
      void invokeCommand('ui_language_write', {lang: 'en'});
    };
    expect(typeof verifyCompileTime).toBe('function');

    let received: unknown = null;
    const unlisten = await listenEvent('monitor-window-state', evt => {
      received = evt.payload;
    });
    expect(received).toEqual({open: true});
    unlisten();
    expect(unlistenCalls).toBe(1);
    expect(calls).toEqual([
      {kind: 'invoke', name: 'ui_language_write', args: {language: 'en'}},
      {kind: 'listen', name: 'monitor-window-state'},
    ]);
  });

  test('returns empty string when injected transport omits getVersion', async () => {
    setAppTransportForTest({
      invoke: async () => undefined as never,
      listen: async () => () => {},
      isLiveTauri: () => false,
    });
    expect(await getAppVersion()).toBe('');
  });

  test('safeIgnoreIpc returns fallback and keeps a bounded 32-entry ring buffer', async () => {
    const observed: IgnoredIpcRecord[] = [];
    setIgnoredIpcListener(record => observed.push(record));

    const okValue = await safeIgnoreIpc(Promise.resolve('fresh'), 'test.ok', 'fallback');
    expect(okValue).toBe('fresh');
    expect(getIgnoredIpcRecords()).toHaveLength(0);

    for (let i = 0; i < 40; i += 1) {
      const value = await safeIgnoreIpc(
        Promise.reject(new Error(`boom-${i}`)),
        `test.fail.${i}`,
        'fallback',
      );
      expect(value).toBe('fallback');
    }

    const records = getIgnoredIpcRecords();
    expect(records).toHaveLength(32);
    expect(records[0]?.reason).toBe('test.fail.8');
    expect(records[0]?.message).toBe('boom-8');
    expect(records[31]?.reason).toBe('test.fail.39');
    expect(observed).toHaveLength(40);
  });
});
