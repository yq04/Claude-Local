/**
 * [INPUT]: settings-model 的 maskEmailAddress / maskDisplayName、risk-model 的 maskIpAddress 与 i18n 文案。
 * [OUTPUT]: 统一隐私遮罩展示组件 SensitiveValue 与纯格式化函数 formatSensitiveText（支持 proxy / email / ip / name），同步遮罩可见文本与 title 属性。
 * [POS]: 共享隐私展示原语；防止各页面独立拼接 title 或遗漏 proxy 端点打码。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {useI18n} from '../../i18n';
import {maskIpAddress} from '../../risk-model';
import {maskDisplayName, maskEmailAddress} from '../../settings-model';

export type SensitiveKind = 'proxy' | 'email' | 'ip' | 'name';

export interface SensitiveValueProps {
  kind: SensitiveKind;
  value: string | null | undefined;
  mask: boolean;
  emailForName?: string | null;
  maskedLabel?: string;
  emptyLabel?: string;
  className?: string;
  as?: 'span' | 'code' | 'small';
  showTitle?: boolean;
  titlePrefix?: string;
}

export function formatSensitiveText(options: {
  kind: SensitiveKind;
  value: string | null | undefined;
  mask: boolean;
  emailForName?: string | null;
  maskedLabel: string;
  emptyLabel?: string;
}): string {
  const {kind, value, mask, emailForName, maskedLabel, emptyLabel = '—'} = options;
  switch (kind) {
    case 'email': {
      const formatted = maskEmailAddress(value, mask);
      return formatted || emptyLabel;
    }
    case 'ip': {
      return maskIpAddress(value, mask);
    }
    case 'name': {
      const formatted = maskDisplayName(value, emailForName, mask);
      return formatted || emptyLabel;
    }
    case 'proxy': {
      const trimmed = value?.trim() ?? '';
      if (!trimmed) return emptyLabel;
      return mask ? maskedLabel : trimmed;
    }
  }
}

export function SensitiveValue({
  kind,
  value,
  mask,
  emailForName,
  maskedLabel,
  emptyLabel = '—',
  className,
  as = 'span',
  showTitle = true,
  titlePrefix,
}: SensitiveValueProps) {
  const {t} = useI18n();
  const displayText = formatSensitiveText({
    kind,
    value,
    mask,
    emailForName,
    maskedLabel: maskedLabel ?? t('identities.ban.proxyMasked'),
    emptyLabel,
  });
  const title = showTitle ? (titlePrefix ? `${titlePrefix}${displayText}` : displayText) : undefined;

  if (as === 'code') {
    return (
      <code className={className} title={title}>
        {displayText}
      </code>
    );
  }
  if (as === 'small') {
    return (
      <small className={className} title={title}>
        {displayText}
      </small>
    );
  }
  return (
    <span className={className} title={title}>
      {displayText}
    </span>
  );
}
