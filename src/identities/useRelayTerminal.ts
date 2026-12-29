/**
 * [INPUT]: 智能接力配置（autoContinueOnRelay）、接力弹窗打开态 ref、挂载态 ref、错误与反馈回调。
 * [OUTPUT]: useRelayTerminal Hook，统一管理接力终端启动（含 MRU 目录失效自动清除与回退重试）及后台 resume 命令复制反馈。
 * [POS]: identities.tsx 子模块；严守既有原生调用、错误键归一与计时器清理语义 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useEffect, useRef, useState, type MutableRefObject} from 'react';
import {invokeCommand} from '../ipc/client';
import {tNativeError, type TranslateFn} from '../i18n';
import {
  flushNativeSmartRelaySync,
  getRelayLaunchDirs,
  recordRelayLaunchDir,
  removeRelayLaunchDir,
  type SmartRelayConfig,
} from '../smart-relay-model';
import {
  copyTextWithClipboardFallback,
  normalizeNativeErrorKey,
  type QuotaFeedbackEntry,
} from './IdentityCardPrimitives';

export interface UseRelayTerminalOptions {
  smartRelay: SmartRelayConfig;
  relayPanelOpenRef: MutableRefObject<boolean>;
  mountedRef: MutableRefObject<boolean>;
  tRef: MutableRefObject<TranslateFn>;
  setQuotaFeedback: (entry: QuotaFeedbackEntry) => void;
}

export function useRelayTerminal(options: UseRelayTerminalOptions) {
  const {smartRelay, relayPanelOpenRef, mountedRef, tRef, setQuotaFeedback} = options;
  const [launchRelayBusy, setLaunchRelayBusy] = useState(false);
  const [launchCwdDraft, setLaunchCwdDraft] = useState('');
  const [copiedBgResume, setCopiedBgResume] = useState(false);
  const bgResumeCopyTimerRef = useRef<number | null>(null);

  useEffect(() => () => {
    if (bgResumeCopyTimerRef.current !== null) window.clearTimeout(bgResumeCopyTimerRef.current);
  }, []);

  async function copyBgResumeCommand(cmd: string): Promise<void> {
    if (bgResumeCopyTimerRef.current !== null) window.clearTimeout(bgResumeCopyTimerRef.current);
    const ok = await copyTextWithClipboardFallback(cmd);
    if (!mountedRef.current) return;
    setCopiedBgResume(ok);
    bgResumeCopyTimerRef.current = window.setTimeout(() => {
      if (mountedRef.current) setCopiedBgResume(false);
    }, 2000);
  }

  async function launchRelayTerminal(
    explicitCwd?: string,
    onRelayFeedback?: (fb: {text: string; isError?: boolean} | null) => void,
  ): Promise<void> {
    if (launchRelayBusy) return;
    setLaunchRelayBusy(true);
    if (relayPanelOpenRef.current) onRelayFeedback?.(null);
    const chosenCwd = (explicitCwd !== undefined ? explicitCwd : launchCwdDraft).trim();
    const chosenNorm = chosenCwd.replace(/\//g, '\\').toLowerCase();
    const isMruStaleCandidate = Boolean(
      chosenCwd &&
      getRelayLaunchDirs().some(dir => dir.replace(/\//g, '\\').toLowerCase() === chosenNorm),
    );
    let retriedWithFallback = false;
    try {
      await flushNativeSmartRelaySync();
      let res: {ok?: boolean; terminal?: string; cwd?: string | null};
      try {
        res = await invokeCommand<'identities_launch_relay_cli', {ok?: boolean; terminal?: string; cwd?: string | null}>('identities_launch_relay_cli', {
          cwd: chosenCwd || null,
          autoContinue: smartRelay.autoContinueOnRelay,
        });
      } catch (firstErr) {
        if (isMruStaleCandidate && normalizeNativeErrorKey(firstErr) === 'relay.error.invalidLaunchCwd') {
          removeRelayLaunchDir(chosenCwd);
          if (launchCwdDraft.trim().replace(/\//g, '\\').toLowerCase() === chosenNorm) {
            setLaunchCwdDraft('');
          }
          retriedWithFallback = true;
          res = await invokeCommand<'identities_launch_relay_cli', {ok?: boolean; terminal?: string; cwd?: string | null}>('identities_launch_relay_cli', {
            cwd: '',
            autoContinue: smartRelay.autoContinueOnRelay,
          });
        } else {
          throw firstErr;
        }
      }
      const savedDir =
        (res?.cwd && typeof res.cwd === 'string' ? res.cwd.trim() : '') ||
        (retriedWithFallback ? '' : chosenCwd);
      if (savedDir && !retriedWithFallback) {
        recordRelayLaunchDir(savedDir);
      }
      if (mountedRef.current) {
        if (relayPanelOpenRef.current && onRelayFeedback) {
          onRelayFeedback({text: tRef.current('relay.launchedTerminalOk')});
        } else {
          setQuotaFeedback('relay.launchedTerminalOk');
        }
      }
    } catch (err) {
      const errKey = normalizeNativeErrorKey(err);
      if (mountedRef.current) {
        if (relayPanelOpenRef.current && onRelayFeedback) {
          onRelayFeedback({text: tNativeError(errKey), isError: true});
        } else {
          setQuotaFeedback(errKey);
        }
      }
    } finally {
      if (mountedRef.current) setLaunchRelayBusy(false);
    }
  }

  return {
    launchRelayBusy,
    launchCwdDraft,
    setLaunchCwdDraft,
    copiedBgResume,
    copyBgResumeCommand,
    launchRelayTerminal,
  };
}
