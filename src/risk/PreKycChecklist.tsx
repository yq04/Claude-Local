/**
 * [INPUT]: 6 步前置检查勾选状态、目标时区/端口、PayPal 站点清理地址复制状态与切换回调。
 * [OUTPUT]: <PreKycChecklist /> 模块四 6 步前置飞行清单（含防模拟器提示、PayPal Cookie 清理直达助手与 Cromma Checkbox 列表）。
 * [POS]: risk-verification.tsx 子模块；保持全部 data-paypal-*、data-checked 与键盘无障碍行为 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button, Checkbox} from 'cromma-ui';
import {CheckTickCircle} from 'cromma-ui/pika';
import {useId} from 'react';
import {useI18n, type I18nKey, type I18nKeyNoParams} from '../i18n';

export const CHECKLIST_STEP_IDS = ['step1', 'step2', 'step3', 'step4', 'step5', 'step6'] as const;

const CHECKLIST_STEP_TITLE_KEYS: Record<(typeof CHECKLIST_STEP_IDS)[number], I18nKeyNoParams> = {
  step1: 'risk.checklist.step1Title',
  step2: 'risk.checklist.step2Title',
  step3: 'risk.checklist.step3Title',
  step4: 'risk.checklist.step4Title',
  step5: 'risk.checklist.step5Title',
  step6: 'risk.checklist.step6Title',
};

const CHECKLIST_STEP_DESC_KEYS: Record<(typeof CHECKLIST_STEP_IDS)[number], I18nKey> = {
  step1: 'risk.checklist.step1Desc',
  step2: 'risk.checklist.step2Desc',
  step3: 'risk.checklist.step3Desc',
  step4: 'risk.checklist.step4Desc',
  step5: 'risk.checklist.step5Desc',
  step6: 'risk.checklist.step6Desc',
};

export interface PreKycChecklistProps {
  checkedSteps: Record<string, boolean>;
  onToggleStep: (stepId: (typeof CHECKLIST_STEP_IDS)[number], checked: boolean) => void;
  targetTimezone: string;
  safePort: number;
  copiedId: string;
  copyingId: string;
  showChecklistError: boolean;
  onCopyText: (id: string, value: string) => Promise<void>;
}

export function PreKycChecklist(props: PreKycChecklistProps) {
  const {
    checkedSteps,
    onToggleStep,
    targetTimezone,
    safePort,
    copiedId,
    copyingId,
    showChecklistError,
    onCopyText,
  } = props;
  const {t} = useI18n();
  const checklistIdPrefix = useId();

  return (
    <section className="settings-card risk-checklist-card">
      <div className="risk-checklist-banners">
        <div className="risk-checklist-banner-cell">
          <div className="risk-checklist-banner-copy">
            <strong>{t('risk.checklist.antiEmulatorBadge')}</strong>
            <span>{t('risk.checklist.antiEmulatorNote')}</span>
          </div>
        </div>

        <div className="risk-checklist-banner-cell is-action" data-paypal-cookie-helper>
          <div className="risk-checklist-banner-copy">
            <strong>{t('risk.checklist.paypalCookieBadge')}</strong>
            <span>{t('risk.checklist.paypalCookieNote')}</span>
          </div>
          <Button
            variant="secondary"
            size="small"
            data-copy-paypal-clear-url
            disabled={copyingId !== ''}
            leftIcon={copiedId === 'paypal-cookie-url' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
            onClick={() =>
              void onCopyText(
                'paypal-cookie-url',
                'chrome://settings/content/all?searchSubpage=paypal.com',
              )
            }
          >
            {copiedId === 'paypal-cookie-url' ? t('已复制') : t('risk.action.copyPaypalClearUrl')}
          </Button>
        </div>
      </div>

      {showChecklistError && (
        <p className="risk-copy-feedback error" role="alert">
          {t('network.copyFailed')}
        </p>
      )}

      <ol className="risk-checklist-list">
        {CHECKLIST_STEP_IDS.map(stepId => {
          const checked = Boolean(checkedSteps[stepId]);
          const checkboxId = `${checklistIdPrefix}-${stepId}`;
          return (
            <li key={stepId} className="risk-checklist-item" data-checked={checked}>
              <label htmlFor={checkboxId} className="risk-checklist-label">
                <Checkbox
                  id={checkboxId}
                  className="risk-checklist-checkbox"
                  checked={checked}
                  onCheckedChange={next => onToggleStep(stepId, next === true)}
                />
                <span className="risk-checklist-copy">
                  <strong>{t(CHECKLIST_STEP_TITLE_KEYS[stepId])}</strong>
                  <span>
                    {t(CHECKLIST_STEP_DESC_KEYS[stepId], {
                      timezone: targetTimezone,
                      port: safePort,
                    })}
                  </span>
                </span>
              </label>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
