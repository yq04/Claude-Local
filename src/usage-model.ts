/**
 * [INPUT]: Redacted native usage aggregates and the current local calendar/locale.
 * [OUTPUT]: Typed accounting/activity contract (including optional per-account models, plan tier, live slot activity & banned archive flag), period-aware Subscription ROI calculator (computeSubscriptionRoi), four-part token composition, family-first model & thinking-depth effort sorting, official API USD cost estimation (including Opus/Sonnet 5.6 & Mythos preview/5.2/5.1), per-session cost/depth efficiency summary, peak bucket label formatting, cache-rate/K-M-B formatting, calendar series and elapsed-period averages/peaks.
 * [POS]: Pure usage presentation helpers; no identity files, credentials or network access.
 * [PROTOCOL]: Update this header and src/CLAUDE.md with changes.
 */
import {SPEC_MODEL_PRICING} from './generated/specs';

export type UsagePeriod = 'all' | 'today' | 'yesterday' | 'week' | 'month';
export type UsageTotals = {
  input_tokens: number;
  output_tokens: number;
  cache_creation_tokens: number;
  cache_read_tokens: number;
  total_tokens: number;
  reasoning_tokens: number | null;
  requests: number;
  /** Distinct recorded session IDs; absent in older snapshots. */
  sessions?: number;
  /** Optional extended pricing metadata aligned with Rust `local_usage.rs` and `usage_logs.rs`. */
  cache_creation_1h_tokens?: number;
  cache_creation_5m_tokens?: number;
  speed?: string | null;
  inference_geo?: string | null;
  web_search_requests?: number | null;
};
export type UsagePricingOptions = {
  speed?: string | null;
  inferenceGeo?: string | null;
  cacheCreation1hTokens?: number | null;
  cacheCreation5mTokens?: number | null;
  webSearchRequests?: number | null;
};
export type UsageAccount = {
  id: string;
  name: string;
  email: string | null;
  current: boolean;
  totals: UsageTotals;
  models?: UsageModel[];
  plan?: string | null;
  slot_active?: boolean;
  banned?: boolean;
};
export type UsageAccountSummary = UsageAccount;
export type SubscriptionRoi = {
  monthlyPriceUsd: number;
  multiplier: number;
};

export function computeSubscriptionRoi(
  plan: string | null | undefined,
  apiCostUsd: number,
  periodDays = 30,
): SubscriptionRoi | null {
  if (!plan || typeof plan !== 'string' || !Number.isFinite(apiCostUsd) || apiCostUsd < 0) {
    return null;
  }
  const norm = plan.trim().toLowerCase();
  if (!norm || norm === 'free' || norm.startsWith('free ')) {
    return null;
  }
  let monthlyPriceUsd: number | null = null;
  if (norm === 'ultra' || norm.includes('ultra') || norm.includes('20x')) {
    monthlyPriceUsd = 200;
  } else if (norm === 'max' || norm.startsWith('max')) {
    monthlyPriceUsd = 100;
  } else if (
    norm === 'team' ||
    norm === 'enterprise' ||
    norm.startsWith('team ') ||
    norm.startsWith('enterprise')
  ) {
    monthlyPriceUsd = 30;
  } else if (norm === 'pro' || norm === 'pro / max' || norm.startsWith('pro ')) {
    monthlyPriceUsd = 20;
  }
  if (monthlyPriceUsd === null || monthlyPriceUsd <= 0) {
    return null;
  }
  const effectiveDays =
    typeof periodDays === 'number' && Number.isFinite(periodDays) && periodDays > 0
      ? periodDays
      : 30;
  const baselineUsd = monthlyPriceUsd * (effectiveDays / 30);
  if (baselineUsd <= 0) {
    return null;
  }
  return {
    monthlyPriceUsd,
    multiplier: Math.round((apiCostUsd / baselineUsd) * 100) / 100,
  };
}
export type UsageDay = {day: string; totals: UsageTotals; future?: boolean; start_at?: number; end_at?: number};
export type UsageAttributionConfig = {
  fallback_account_id: string | null;
  fallback_account_name: string | null;
  fallback_before?: number;
  unassigned_requests: number;
  unassigned_tokens: number;
};
export type UsageEffort = {
  effort: string;
  totals: UsageTotals;
};
export type UsageModel = {
  model: string;
  totals: UsageTotals;
  efforts?: UsageEffort[];
};
export type UsageSnapshot = {
  generated_at: number;
  tracking_since: number | null;
  totals: UsageTotals;
  unattributed: UsageTotals;
  accounts: UsageAccount[];
  daily: UsageDay[];
  granularity?: 'hour' | 'day';
  timezone?: string;
  models: UsageModel[];
  warnings: string[];
  attribution?: UsageAttributionConfig;
  /** Scoped distinct sessions and local calendar days with recorded usage. */
  activity?: {sessions: number; active_days: number};
};
export type ModelApiPricing = {
  inputPerM: number;
  outputPerM: number;
  cacheWritePerM: number;
  cacheReadPerM: number;
};
export type UsageCostEstimate = {
  inputCostUsd: number;
  outputCostUsd: number;
  cacheWriteCostUsd: number;
  cacheReadCostUsd: number;
  costUsd: number;
  cacheSavingsUsd: number;
  savingsRate: number | null;
  cacheReuseRatio: number | null;
};

export function detectModelFamily(model: string): {key: 'opus' | 'sonnet' | 'fable' | 'haiku' | 'other'; label: string | null} {
  const lower = model.toLowerCase();
  if (lower.includes('opus')) return {key: 'opus', label: 'Opus'};
  if (lower.includes('fable') || lower.includes('mythos')) {
    return {key: 'fable', label: lower.includes('mythos') ? 'Mythos' : 'Fable'};
  }
  if (lower.includes('sonnet')) return {key: 'sonnet', label: 'Sonnet'};
  if (lower.includes('haiku')) return {key: 'haiku', label: 'Haiku'};
  return {key: 'other', label: null};
}

const MODEL_FAMILY_ORDER: Record<ReturnType<typeof detectModelFamily>['key'], number> = {
  fable: 0,
  opus: 1,
  sonnet: 2,
  haiku: 3,
  other: 4,
};

export function sortUsageModels(models: readonly UsageModel[]): UsageModel[] {
  return [...models].sort((a, b) => {
    const familyDiff =
      MODEL_FAMILY_ORDER[detectModelFamily(a.model).key] -
      MODEL_FAMILY_ORDER[detectModelFamily(b.model).key];
    if (familyDiff !== 0) return familyDiff;
    const tokenDiff = b.totals.total_tokens - a.totals.total_tokens;
    if (tokenDiff !== 0) return tokenDiff;
    return a.model.localeCompare(b.model);
  });
}

const EFFORT_DEPTH_ORDER: Record<string, number> = {
  max: 0,
  xhigh: 1,
  high: 2,
  medium: 3,
  low: 4,
};

export function sortUsageEfforts(efforts: readonly UsageEffort[]): UsageEffort[] {
  return [...efforts].sort((a, b) => {
    const rankA = EFFORT_DEPTH_ORDER[a.effort.toLowerCase()] ?? 5;
    const rankB = EFFORT_DEPTH_ORDER[b.effort.toLowerCase()] ?? 5;
    if (rankA !== rankB) return rankA - rankB;
    const tokenDiff = b.totals.total_tokens - a.totals.total_tokens;
    if (tokenDiff !== 0) return tokenDiff;
    return a.effort.localeCompare(b.effort);
  });
}

function findPricingTier(model: string | null | undefined, totalInputTokens?: number) {
  const lower = (model ?? '').toLowerCase();
  const isLongInput =
    typeof totalInputTokens === 'number' &&
    totalInputTokens > SPEC_MODEL_PRICING.haiku_5_5_long_context_threshold_tokens;
  for (const tier of SPEC_MODEL_PRICING.tiers) {
    if ('min_total_input_tokens_exclusive' in tier && !isLongInput) continue;
    if ('max_total_input_tokens' in tier && isLongInput) continue;
    if (tier.match_substrings.length === 0) return tier;
    if (tier.match_substrings.some(sub => lower.includes(sub))) return tier;
  }
  return SPEC_MODEL_PRICING.tiers[SPEC_MODEL_PRICING.tiers.length - 1];
}

/**
 * Resolves official Anthropic API per-1M-token USD pricing from the single-source spec/models.json catalog.
 */
export function resolveModelPricing(model?: string | null): ModelApiPricing {
  const tier = findPricingTier(model, 0);
  return {
    inputPerM: tier.input_per_m,
    outputPerM: tier.output_per_m,
    cacheWritePerM: tier.cache_write_5m_per_m,
    cacheReadPerM: tier.cache_read_per_m,
  };
}

export function resolveSpeedCostMultiplier(model?: string | null, speed?: string | null): number {
  const m = (model ?? '').toLowerCase();
  const sp = (speed ?? '').trim().toLowerCase();
  for (const entry of SPEC_MODEL_PRICING.speed_multipliers) {
    if (entry.speed === sp && entry.match_substrings.some(sub => m.includes(sub))) {
      return entry.multiplier;
    }
  }
  return 1;
}

export function estimateTotalsCostUsd(
  totals: UsageTotals,
  model?: string | null,
  options?: UsagePricingOptions,
): UsageCostEstimate {
  const cw1hRaw = options?.cacheCreation1hTokens ?? totals.cache_creation_1h_tokens ?? 0;
  const cw5mRaw = options?.cacheCreation5mTokens ?? totals.cache_creation_5m_tokens ?? 0;
  const cw1h = Number.isFinite(cw1hRaw) && cw1hRaw > 0 ? cw1hRaw : 0;
  const explicit5m = Number.isFinite(cw5mRaw) && cw5mRaw > 0 ? cw5mRaw : 0;
  const cw5m =
    cw1h > 0 || explicit5m > 0
      ? explicit5m > 0
        ? explicit5m
        : Math.max(0, totals.cache_creation_tokens - cw1h)
      : totals.cache_creation_tokens;
  const totalIn = totals.input_tokens + totals.cache_read_tokens + cw1h + cw5m;
  const tier = findPricingTier(model, totalIn);
  const rate: ModelApiPricing = {
    inputPerM: tier.input_per_m,
    outputPerM: tier.output_per_m,
    cacheWritePerM: tier.cache_write_5m_per_m,
    cacheReadPerM: tier.cache_read_per_m,
  };
  const cacheWrite1hPerM = tier.cache_write_1h_per_m;
  const speed = options?.speed ?? totals.speed;
  const inferenceGeo = options?.inferenceGeo ?? totals.inference_geo;
  const webSearchRaw = options?.webSearchRequests ?? totals.web_search_requests ?? 0;
  const webSearchCount = Number.isFinite(webSearchRaw) && webSearchRaw > 0 ? webSearchRaw : 0;
  const speedMult = resolveSpeedCostMultiplier(model, speed);
  const geoMult =
    typeof inferenceGeo === 'string' && inferenceGeo.trim().toLowerCase() === 'us'
      ? SPEC_MODEL_PRICING.inference_geo_us_multiplier
      : 1;
  const mult = speedMult * geoMult;
  const inputCostUsd = ((totals.input_tokens * rate.inputPerM) / 1_000_000) * mult;
  const outputCostUsd = ((totals.output_tokens * rate.outputPerM) / 1_000_000) * mult;
  const cacheWriteCostUsd =
    ((cw5m * rate.cacheWritePerM + cw1h * cacheWrite1hPerM) / 1_000_000) * mult;
  const cacheReadCostUsd = ((totals.cache_read_tokens * rate.cacheReadPerM) / 1_000_000) * mult;
  const webSearchCostUsd = webSearchCount * 0.01;
  const costUsd = inputCostUsd + outputCostUsd + cacheWriteCostUsd + cacheReadCostUsd + webSearchCostUsd;
  const cacheSavingsUsd =
    (Math.max(0, totals.cache_read_tokens * (rate.inputPerM - rate.cacheReadPerM)) / 1_000_000) * mult;
  const grossUncached = costUsd + cacheSavingsUsd;
  const savingsRate = grossUncached > 0 && cacheSavingsUsd > 0 ? cacheSavingsUsd / grossUncached : null;
  const cacheReuseRatio = totals.cache_creation_tokens > 0 && totals.cache_read_tokens > 0
    ? totals.cache_read_tokens / totals.cache_creation_tokens
    : null;
  return {
    inputCostUsd,
    outputCostUsd,
    cacheWriteCostUsd,
    cacheReadCostUsd,
    costUsd,
    cacheSavingsUsd,
    savingsRate,
    cacheReuseRatio,
  };
}

export function estimateSnapshotCostUsd(totals?: UsageTotals | null, models?: UsageModel[] | null): UsageCostEstimate {
  if (!totals) {
    return estimateTotalsCostUsd(emptyUsage());
  }
  if (!models?.length) {
    return estimateTotalsCostUsd(totals);
  }
  let inputCostUsd = 0;
  let outputCostUsd = 0;
  let cacheWriteCostUsd = 0;
  let cacheReadCostUsd = 0;
  let cacheSavingsUsd = 0;
  let coveredInput = 0;
  let coveredOutput = 0;
  let coveredWrite = 0;
  let coveredRead = 0;
  for (const row of models) {
    const est = estimateTotalsCostUsd(row.totals, row.model);
    inputCostUsd += est.inputCostUsd;
    outputCostUsd += est.outputCostUsd;
    cacheWriteCostUsd += est.cacheWriteCostUsd;
    cacheReadCostUsd += est.cacheReadCostUsd;
    cacheSavingsUsd += est.cacheSavingsUsd;
    coveredInput += row.totals.input_tokens;
    coveredOutput += row.totals.output_tokens;
    coveredWrite += row.totals.cache_creation_tokens;
    coveredRead += row.totals.cache_read_tokens;
  }
  const remInput = Math.max(0, totals.input_tokens - coveredInput);
  const remOutput = Math.max(0, totals.output_tokens - coveredOutput);
  const remWrite = Math.max(0, totals.cache_creation_tokens - coveredWrite);
  const remRead = Math.max(0, totals.cache_read_tokens - coveredRead);
  if (remInput > 0 || remOutput > 0 || remWrite > 0 || remRead > 0) {
    const remEst = estimateTotalsCostUsd({
      ...emptyUsage(),
      input_tokens: remInput,
      output_tokens: remOutput,
      cache_creation_tokens: remWrite,
      cache_read_tokens: remRead,
      total_tokens: remInput + remOutput + remWrite + remRead,
    });
    inputCostUsd += remEst.inputCostUsd;
    outputCostUsd += remEst.outputCostUsd;
    cacheWriteCostUsd += remEst.cacheWriteCostUsd;
    cacheReadCostUsd += remEst.cacheReadCostUsd;
    cacheSavingsUsd += remEst.cacheSavingsUsd;
  }
  const costUsd = inputCostUsd + outputCostUsd + cacheWriteCostUsd + cacheReadCostUsd;
  const grossUncached = costUsd + cacheSavingsUsd;
  const savingsRate = grossUncached > 0 && cacheSavingsUsd > 0 ? cacheSavingsUsd / grossUncached : null;
  const cacheReuseRatio = totals.cache_creation_tokens > 0 && totals.cache_read_tokens > 0
    ? totals.cache_read_tokens / totals.cache_creation_tokens
    : null;
  return {
    inputCostUsd,
    outputCostUsd,
    cacheWriteCostUsd,
    cacheReadCostUsd,
    costUsd,
    cacheSavingsUsd,
    savingsRate,
    cacheReuseRatio,
  };
}

export type UsageSessionEfficiency = {
  /** Recorded distinct session count when complete; null when legacy logs omit session IDs. */
  sessions: number | null;
  /** Average API-equivalent USD cost per session ($0 when requests === 0, null when unavailable). */
  avgSessionCostUsd: number | null;
  /** Average deduplicated responses (turns) per session. */
  avgTurnsPerSession: number | null;
  /** Average output tokens per session (rounded integer). */
  avgOutputPerSession: number | null;
  /** Average total tokens per session (rounded integer). */
  avgTokensPerSession: number | null;
};

export function summarizeSessionEfficiency(
  totals: UsageTotals | null | undefined,
  activity: UsageSnapshot['activity'] | null | undefined,
  costUsd: number,
): UsageSessionEfficiency {
  if (!totals) {
    return {
      sessions: null,
      avgSessionCostUsd: null,
      avgTurnsPerSession: null,
      avgOutputPerSession: null,
      avgTokensPerSession: null,
    };
  }
  const rawSessions = activity?.sessions ?? totals.sessions;
  const sessions = rawSessions != null && Number.isFinite(rawSessions) ? rawSessions : null;
  if (totals.requests === 0) {
    return {
      sessions: sessions ?? 0,
      avgSessionCostUsd: 0,
      avgTurnsPerSession: null,
      avgOutputPerSession: null,
      avgTokensPerSession: null,
    };
  }
  if (sessions == null || sessions <= 0) {
    return {
      sessions: null,
      avgSessionCostUsd: null,
      avgTurnsPerSession: null,
      avgOutputPerSession: null,
      avgTokensPerSession: null,
    };
  }
  return {
    sessions,
    avgSessionCostUsd: costUsd / sessions,
    avgTurnsPerSession: totals.requests / sessions,
    avgOutputPerSession: Math.round(totals.output_tokens / sessions),
    avgTokensPerSession: Math.round(totals.total_tokens / sessions),
  };
}

export function formatTurnsPerSession(
  turns: number | null | undefined,
  locale: 'zh' | 'en' = 'zh',
): string {
  if (turns == null || !Number.isFinite(turns) || turns <= 0) return '—';
  const digits = turns >= 10 || Math.abs(turns - Math.round(turns)) < 0.05 ? 0 : 1;
  return new Intl.NumberFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(turns);
}

export function formatUsdCost(usd: number | null | undefined, compact = false): string {
  if (usd == null || !Number.isFinite(usd)) return '—';
  if (usd <= 0) return '$0.00';
  if (usd < 0.01) return '<$0.01';
  if (compact && usd >= 1_000) {
    return '$' + formatUsageNumber(usd, 'en', true);
  }
  if (usd >= 1_000) {
    return '$' + new Intl.NumberFormat('en-US', {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(usd);
  }
  return '$' + usd.toFixed(2);
}

export const emptyUsage = (): UsageTotals => ({input_tokens: 0, output_tokens: 0, cache_creation_tokens: 0, cache_read_tokens: 0, total_tokens: 0, reasoning_tokens: null, requests: 0});
export type UsageTokenKind = 'input' | 'output' | 'cacheWrite' | 'cacheRead';
/** These counters are disjoint; reasoning is already part of output. */
export function tokenComposition(totals: UsageTotals): {kind: UsageTokenKind; tokens: number; share: number}[] {
  return ([['input', totals.input_tokens], ['output', totals.output_tokens], ['cacheWrite', totals.cache_creation_tokens], ['cacheRead', totals.cache_read_tokens]] as const)
    .map(([kind, tokens]) => ({kind, tokens, share: totals.total_tokens > 0 ? tokens / totals.total_tokens : 0}));
}
export function cacheHitRate(totals: UsageTotals): number | null {
  const prompt = totals.input_tokens + totals.cache_creation_tokens + totals.cache_read_tokens;
  return prompt > 0 ? totals.cache_read_tokens / prompt : null;
}
export function formatUsageNumber(value: number | null | undefined, locale: string, compact = false): string {
  if (value == null || !Number.isFinite(value)) return '—';
  if (compact && Math.abs(value) >= 1_000) {
    const units = ['K', 'M', 'B'];
    let index = Math.min(2, Math.floor(Math.log10(Math.abs(value)) / 3) - 1);
    let scaled = value / 1_000 ** (index + 1);
    const precision = Math.abs(scaled) < 10 ? 2 : 1;
    if (Math.abs(Number(scaled.toFixed(precision))) >= 1_000 && index < 2) {
      scaled /= 1_000;
      index++;
    }
    return new Intl.NumberFormat('en-US', {useGrouping: false, maximumFractionDigits: Math.abs(scaled) < 10 ? 2 : 1}).format(scaled) + units[index];
  }
  return new Intl.NumberFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {maximumFractionDigits: 0}).format(value);
}
export function localDayKey(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}
export function formatUsagePeakBucketLabel(day: string, isHourly: boolean): string {
  if (!day) return '';
  if (isHourly) {
    return day.includes('T') ? day.slice(11, 16) : day.slice(-5);
  }
  return day.includes('T') ? day.slice(5, 10) : day.slice(-5);
}
/** Include zero-use elapsed buckets in the average; future hours are never samples. */
export function summarizeUsageTrend(days: UsageDay[]): {average: number | null; peak: UsageDay | null} {
  const elapsed = days.filter(day => !day.future);
  const total = elapsed.reduce((sum, day) => sum + day.totals.total_tokens, 0);
  const peak = elapsed.reduce<UsageDay | null>((highest, day) => day.totals.total_tokens > (highest?.totals.total_tokens ?? 0) ? day : highest, null);
  const hourlyIntervals = elapsed.length > 0 && elapsed.every(day => day.start_at != null && day.end_at != null && Number.isFinite(day.start_at) && Number.isFinite(day.end_at) && day.end_at > day.start_at);
  const durationHours = hourlyIntervals ? elapsed.reduce((sum, day) => sum + (day.end_at! - day.start_at!) / 3600, 0) : elapsed.length;
  return {average: durationHours > 0 ? total / durationHours : null, peak};
}
/** Match the selected calendar span; future hours remain distinguishable from recorded zero use. */
export function dailySeries(rows: UsageDay[], period: UsagePeriod, now = new Date(), generatedAt?: number): UsageDay[] {
  const chronological = [...rows].sort((a, b) => a.start_at != null && b.start_at != null ? a.start_at - b.start_at : a.day.localeCompare(b.day));
  const byDay = new Map(chronological.map(row => [row.day, row]));
  if (period === 'today' || period === 'yesterday') {
    const actualHourly = chronological.filter(row => row.start_at != null && row.end_at != null);
    if (actualHourly.length) {
      const clock = generatedAt ?? now.getTime() / 1000;
      return actualHourly.map(row => ({...row, future: period === 'today' && row.start_at! > clock}));
    }
    const targetDate = period === 'yesterday' ? new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1, 12) : now;
    const day = localDayKey(targetDate);
    return Array.from({length: 24}, (_, hour) => {
      const key = `${day}T${String(hour).padStart(2, '0')}:00`;
      return {...(byDay.get(key) ?? {day: key, totals: emptyUsage()}), future: period === 'today' && hour > now.getHours()};
    });
  }
  const today = localDayKey(now);
  const earliest = rows.map(row => row.day).filter(day => /^\d{4}-\d{2}-\d{2}$/.test(day) && day <= today).sort()[0];
  const start = period === 'all' && earliest ? new Date(`${earliest}T12:00:00`) : new Date(now.getFullYear(), now.getMonth(), now.getDate() - (period === 'week' ? 6 : period === 'month' ? 29 : 0), 12);
  const days: UsageDay[] = [];
  // Calendar increments preserve day boundaries when the UTC offset changes.
  for (let date = new Date(start); localDayKey(date) <= today; date.setDate(date.getDate() + 1)) {
    const day = localDayKey(date);
    days.push(byDay.get(day) ?? {day, totals: emptyUsage()});
  }
  return days;
}
