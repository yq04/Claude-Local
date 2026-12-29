/**
 * [INPUT]: React 状态原语与调用方传入的 queryKey / fetcher(AbortSignal) / staleWhileRevalidate 选项。
 * [OUTPUT]: 纯视图投影 selectScopedQueryView 与通用 Hook useScopedQuery：严格按 queryKey 隔离数据、代次序号取消旧请求，错误态绝不回退展示或导出上一 queryKey 数据。
 * [POS]: 共享前端数据查询原语；为 request-logs.tsx 与 usage-statistics.tsx 等分析页提供零串查询基础。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useCallback, useEffect, useRef, useState} from 'react';

export interface ScopedQueryEntry<T> {
  key: string;
  value: T;
}

export interface ScopedQueryView<T> {
  data: T | null;
  dataKey: string | null;
  error: string | null;
  loading: boolean;
  refreshing: boolean;
  isTransitioning: boolean;
}

export interface UseScopedQueryOptions<T> {
  queryKey: string;
  enabled?: boolean;
  fetcher: (signal: AbortSignal) => Promise<T>;
  staleWhileRevalidate?: boolean;
}

export interface UseScopedQueryResult<T> extends ScopedQueryView<T> {
  reload: () => void;
}

/**
 * 纯投影函数：严格隔离不同 queryKey 的缓存结果。
 * 只要当前查询进入错误态，绝不回退展示旧 queryKey 数据，避免误导用户或错误导出。
 */
export function selectScopedQueryView<T>(
  entry: ScopedQueryEntry<T> | null,
  activeKey: string,
  error: string | null,
  loading: boolean,
  staleWhileRevalidate = false,
): ScopedQueryView<T> {
  if (entry && entry.key === activeKey) {
    if (error !== null) {
      return {
        data: null,
        dataKey: null,
        error,
        loading,
        refreshing: loading,
        isTransitioning: false,
      };
    }
    return {
      data: entry.value,
      dataKey: entry.key,
      error: null,
      loading,
      refreshing: loading,
      isTransitioning: false,
    };
  }

  if (error !== null) {
    return {
      data: null,
      dataKey: null,
      error,
      loading,
      refreshing: false,
      isTransitioning: false,
    };
  }

  if (entry && staleWhileRevalidate && loading) {
    return {
      data: entry.value,
      dataKey: entry.key,
      error: null,
      loading: true,
      refreshing: true,
      isTransitioning: true,
    };
  }

  return {
    data: null,
    dataKey: null,
    error: null,
    loading,
    refreshing: false,
    isTransitioning: Boolean(entry && loading),
  };
}

interface ScopedQueryState<T> {
  entry: ScopedQueryEntry<T> | null;
  errorKey: string | null;
  error: string | null;
  loading: boolean;
}

export function useScopedQuery<T>(options: UseScopedQueryOptions<T>): UseScopedQueryResult<T> {
  const {queryKey, enabled = true, fetcher, staleWhileRevalidate = false} = options;
  const fetcherRef = useRef(fetcher);
  fetcherRef.current = fetcher;

  const seqRef = useRef(0);
  const controllerRef = useRef<AbortController | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [state, setState] = useState<ScopedQueryState<T>>({
    entry: null,
    errorKey: null,
    error: null,
    loading: enabled,
  });

  const reload = useCallback(() => {
    setReloadTick(prev => prev + 1);
  }, []);

  useEffect(() => {
    if (!enabled) {
      seqRef.current += 1;
      controllerRef.current?.abort();
      controllerRef.current = null;
      setState(prev => ({
        entry: prev.entry,
        errorKey: null,
        error: null,
        loading: false,
      }));
      return;
    }

    const seq = seqRef.current + 1;
    seqRef.current = seq;
    controllerRef.current?.abort();
    const controller = new AbortController();
    controllerRef.current = controller;

    setState(prev => ({
      entry: prev.entry,
      errorKey: null,
      error: null,
      loading: true,
    }));

    void fetcherRef.current(controller.signal).then(
      value => {
        if (seq !== seqRef.current || controller.signal.aborted) return;
        setState({
          entry: {key: queryKey, value},
          errorKey: null,
          error: null,
          loading: false,
        });
      },
      err => {
        if (seq !== seqRef.current || controller.signal.aborted) return;
        const message = err instanceof Error ? err.message : String(err);
        setState(prev => ({
          entry: prev.entry?.key === queryKey ? null : prev.entry,
          errorKey: queryKey,
          error: message,
          loading: false,
        }));
      },
    );

    return () => {
      seqRef.current += 1;
      controller.abort();
      if (controllerRef.current === controller) {
        controllerRef.current = null;
      }
    };
  }, [queryKey, enabled, reloadTick]);

  const activeError = state.errorKey === queryKey ? state.error : null;
  const view = selectScopedQueryView(
    state.entry,
    queryKey,
    activeError,
    enabled ? state.loading : false,
    staleWhileRevalidate,
  );

  return {
    ...view,
    reload,
  };
}
