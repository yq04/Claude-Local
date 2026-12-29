/**
 * [INPUT]: smart-relay-model 当前路由配置与更新回调、i18n 编译期安全键映射表（shared/i18n-maps.ts）及 Cromma UI 控件。
 * [OUTPUT]: 共享 <RelayStrategyForm />（支持 chips 弹窗视图与 settings 设置行视图双模式），单一真源维护路由策略、限流顺位、会话保持与换号阈值四项表单。
 * [POS]: SmartRelayModal.tsx 与 settings.tsx 共用的策略表单子模块，消除双端重复表单维护。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {SegmentedControl, Select} from 'cromma-ui';
import {useI18n} from '../i18n';
import {
  RELAY_AFFINITY_DESC_KEYS,
  RELAY_AFFINITY_KEYS,
  RELAY_RATE_LIMIT_DESC_KEYS,
  RELAY_RATE_LIMIT_KEYS,
  RELAY_STRATEGY_DESC_KEYS,
  RELAY_STRATEGY_KEYS,
} from '../shared/i18n-maps';
import {
  RELAY_AFFINITY_MODES,
  RELAY_RATE_LIMIT_MODES,
  RELAY_SPENT_THRESHOLDS,
  RELAY_STRATEGIES,
  type RelaySpentThreshold,
  type RelayStrategy,
  type SmartRelayConfig,
} from '../smart-relay-model';

export interface RelayStrategyFormProps {
  variant: 'chips' | 'settings';
  config: SmartRelayConfig;
  onUpdate: (patch: Partial<SmartRelayConfig>) => void;
}

export function RelayStrategyForm({variant, config, onUpdate}: RelayStrategyFormProps) {
  const {t} = useI18n();

  if (variant === 'settings') {
    return (
      <>
        <div className="settings-row">
          <div className="settings-row-copy">
            <strong>{t('settings.relayStrategyLabel')}</strong>
            <span>{t(RELAY_STRATEGY_DESC_KEYS[config.strategy])}</span>
          </div>
          <div className="settings-row-control">
            <Select
              aria-label={t('settings.relayStrategyLabel')}
              size="small"
              value={config.strategy}
              onValueChange={v => onUpdate({strategy: v as RelayStrategy})}
              items={RELAY_STRATEGIES.map(s => ({
                value: s,
                label: t(RELAY_STRATEGY_KEYS[s]),
              }))}
            />
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row-copy">
            <strong>{t('settings.relayRateLimitLabel')}</strong>
            <span>{t(RELAY_RATE_LIMIT_DESC_KEYS[config.rateLimitMode])}</span>
          </div>
          <div className="settings-row-control">
            <SegmentedControl
              aria-label={t('settings.relayRateLimitLabel')}
              size="small"
              value={config.rateLimitMode}
              onValueChange={rateLimitMode => onUpdate({rateLimitMode})}
              items={RELAY_RATE_LIMIT_MODES.map(m => ({
                value: m,
                label: t(RELAY_RATE_LIMIT_KEYS[m]),
              }))}
            />
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row-copy">
            <strong>{t('settings.relayAffinityLabel')}</strong>
            <span>{t(RELAY_AFFINITY_DESC_KEYS[config.affinityMode])}</span>
          </div>
          <div className="settings-row-control">
            <SegmentedControl
              aria-label={t('settings.relayAffinityLabel')}
              size="small"
              value={config.affinityMode}
              onValueChange={affinityMode => onUpdate({affinityMode})}
              items={RELAY_AFFINITY_MODES.map(m => ({
                value: m,
                label: t(RELAY_AFFINITY_KEYS[m]),
              }))}
            />
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-row-copy">
            <strong>{t('settings.relayThresholdLabel')}</strong>
            <span>{t('relay.thresholdDesc', {pct: config.spentThresholdPct})}</span>
          </div>
          <div className="settings-row-control">
            <SegmentedControl
              aria-label={t('settings.relayThresholdLabel')}
              size="small"
              value={String(config.spentThresholdPct)}
              onValueChange={v => onUpdate({spentThresholdPct: Number(v) as RelaySpentThreshold})}
              items={RELAY_SPENT_THRESHOLDS.map(pct => ({
                value: String(pct),
                label: `${pct}%`,
              }))}
            />
          </div>
        </div>
      </>
    );
  }

  return (
    <section className="identity-relay-section" aria-label={t('relay.routingSectionTitle')}>
      <div className="identity-relay-section-head">
        <h3>{t('relay.routingSectionTitle')}</h3>
      </div>
      <div className="identity-relay-form-rows identity-relay-cli-rows">
        <div className="identity-relay-form-row">
          <span className="identity-relay-form-label">{t('relay.routeLabel')}</span>
          <div className="identity-relay-form-body">
            <div className="identity-wakeup-presets">
              {RELAY_STRATEGIES.map(strategy => (
                <button
                  key={strategy}
                  type="button"
                  className={`wakeup-preset-chip${config.strategy === strategy ? ' active' : ''}`}
                  onClick={() => onUpdate({strategy})}
                >
                  {t(RELAY_STRATEGY_KEYS[strategy])}
                </button>
              ))}
            </div>
            <p className="identity-relay-form-desc">{t(RELAY_STRATEGY_DESC_KEYS[config.strategy])}</p>
          </div>
        </div>

        <div className="identity-relay-form-row">
          <span className="identity-relay-form-label">{t('relay.rateLimitLabel')}</span>
          <div className="identity-relay-form-body">
            <div className="identity-wakeup-presets">
              {RELAY_RATE_LIMIT_MODES.map(mode => (
                <button
                  key={mode}
                  type="button"
                  className={`wakeup-preset-chip${config.rateLimitMode === mode ? ' active' : ''}`}
                  onClick={() => onUpdate({rateLimitMode: mode})}
                >
                  {t(RELAY_RATE_LIMIT_KEYS[mode])}
                </button>
              ))}
            </div>
            <p className="identity-relay-form-desc">{t(RELAY_RATE_LIMIT_DESC_KEYS[config.rateLimitMode])}</p>
          </div>
        </div>

        <div className="identity-relay-form-row">
          <span className="identity-relay-form-label">{t('relay.affinityLabel')}</span>
          <div className="identity-relay-form-body">
            <div className="identity-wakeup-presets">
              {RELAY_AFFINITY_MODES.map(mode => (
                <button
                  key={mode}
                  type="button"
                  className={`wakeup-preset-chip${config.affinityMode === mode ? ' active' : ''}`}
                  onClick={() => onUpdate({affinityMode: mode})}
                >
                  {t(RELAY_AFFINITY_KEYS[mode])}
                </button>
              ))}
            </div>
            <p className="identity-relay-form-desc">{t(RELAY_AFFINITY_DESC_KEYS[config.affinityMode])}</p>
          </div>
        </div>

        <div className="identity-relay-form-row">
          <span className="identity-relay-form-label">{t('relay.thresholdLabel')}</span>
          <div className="identity-relay-form-body">
            <div className="identity-wakeup-presets identity-relay-threshold-chips">
              {RELAY_SPENT_THRESHOLDS.map(pct => (
                <button
                  key={pct}
                  type="button"
                  className={`wakeup-preset-chip${config.spentThresholdPct === pct ? ' active' : ''}`}
                  onClick={() => onUpdate({spentThresholdPct: pct})}
                >
                  {pct}%
                </button>
              ))}
            </div>
            <p className="identity-relay-form-desc">{t('relay.thresholdDesc', {pct: config.spentThresholdPct})}</p>
          </div>
        </div>
      </div>
    </section>
  );
}
