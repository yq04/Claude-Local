/**
 * [INPUT]: Cromma UI 表单、Pika 图标、原生电脑环境快照、经核验的设置命令、本地刷新事件、env-pages.css 与共享 YAML 文案。
 * [OUTPUT]: 顶部刷新工具栏、四栏美区基线对齐发丝遥测条、带基线参考摘要的分组标头与三行统一设置卡（时区/语言/定位均带状态标题行且下拉触发器自适应防截断，确认定位已关闭时省略冗余的关闭按钮）；保留执行记录与任务锁。
 * [POS]: 系统设置的交互边界；草稿与当前状态分离，不在页面加载时修改电脑；兼容未含 platform 的旧 macOS 快照。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {Button, Select} from 'cromma-ui';
import {ClockDefault as ClockIcon, Translate as TranslateIcon, MapPin as MapPinIcon, Refresh} from 'cromma-ui/pika';
import {useEffect, useRef, useState} from 'react';
import {useI18n, tNativeError} from './i18n';
import {invokeCommand} from './ipc/client';
import {CleanupActivity, useCleanupActivity} from './cleaner-activity';
import {usePageRefresh} from './app-events';
import './env-pages.css';

type SystemState = {
  platform?: string;
  timezone: string;
  timezones: string[];
  automatic_timezone: boolean | null;
  languages: string[];
  location_enabled: boolean | null;
  accessibility: boolean;
};
type SystemResult = {
  state: SystemState;
  message: string;
};
const languages: Record<string, string> = {
  'zh-Hans': '简体中文',
  'zh-Hant': '繁體中文',
  en: 'English',
  fr: 'Français',
  de: 'Deutsch',
  es: 'Español',
  it: 'Italiano',
  'pt-BR': 'Português (Brasil)',
  ja: '日本語',
  ko: '한국어',
  ru: 'Русский',
  ar: 'العربية',
};
function languageChoice(code: string) {
  return Object.keys(languages).find(key => code === key || code.startsWith(key + '-'));
}
export function SystemPanel({onBusy}: {onBusy?: (busy: boolean) => void}) {
  const {t} = useI18n();
  const [state, setState] = useState<SystemState | null>(null);
  const [zone, setZone] = useState('');
  const [language, setLanguage] = useState('en');
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState('');
  const busyRef = useRef(false);
  const live = useRef(true);
  const activity = useCleanupActivity();
  useEffect(() => {
    onBusy?.(busy !== null);
    return () => onBusy?.(false);
  }, [busy, onBusy]);
  async function refresh(initial = false) {
    const next = await invokeCommand<'system_read', SystemState>('system_read');
    if (!live.current) return;
    setState(next);
    if (initial) {
      setZone(next.timezone);
      setLanguage(languageChoice(next.languages[0] || 'en') || 'en');
    }
    return next;
  }
  usePageRefresh(() => {
    if (!busyRef.current)
      void refresh().catch(e => setError(String(e)));
  });
  useEffect(() => {
    live.current = true;
    void refresh(true).catch(e => {
      if (live.current) setError(String(e));
    });
    const onFocus = () => {
      if (!busyRef.current) void refresh().catch(e => setError(String(e)));
    };
    window.addEventListener('focus', onFocus);
    return () => {
      live.current = false;
      window.removeEventListener('focus', onFocus);
    };
  }, []);
  async function apply(kind: 'timezone' | 'language' | 'location') {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(kind);
    setError('');
    activity.start('system');
    activity.log(
      'system',
      'running',
      kind === 'timezone' ? `正在应用 ${zone}，请完成系统管理员授权。` : kind === 'language' ? `正在保存首选语言：${tNativeError(languages[language])}。` : '正在关闭定位；需要时请完成系统设置授权。',
    );
    try {
      const result: SystemResult =
        kind === 'timezone'
          ? await invokeCommand('system_set_timezone', {timezone: zone})
          : kind === 'language'
            ? await invokeCommand('system_set_language', {language})
            : await invokeCommand('system_disable_location');
      setState(result.state);
      const confirmed = kind !== 'location' || result.state.location_enabled === false;
      activity.log('system', confirmed ? 'ok' : 'warning', result.message);
      activity.finish(confirmed, result.message);
    } catch (e) {
      const message = String(e);
      setError(message);
      activity.log('system', 'error', message);
      activity.finish(false, message);
      try {
        await refresh();
      } catch {
        setState(null);
      }
    } finally {
      busyRef.current = false;
      setBusy(null);
    }
  }
  async function open(pane: string) {
    try {
      await invokeCommand('system_open_settings', {pane});
    } catch (e) {
      setError(String(e));
    }
  }
  const zones = state ? Object.fromEntries(state.timezones.map(value => [value, value.replaceAll('_', ' ')])) : {};
  const disabled = busy !== null || !state;
  // The legacy macOS snapshot omits platform; Windows and Linux always provide it.
  const isMacOS = !!state && (!state.platform || state.platform === 'macos');
  const timezoneAligned = Boolean(state?.timezone && (state.timezone.startsWith('America/') || state.timezone === 'Pacific/Honolulu') && state.automatic_timezone !== true);
  const languageAligned = Boolean(state && languageChoice(state.languages[0] || '') === 'en');
  const locationAligned = state?.location_enabled === false;
  const baselineAligned = Boolean(state) && timezoneAligned && languageAligned && locationAligned;
  const baselineUnknown = !state || (timezoneAligned && languageAligned && state.location_enabled == null);
  const timezoneModeLabel = !state ? '—' : state.automatic_timezone == null ? t('computer.autoUnknown') : state.automatic_timezone ? t('computer.automatic') : t('computer.manual');
  const primaryLanguageLabel = state ? tNativeError(languages[languageChoice(state.languages[0] || '') || ''] || state.languages[0] || '未设置') : t('读取中…');
  const languageOrderLabel = state?.languages.length ? state.languages.join(' → ') : '—';
  const locationStatusLabel = !state ? t('读取中…') : state.location_enabled == null ? t('尚未核验') : state.location_enabled ? t('开启') : t('已关闭');
  const baselineStatusLabel = !state ? t('读取中…') : baselineAligned ? t('已对齐') : baselineUnknown ? t('尚未核验') : t('未对齐');
  return (
    <section className="system-page system-environment-page">
      <header className="cleanup-title system-header">
        <h1>{t('电脑环境')}</h1>
        <div className="cleanup-title-actions">
          {isMacOS && (
            <Button
              variant="ghost"
              size="small"
              disabled={busy !== null}
              loading={busy === 'keychain'}
              onClick={async () => {
                if (busyRef.current) return;
                busyRef.current = true;
                setBusy('keychain');
                setError('');
                activity.start('system');
                try {
                  activity.finish(true, await invokeCommand<'unlock_keychain', string>('unlock_keychain'));
                } catch (e) {
                  setError(String(e));
                  activity.finish(false, String(e));
                } finally {
                  busyRef.current = false;
                  setBusy(null);
                }
              }}
            >
              {t('解锁清理钥匙串')}
            </Button>
          )}
          <Button
            variant="secondary"
            size="small"
            disabled={busy !== null}
            leftIcon={<Refresh size={15} aria-hidden="true" />}
            onClick={() => {
              if (!busyRef.current) {
                setError('');
                void refresh().catch(e => setError(String(e)));
              }
            }}
          >
            {t('刷新状态')}
          </Button>
        </div>
      </header>
      {error && (
        <p className="system-feedback error" role="alert">
          {tNativeError(error)}
        </p>
      )}

      <div className="system-env-content">
        <section className="settings-card env-telemetry-strip system-alignment-strip" aria-label={t('目标时区与语言')}>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className={`env-status-dot ${!state ? '' : timezoneAligned ? 'is-ready' : 'is-pending'}`} aria-hidden="true" />
              <span className="env-telemetry-label">{t('本机时区')}</span>
            </div>
            <strong title={state?.timezone || ''}>{state?.timezone || t('读取中…')}</strong>
            <small title={timezoneModeLabel}>{timezoneModeLabel}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className={`env-status-dot ${!state ? '' : languageAligned ? 'is-ready' : 'is-pending'}`} aria-hidden="true" />
              <span className="env-telemetry-label">{t('本机语言 / 区域')}</span>
            </div>
            <strong title={primaryLanguageLabel}>{primaryLanguageLabel}</strong>
            <small title={languageOrderLabel}>{languageOrderLabel}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className={`env-status-dot ${!state || state.location_enabled == null ? '' : locationAligned ? 'is-ready' : 'is-pending'}`} aria-hidden="true" />
              <span className="env-telemetry-label">{t('本机定位')}</span>
            </div>
            <strong title={locationStatusLabel}>{locationStatusLabel}</strong>
            <small title={t('computer.locationHint')}>{t('computer.locationHint')}</small>
          </div>
          <div className="env-telemetry-cell">
            <div className="env-telemetry-head">
              <span className={`env-status-dot ${baselineUnknown ? '' : baselineAligned ? 'is-ready' : 'is-pending'}`} aria-hidden="true" />
              <span className="env-telemetry-label">{t('目标地区')}</span>
            </div>
            <strong title={baselineStatusLabel}>{baselineStatusLabel}</strong>
            <small>US · America/* · en-US</small>
          </div>
        </section>

        <div className="settings-group-heading system-group-heading">
          <span className="settings-group-bar" aria-hidden="true" />
          <h2>{t('目标时区与语言')}</h2>
          <span className="system-group-note">America/Los_Angeles · America/New_York · en-US</span>
        </div>

        <div className="settings-card system-sections system-settings-list">
          <article className="system-setting-card" data-system-setting="timezone" aria-labelledby="system-timezone-title">
            <div className="system-setting-header">
              <span className="settings-icon-badge" aria-hidden="true"><ClockIcon size={16} /></span>
              <div className="system-setting-copy">
                <div className="system-heading-line"><h2 id="system-timezone-title">{t('设备时区')}</h2><span className="system-state-label">{!state ? t('等待系统状态') : state.automatic_timezone == null ? t('computer.autoUnknown') : state.automatic_timezone ? t('computer.automatic') : t('computer.manual')}</span></div>
                <p className="system-current-value"><span>{t('computer.current')}</span><strong>{state?.timezone || t('读取中…')}</strong></p>
                <p className="system-setting-note">{t('computer.timezoneAuthNote')}</p>
              </div>
            </div>
            <div className="system-inline-controls">
              <div className="system-inline-field system-inline-select">
                <span className="system-field-label">{t('目标时区')}</span>
                <Select
                  aria-label={t('目标时区')}
                  size="small"
                  value={zone || undefined}
                  onValueChange={value => {if (value) setZone(value);}}
                  items={Object.entries(zones).map(([value, label]) => ({value, label: tNativeError(label)}))}
                  disabled={disabled}
                />
              </div>
              <Button size="small" variant="secondary" disabled={busy !== null} onClick={() => void open('timezone')}>{t('系统设置')}</Button>
              <Button variant="secondary" size="small" loading={busy === 'timezone'} disabled={disabled || !zone || (zone === state?.timezone && state?.automatic_timezone !== true)} onClick={() => void apply('timezone')}>{t('应用时区')}</Button>
            </div>
          </article>

          <article className="system-setting-card" data-system-setting="language" aria-labelledby="system-language-title">
            <div className="system-setting-header">
              <span className="settings-icon-badge" aria-hidden="true"><TranslateIcon size={16} /></span>
              <div className="system-setting-copy">
                <div className="system-heading-line">
                  <h2 id="system-language-title">{t('系统语言')}</h2>
                  <span className={'system-state-label' + (languageAligned ? ' verified' : '')}>
                    {!state ? t('读取中…') : languageAligned ? t('已对齐') : t('未对齐')}
                  </span>
                </div>
                <p className="system-current-value"><span>{t('computer.current')}</span><strong>{primaryLanguageLabel}</strong>{state?.languages.length ? <span className="system-language-code" title={state.languages.join(' → ')}>{state.languages.join(' → ')}</span> : null}</p>
                <p className="system-setting-note">{t('应用重启后生效；系统完整切换可能需要注销。')}</p>
              </div>
            </div>
            <div className="system-inline-controls">
              <div className="system-inline-field system-inline-select">
                <span className="system-field-label">{t('目标语言')}</span>
                <Select
                  aria-label={t('目标语言')}
                  size="small"
                  value={language}
                  onValueChange={value => {if (value) setLanguage(value);}}
                  items={Object.entries(languages).map(([value, label]) => ({value, label: tNativeError(label)}))}
                  disabled={disabled}
                />
              </div>
              <Button size="small" variant="secondary" disabled={busy !== null} onClick={() => void open('language')}>{t('系统设置')}</Button>
              <Button variant="secondary" size="small" loading={busy === 'language'} disabled={disabled || language === languageChoice(state?.languages[0] || 'en')} onClick={() => void apply('language')}>{t('应用语言')}</Button>
            </div>
          </article>

          <article className="system-setting-card" data-system-setting="location" aria-labelledby="system-location-title">
            <div className="system-location-row">
              <div className="system-setting-header">
                <span className="settings-icon-badge" aria-hidden="true"><MapPinIcon size={16} /></span>
                <div className="system-setting-copy">
                  <div className="system-heading-line"><h2 id="system-location-title">{t('地理位置')}</h2><span className={'system-state-label' + (state?.location_enabled === false ? ' verified' : '')}>{!state ? t('读取中…') : state.location_enabled == null ? t('尚未核验') : state.location_enabled ? t('开启') : t('已关闭')}</span></div>
                  <p className="system-location-description">{isMacOS && !state?.accessibility ? t('需要辅助功能权限，或在系统设置中手动关闭。') : t('computer.locationHint')}</p>
                </div>
              </div>
              <div className="system-inline-controls system-location-controls">
                <Button size="small" variant="secondary" disabled={busy !== null} onClick={() => void open('location')}>{t('打开定位设置')}</Button>
                {state?.location_enabled !== false && (
                  <Button variant="secondary" size="small" loading={busy === 'location'} disabled={disabled} onClick={() => void apply('location')}>{t('关闭地理位置')}</Button>
                )}
              </div>
            </div>
          </article>
        </div>
      </div>

      <CleanupActivity activity={activity.state} />
    </section>
  );
}
