/**
 * [INPUT]: generated-keys.d.ts 的 I18nKeyNoParams / I18nKeyWithParams 与各领域枚举类型。
 * [OUTPUT]: 详尽 Record<Enum, I18nKey> 静态映射表（SmartRelay 策略/限流/亲和、观测年龄单位、养号阶段与步骤），彻底消灭模板拼键并保证新增枚举成员在 tsc 阶段即报错。
 * [POS]: 跨页面复用的编译期安全 i18n 键映射表。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import type {I18nKeyNoParams, I18nKeyWithParams} from '../i18n';
import type {RelayAffinityMode, RelayRateLimitMode, RelayStrategy} from '../smart-relay-model';
import type {WarmingStage} from '../warming-model';

export const RELAY_STRATEGY_KEYS: Record<RelayStrategy, I18nKeyNoParams> = {
  smart: 'relay.strategy.smart',
  reset_harvest: 'relay.strategy.reset_harvest',
  pace: 'relay.strategy.pace',
  least_used: 'relay.strategy.least_used',
  ordered: 'relay.strategy.ordered',
  rotate: 'relay.strategy.rotate',
};

export const RELAY_STRATEGY_DESC_KEYS: Record<RelayStrategy, I18nKeyNoParams> = {
  smart: 'relay.strategyDesc.smart',
  reset_harvest: 'relay.strategyDesc.reset_harvest',
  pace: 'relay.strategyDesc.pace',
  least_used: 'relay.strategyDesc.least_used',
  ordered: 'relay.strategyDesc.ordered',
  rotate: 'relay.strategyDesc.rotate',
};

export const RELAY_RATE_LIMIT_KEYS: Record<RelayRateLimitMode, I18nKeyNoParams> = {
  keep_position: 'relay.rateLimit.keep_position',
  sink_to_end: 'relay.rateLimit.sink_to_end',
};

export const RELAY_RATE_LIMIT_DESC_KEYS: Record<RelayRateLimitMode, I18nKeyNoParams> = {
  keep_position: 'relay.rateLimitDesc.keep_position',
  sink_to_end: 'relay.rateLimitDesc.sink_to_end',
};

export const RELAY_AFFINITY_KEYS: Record<RelayAffinityMode, I18nKeyNoParams> = {
  auto: 'relay.affinity.auto',
  session: 'relay.affinity.session',
  manual: 'relay.affinity.manual',
};

export const RELAY_AFFINITY_DESC_KEYS: Record<RelayAffinityMode, I18nKeyNoParams> = {
  auto: 'relay.affinityDesc.auto',
  session: 'relay.affinityDesc.session',
  manual: 'relay.affinityDesc.manual',
};

export const OBSERVATION_AGE_KEYS: Record<'minutes' | 'hours' | 'days', I18nKeyWithParams> = {
  minutes: 'identitySearch.age.minutes',
  hours: 'identitySearch.age.hours',
  days: 'identitySearch.age.days',
};

export const WARMING_STAGE_KEYS: Record<WarmingStage, I18nKeyNoParams> = {
  unregistered: 'warming.stage.unregistered',
  kyc_passed: 'warming.stage.kyc_passed',
  warming_free: 'warming.stage.warming_free',
  pro_ready: 'warming.stage.pro_ready',
};

export const WARMING_STEP_KEYS: Record<'create' | 'configure' | 'interact' | 'promote', I18nKeyNoParams> = {
  create: 'warming.step.create',
  configure: 'warming.step.configure',
  interact: 'warming.step.interact',
  promote: 'warming.step.promote',
};
