/**
 * [INPUT]: src/shared/hooks/useScopedQuery.ts 的 selectScopedQueryView 纯投影。
 * [OUTPUT]: 验证同 key 命中、切 key 隔离、staleWhileRevalidate 仅限加载中、以及错误态绝不回退展示/导出旧 queryKey 数据。
 * [POS]: 共享查询隔离原语单元测试。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {describe, expect, test} from 'bun:test';
import {selectScopedQueryView} from './useScopedQuery';

describe('selectScopedQueryView', () => {
  test('returns data when entry matches activeKey and there is no error', () => {
    const view = selectScopedQueryView({key: 'k1', value: {rows: [1, 2]}}, 'k1', null, false);
    expect(view).toEqual({
      data: {rows: [1, 2]},
      dataKey: 'k1',
      error: null,
      loading: false,
      refreshing: false,
      isTransitioning: false,
    });
  });

  test('never leaks previous queryKey rows when staleWhileRevalidate is disabled', () => {
    const view = selectScopedQueryView({key: 'k1', value: {rows: [1, 2]}}, 'k2', null, true, false);
    expect(view).toEqual({
      data: null,
      dataKey: null,
      error: null,
      loading: true,
      refreshing: false,
      isTransitioning: true,
    });
  });

  test('allows stale data only during loading when staleWhileRevalidate is true', () => {
    const loadingView = selectScopedQueryView({key: 'k1', value: {rows: [1]}}, 'k2', null, true, true);
    expect(loadingView.data).toEqual({rows: [1]});
    expect(loadingView.dataKey).toBe('k1');
    expect(loadingView.isTransitioning).toBe(true);

    const idleMismatch = selectScopedQueryView({key: 'k1', value: {rows: [1]}}, 'k2', null, false, true);
    expect(idleMismatch.data).toBeNull();
    expect(idleMismatch.dataKey).toBeNull();
  });

  test('never falls back to previous queryKey data on error even if staleWhileRevalidate is true', () => {
    const errorMismatch = selectScopedQueryView({key: 'k1', value: {rows: [1]}}, 'k2', 'failed', false, true);
    expect(errorMismatch).toEqual({
      data: null,
      dataKey: null,
      error: 'failed',
      loading: false,
      refreshing: false,
      isTransitioning: false,
    });

    const errorSameKey = selectScopedQueryView({key: 'k1', value: {rows: [1]}}, 'k1', 'expired', false, true);
    expect(errorSameKey).toEqual({
      data: null,
      dataKey: null,
      error: 'expired',
      loading: false,
      refreshing: false,
      isTransitioning: false,
    });
  });
});
