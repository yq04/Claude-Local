/**
 * [INPUT]: 编译期加载的中英文 YAML 目录、生成的 src/locales/generated-keys.d.ts（2,717 键）、React 外部状态订阅与宿主提供的界面语言。
 * [OUTPUT]: 编译期类型安全的 useI18n().t（TranslateFn）、原生诊断专用翻译入口 tNativeError、开放式底层 translate（供测试与诊断边界使用）与 setLocale。
 * [POS]: 两个前端入口的文案边界；源文案作稳定键，界面语言不改变机器语言、地区或网络配置。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useSyncExternalStore} from 'react';
import zh from './locales/zh.yaml';
import en from './locales/en.yaml';
import type {I18nKey, I18nKeyNoParams, I18nKeyWithParams, I18nParams} from './locales/generated-keys';

export type {I18nKey, I18nKeyNoParams, I18nKeyWithParams, I18nParams};
export type Locale = 'zh' | 'en';
type Values = Record<string, string | number>;

export interface TranslateFn {
  <K extends I18nKeyNoParams>(key: K): string;
  <K extends I18nKeyWithParams>(key: K, values: I18nParams[K]): string;
  <K extends I18nKey>(key: K, values?: I18nParams[K]): string;
}

const catalogs: Record<Locale, Record<string, string>> = {zh, en};
const listeners = new Set<() => void>();
let locale: Locale = 'zh';
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// ----- 原生层保留原始诊断；仅在呈现边界翻译，不改路径、配置或错误契约 -----
const templates = Object.keys(catalogs.zh)
  .filter(key => /\{\w+\}/.test(key))
  .map(key => {
    const slots = [...key.matchAll(/\{(\w+)\}/g)].map(match => match[1]);
    const parts = key.split(/\{\w+\}/g);
    return {
      key,
      slots,
      specificity: parts.join('').length,
      pattern: new RegExp('^' + parts.map(escape).join('([\\s\\S]*?)') + '$'),
    };
  })
  .sort((a, b) => b.specificity - a.specificity);

export function translate(key: string, values: Values = {}, language: Locale = locale): string {
  if (!key) return key;
  const entry = Object.prototype.hasOwnProperty.call(catalogs[language], key) ? catalogs[language][key] : undefined;
  if (entry !== undefined) {
    return entry.replace(/\{(\w+)\}/g, (slot, name) => (values[name] === undefined ? slot : String(values[name])));
  }
  if (language === 'en') {
    for (const template of templates) {
      const match = key.match(template.pattern);
      if (match) {
        return translate(
          template.key,
          Object.fromEntries(template.slots.map((slot, i) => [slot, translate(match[i + 1], {}, language)])),
          language,
        );
      }
    }
    if (key.startsWith('Error: ')) return 'Error: ' + translate(key.slice(7), {}, language);
    if (key.includes('；')) return key.split('；').map(part => translate(part, {}, language)).join('; ');
    if (key.includes('：')) return key.split('：').map(part => translate(part, {}, language)).join(': ');
    if (key.includes('\n')) return key.split('\n').map(line => translate(line, {}, language)).join('\n');
  }
  return key;
}

/** 专用于翻译来自 Rust / 操作系统的动态诊断或错误原文，与纯 UI 文案键 t() 显式解耦。 */
export function tNativeError(raw: string, language: Locale = locale): string {
  return translate(raw, {}, language);
}

export function setLocale(next: unknown) {
  if (next !== 'zh' && next !== 'en') return;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = next === 'zh' ? 'zh-CN' : 'en';
    document.documentElement.setAttribute('data-locale', next);
    document.title = translate(
      document.body.classList.contains('browser-surface') ? 'Claude-Local Browser · 环境核验' : 'localEdition.brand',
      {},
      next,
    );
  }
  if (locale === next) return;
  locale = next;
  listeners.forEach(listener => listener());
}

export function useI18n() {
  const language = useSyncExternalStore(subscribe, () => locale, () => locale);
  const t: TranslateFn = ((key: string, values?: Values) => translate(key, values, language)) as TranslateFn;
  return {
    locale: language,
    t,
    tNativeError: (raw: string) => tNativeError(raw, language),
  };
}
