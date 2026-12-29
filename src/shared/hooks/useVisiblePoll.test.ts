/**
 * [INPUT]: src/shared/hooks/useVisiblePoll.ts 的 resolvePollIntervalMs 与 createVisiblePollController。
 * [OUTPUT]: 验证三态轮询间隔、visibilitychange + focus 150ms 防抖合并、隐藏态零定时器以及 stop() 全量清理。
 * [POS]: 共享可见性轮询原语单元测试。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {describe, expect, test} from 'bun:test';
import {
  createVisiblePollController,
  resolvePollIntervalMs,
  type VisiblePollEnvironment,
} from './useVisiblePoll';

function createFakeEnv() {
  let visible = true;
  let focused = true;
  let now = 0;
  let nextId = 1;
  const timeouts = new Map<number, {due: number; fn: () => void}>();
  const intervals = new Map<number, {ms: number; next: number; fn: () => void}>();
  const visHandlers = new Set<() => void>();
  const focusHandlers = new Set<() => void>();
  const blurHandlers = new Set<() => void>();

  const env: VisiblePollEnvironment = {
    isVisible: () => visible,
    isFocused: () => focused,
    setTimeout: (fn, ms) => {
      const id = nextId++;
      timeouts.set(id, {due: now + ms, fn});
      return id as unknown as ReturnType<typeof globalThis.setTimeout>;
    },
    clearTimeout: id => {
      timeouts.delete(id as unknown as number);
    },
    setInterval: (fn, ms) => {
      const id = nextId++;
      intervals.set(id, {ms, next: now + ms, fn});
      return id as unknown as ReturnType<typeof globalThis.setInterval>;
    },
    clearInterval: id => {
      intervals.delete(id as unknown as number);
    },
    subscribeVisibility: handler => {
      visHandlers.add(handler);
      return () => visHandlers.delete(handler);
    },
    subscribeFocus: handler => {
      focusHandlers.add(handler);
      return () => focusHandlers.delete(handler);
    },
    subscribeBlur: handler => {
      blurHandlers.add(handler);
      return () => blurHandlers.delete(handler);
    },
  };

  return {
    env,
    activeTimeouts: () => timeouts.size,
    activeIntervals: () => intervals.size,
    listenerCount: () => visHandlers.size + focusHandlers.size + blurHandlers.size,
    setVisibility(next: boolean) {
      visible = next;
      for (const fn of visHandlers) fn();
    },
    setFocus(next: boolean) {
      focused = next;
      for (const fn of next ? focusHandlers : blurHandlers) fn();
    },
    advance(ms: number) {
      const target = now + ms;
      while (true) {
        let nextTime = target + 1;
        let kind: 'timeout' | 'interval' | null = null;
        let pickId = -1;
        for (const [id, t] of timeouts) {
          if (t.due <= target && t.due < nextTime) {
            nextTime = t.due;
            kind = 'timeout';
            pickId = id;
          }
        }
        for (const [id, iv] of intervals) {
          if (iv.next <= target && iv.next < nextTime) {
            nextTime = iv.next;
            kind = 'interval';
            pickId = id;
          }
        }
        if (kind === null) break;
        now = nextTime;
        if (kind === 'timeout') {
          const item = timeouts.get(pickId);
          timeouts.delete(pickId);
          item?.fn();
        } else {
          const item = intervals.get(pickId);
          if (item) {
            item.next = now + item.ms;
            item.fn();
          }
        }
      }
      now = target;
    },
  };
}

describe('useVisiblePoll controller', () => {
  test('resolvePollIntervalMs handles focused, unfocused and hidden states', () => {
    expect(resolvePollIntervalMs(true, true, 3000, 15000)).toBe(3000);
    expect(resolvePollIntervalMs(true, false, 3000, 15000)).toBe(15000);
    expect(resolvePollIntervalMs(false, true, 3000, 15000)).toBeNull();
    expect(resolvePollIntervalMs(true, true, 0, 15000)).toBeNull();
    expect(resolvePollIntervalMs(true, false, 3000, null)).toBeNull();
  });

  test('switches cadence across focus/blur/hidden and coalesces paired wake events into one tick', () => {
    const fake = createFakeEnv();
    const ticks: string[] = [];
    const controller = createVisiblePollController(
      reason => ticks.push(reason),
      {focusedMs: 1000, unfocusedMs: 5000, wakeCoalesceMs: 150, immediate: true},
      fake.env,
    );

    controller.start();
    expect(ticks).toEqual(['initial']);
    expect(fake.activeIntervals()).toBe(1);

    fake.advance(2500);
    expect(ticks).toEqual(['initial', 'interval', 'interval']);

    // 失焦降频为 5s
    fake.setFocus(false);
    fake.advance(4999);
    expect(ticks).toHaveLength(3);
    fake.advance(1);
    expect(ticks).toHaveLength(4);

    // 隐藏态完全停表
    fake.setVisibility(false);
    expect(fake.activeIntervals()).toBe(0);
    expect(fake.activeTimeouts()).toBe(0);
    fake.advance(30000);
    expect(ticks).toHaveLength(4);

    // 成对触发 visibilitychange + focus，只应合并产生 1 次 wake 回调
    fake.setVisibility(true);
    fake.advance(50);
    fake.setFocus(true);
    fake.advance(149);
    expect(ticks).toHaveLength(4);
    fake.advance(1);
    expect(ticks).toEqual(['initial', 'interval', 'interval', 'interval', 'wake']);

    controller.stop();
    expect(fake.activeIntervals()).toBe(0);
    expect(fake.activeTimeouts()).toBe(0);
    expect(fake.listenerCount()).toBe(0);
  });
});
