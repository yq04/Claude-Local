// [INPUT]: Synthetic token counters and fixed local calendar dates.
// [OUTPUT]: Four-part composition, cache denominator, USD API cost & session efficiency estimation, precise counters, calendar spans and elapsed-only trend summary regressions.
// [POS]: Pure presentation tests; no runtime identities or browser profiles.
// [PROTOCOL]: Keep tests proportional to the usage presentation contract.
import {expect, test} from 'bun:test';
import {
  cacheHitRate,
  dailySeries,
  detectModelFamily,
  emptyUsage,
  estimateSnapshotCostUsd,
  estimateTotalsCostUsd,
  formatTurnsPerSession,
  formatUsageNumber,
  formatUsagePeakBucketLabel,
  formatUsdCost,
  resolveModelPricing,
  sortUsageEfforts,
  sortUsageModels,
  summarizeSessionEfficiency,
  summarizeUsageTrend,
  tokenComposition,
} from './usage-model';

test('cache hits include creation and uncached prompt tokens in the denominator', () => {
  expect(cacheHitRate({...emptyUsage(), input_tokens: 20, cache_creation_tokens: 20, cache_read_tokens: 60})).toBe(0.6);
  expect(cacheHitRate({...emptyUsage(), output_tokens: 500})).toBeNull();
});
test('zero, missing reasoning and large token values stay distinct', () => {
  expect(formatUsageNumber(0, 'en')).toBe('0');
  expect(formatUsageNumber(null, 'en')).toBe('—');
  expect(formatUsageNumber(1234567, 'en')).toBe('1,234,567');
});
test('compact usage uses consistent K/M/B suffixes in both locales, including rounded boundaries', () => {
  for (const locale of ['zh', 'en']) {
    expect(formatUsageNumber(1250, locale, true)).toBe('1.25K');
    expect(formatUsageNumber(1234567, locale, true)).toBe('1.23M');
    expect(formatUsageNumber(1250000000, locale, true)).toBe('1.25B');
    expect(formatUsageNumber(999999, locale, true)).toBe('1M');
    expect(formatUsageNumber(0, locale, true)).toBe('0');
  }
});
test('daily trends include calendar gaps without truncating the source counters', () => {
  const rows = [{day: '2026-10-19', totals: {...emptyUsage(), total_tokens: 42}}];
  const week = dailySeries(rows, 'week', new Date(2026, 9, 20, 12));
  expect(week.map(row => row.day)).toEqual(['2026-10-14','2026-10-15','2026-10-16','2026-10-17','2026-10-18','2026-10-19','2026-10-20']);
  expect(week.map(row => row.totals.total_tokens)).toEqual([0,0,0,0,0,42,0]);
  expect(dailySeries(rows, 'all', new Date(2026, 9, 20, 12))).toHaveLength(2);
  expect(dailySeries(rows, 'month', new Date(2026, 9, 20, 12))).toHaveLength(30);
  expect(rows[0].totals.total_tokens).toBe(42);
});

test('today uses distinct hourly buckets and excludes future hours from the recorded trend', () => {
  const rows = [{day: '2026-10-20T03:00', totals: {...emptyUsage(), total_tokens: 90}}];
  const hours = dailySeries(rows, 'today', new Date(2026, 9, 20, 4, 35));
  expect(hours).toHaveLength(24);
  expect(hours[3].totals.total_tokens).toBe(90);
  expect(hours[4].future).toBe(false);
  expect(hours[5].future).toBe(true);
  expect(hours.filter(row => !row.future)).toHaveLength(5);
  expect(hours.at(-1)?.day).toBe('2026-10-20T23:00');
  const yesterday = dailySeries([{day: '2026-10-19T18:00', totals: {...emptyUsage(), total_tokens: 55}}], 'yesterday', new Date(2026, 9, 20, 4, 35));
  expect(yesterday).toHaveLength(24);
  expect(yesterday[18].totals.total_tokens).toBe(55);
  expect(yesterday.every(row => !row.future)).toBe(true);
});

test('named-timezone hourly rows keep real 23/25 slot counts and repeated wall-clock labels', () => {
  const make = (count: number, start: number) => Array.from({length: count}, (_, i) => ({day: `2026-11-01T${String(i === 1 ? 1 : i).padStart(2, '0')}:00${i === 1 ? '-04:00' : i === 2 ? '-05:00' : '-04:00'}`, start_at: start + i * 3600, end_at: start + (i + 1) * 3600, totals: emptyUsage()}));
  const fall = dailySeries(make(25, 1793512800), 'today', new Date(2026, 10, 1, 12), 1793512800 + 12 * 3600);
  expect(fall).toHaveLength(25);
  expect(fall[1].day).not.toBe(fall[2].day);
  expect(fall[24].future).toBe(true);
  expect(dailySeries(make(23, 1793512800), 'today', new Date(2026, 2, 8, 12), 1793512800 + 22 * 3600)).toHaveLength(23);
});

test('legacy hourly fixtures keep their 24-slot calendar behavior', () => {
  expect(dailySeries([{day: '2026-03-08T01:00', totals: emptyUsage()}], 'today', new Date(2026, 2, 8, 4))).toHaveLength(24);
});

test('all-time spans every day from the oldest record, including history older than 30 days', () => {
  const rows = [{day: '2026-08-01', totals: {...emptyUsage(), total_tokens: 70}}];
  const series = dailySeries(rows, 'all', new Date(2026, 9, 20, 12));
  expect(series).toHaveLength(81);
  expect(series[0].day).toBe('2026-08-01');
  expect(series.at(-1)?.day).toBe('2026-10-20');
  expect(series.reduce((sum, row) => sum + row.totals.total_tokens, 0)).toBe(70);
  expect(dailySeries([], 'all', new Date(2026, 9, 20, 12))).toHaveLength(1);
});

test('trend averages include elapsed gaps and exclude future hours, including their counters', () => {
  const rows = [
    {day: '2026-10-20T00:00', totals: {...emptyUsage(), total_tokens: 120}},
    {day: '2026-10-20T01:00', totals: emptyUsage()},
    {day: '2026-10-20T02:00', totals: {...emptyUsage(), total_tokens: 900}, future: true},
  ];
  expect(summarizeUsageTrend(rows)).toEqual({average: 60, peak: rows[0]});
  expect(summarizeUsageTrend([])).toEqual({average: null, peak: null});
  expect(summarizeUsageTrend([{day: '2026-10-20', totals: emptyUsage()}])).toEqual({average: 0, peak: null});
});

test('hourly averages divide by actual elapsed interval duration for partial DST slots', () => {
  const rows = [
    {day: '2026-04-05T01:00+11:00', start_at: 1_775_326_800, end_at: 1_775_330_400, totals: {...emptyUsage(), total_tokens: 60}},
    {day: '2026-04-05T01:30+10:30', start_at: 1_775_330_400, end_at: 1_775_332_200, totals: {...emptyUsage(), total_tokens: 30}},
    {day: '2026-04-05T02:00+10:30', start_at: 1_775_332_200, end_at: 1_775_335_800, totals: {...emptyUsage(), total_tokens: 900}, future: true},
  ];
  expect(summarizeUsageTrend(rows)).toEqual({average: 60, peak: rows[0]});
});

test('detectModelFamily classifies Opus, Sonnet, Fable/Mythos and Haiku identifiers cleanly', () => {
  expect(detectModelFamily('claude-opus-5-6')).toEqual({key: 'opus', label: 'Opus'});
  expect(detectModelFamily('claude-sonnet-5-6')).toEqual({key: 'sonnet', label: 'Sonnet'});
  expect(detectModelFamily('claude-opus-4-7')).toEqual({key: 'opus', label: 'Opus'});
  expect(detectModelFamily('claude-sonnet-4-6')).toEqual({key: 'sonnet', label: 'Sonnet'});
  expect(detectModelFamily('claude-fable-preview')).toEqual({key: 'fable', label: 'Fable'});
  expect(detectModelFamily('claude-fable-5-2')).toEqual({key: 'fable', label: 'Fable'});
  expect(detectModelFamily('claude-mythos-5-2')).toEqual({key: 'fable', label: 'Mythos'});
  expect(detectModelFamily('claude-mythos-preview')).toEqual({key: 'fable', label: 'Mythos'});
  expect(detectModelFamily('claude-haiku-4-5')).toEqual({key: 'haiku', label: 'Haiku'});
  expect(detectModelFamily('claude-test-model')).toEqual({key: 'other', label: null});
});

test('composition preserves four disjoint counters and uses all tokens as its denominator', () => {
  const totals = {...emptyUsage(), input_tokens: 10, output_tokens: 20, cache_creation_tokens: 30, cache_read_tokens: 40, total_tokens: 100, reasoning_tokens: 12};
  expect(tokenComposition(totals)).toEqual([
    {kind: 'input', tokens: 10, share: 0.1},
    {kind: 'output', tokens: 20, share: 0.2},
    {kind: 'cacheWrite', tokens: 30, share: 0.3},
    {kind: 'cacheRead', tokens: 40, share: 0.4},
  ]);
  expect(tokenComposition(emptyUsage()).every(part => part.share === 0)).toBe(true);
  expect(tokenComposition(totals).reduce((sum, part) => sum + part.tokens, 0)).toBe(100);
});

test('estimates USD API cost and prompt cache savings across Opus 5.6/5.5/4.6, Sonnet 5.6/5.5, and Haiku tiers', () => {
  expect(resolveModelPricing('claude-opus-5-6')).toEqual({
    inputPerM: 4,
    outputPerM: 20,
    cacheWritePerM: 5,
    cacheReadPerM: 0.2,
  });
  expect(resolveModelPricing('claude-opus-5-5')).toEqual({
    inputPerM: 4,
    outputPerM: 20,
    cacheWritePerM: 5,
    cacheReadPerM: 0.2,
  });
  expect(resolveModelPricing('claude-sonnet-5-6')).toEqual({
    inputPerM: 2,
    outputPerM: 10,
    cacheWritePerM: 2.5,
    cacheReadPerM: 0.1,
  });
  expect(resolveModelPricing('claude-sonnet-5-5')).toEqual({
    inputPerM: 2,
    outputPerM: 10,
    cacheWritePerM: 2.5,
    cacheReadPerM: 0.1,
  });
  expect(resolveModelPricing('claude-opus-4-6')).toEqual({
    inputPerM: 5,
    outputPerM: 25,
    cacheWritePerM: 6.25,
    cacheReadPerM: 0.5,
  });
  expect(resolveModelPricing('claude-fable-5-2')).toEqual({
    inputPerM: 8,
    outputPerM: 40,
    cacheWritePerM: 10,
    cacheReadPerM: 0.2,
  });
  expect(resolveModelPricing('claude-fable-5-1')).toEqual({
    inputPerM: 10,
    outputPerM: 50,
    cacheWritePerM: 12.5,
    cacheReadPerM: 0.25,
  });
  const opus55 = estimateTotalsCostUsd({
    ...emptyUsage(),
    input_tokens: 1_000_000,
    output_tokens: 500_000,
    cache_creation_tokens: 2_000_000,
    cache_read_tokens: 10_000_000,
    total_tokens: 13_500_000,
  }, 'claude-opus-5-5');
  expect(opus55.costUsd).toBeCloseTo(4 + 10 + 10 + 2, 4);
  expect(opus55.cacheSavingsUsd).toBeCloseTo(38, 4);
  expect(opus55.cacheReuseRatio).toBeCloseTo(5, 4);

  const snap = estimateSnapshotCostUsd(opus55 ? {
    ...emptyUsage(),
    input_tokens: 1_000_000,
    output_tokens: 500_000,
    cache_creation_tokens: 2_000_000,
    cache_read_tokens: 10_000_000,
    total_tokens: 13_500_000,
  } : null, [{
    model: 'claude-opus-5-5',
    totals: {
      ...emptyUsage(),
      input_tokens: 1_000_000,
      output_tokens: 500_000,
      cache_creation_tokens: 2_000_000,
      cache_read_tokens: 10_000_000,
      total_tokens: 13_500_000,
    },
  }]);
  expect(snap.costUsd).toBeCloseTo(26, 4);
  expect(formatUsdCost(0)).toBe('$0.00');
  expect(formatUsdCost(0.002)).toBe('<$0.01');
  expect(formatUsdCost(26.5)).toBe('$26.50');
  expect(formatUsdCost(22340, true)).toBe('$22.3K');
});

test('sortUsageModels orders by family (fable -> opus -> sonnet -> haiku -> other) then tokens descending', () => {
  const models = [
    {model: 'claude-haiku-5-5', totals: {...emptyUsage(), total_tokens: 900_000}},
    {model: 'claude-sonnet-5-6', totals: {...emptyUsage(), total_tokens: 50_000_000}},
    {model: 'claude-opus-5-6', totals: {...emptyUsage(), total_tokens: 9_800_000_000}},
    {model: 'claude-fable-1', totals: {...emptyUsage(), total_tokens: 100_000}},
    {model: 'custom-other', totals: {...emptyUsage(), total_tokens: 99_000_000_000}},
  ];
  expect(sortUsageModels(models).map(m => m.model)).toEqual([
    'claude-fable-1',
    'claude-opus-5-6',
    'claude-sonnet-5-6',
    'claude-haiku-5-5',
    'custom-other',
  ]);
});

test('sortUsageEfforts orders thinking depth from max -> xhigh -> high -> medium -> low', () => {
  const efforts = [
    {effort: 'medium', totals: {...emptyUsage(), total_tokens: 25_900_000}},
    {effort: 'low', totals: {...emptyUsage(), total_tokens: 50_000_000}},
    {effort: 'high', totals: {...emptyUsage(), total_tokens: 23_100_000}},
    {effort: 'max', totals: {...emptyUsage(), total_tokens: 88_300}},
    {effort: 'xhigh', totals: {...emptyUsage(), total_tokens: 500_000}},
  ];
    expect(sortUsageEfforts(efforts).map(e => e.effort)).toEqual([
    'max',
    'xhigh',
    'high',
    'medium',
    'low',
  ]);
});

test('differentiates Mythos preview, Mythos 5.2 and Mythos 5.1 pricing tiers', () => {
  expect(resolveModelPricing('claude-mythos-preview')).toEqual({
    inputPerM: 25,
    outputPerM: 125,
    cacheWritePerM: 31.25,
    cacheReadPerM: 2.5,
  });
  expect(resolveModelPricing('claude-mythos-5-2')).toEqual({
    inputPerM: 8,
    outputPerM: 40,
    cacheWritePerM: 10,
    cacheReadPerM: 0.2,
  });
  expect(resolveModelPricing('claude-mythos-5-1')).toEqual({
    inputPerM: 10,
    outputPerM: 50,
    cacheWritePerM: 12.5,
    cacheReadPerM: 0.25,
  });
});

test('formatUsagePeakBucketLabel extracts HH:mm cleanly across named-timezone hourly, legacy hourly and daily keys', () => {
  expect(formatUsagePeakBucketLabel('2026-11-10T14:00-05:00', true)).toBe('14:00');
  expect(formatUsagePeakBucketLabel('2026-04-05T01:30+10:30', true)).toBe('01:30');
  expect(formatUsagePeakBucketLabel('2026-11-10T09:00', true)).toBe('09:00');
  expect(formatUsagePeakBucketLabel('2026-11-10', false)).toBe('11-10');
});

test('summarizeSessionEfficiency computes avg session cost, turns and output across heavy, zero and legacy states', () => {
  expect(summarizeSessionEfficiency(null, null, 0)).toEqual({
    sessions: null,
    avgSessionCostUsd: null,
    avgTurnsPerSession: null,
    avgOutputPerSession: null,
    avgTokensPerSession: null,
  });

  const heavy = summarizeSessionEfficiency(
    {
      ...emptyUsage(),
      output_tokens: 62_600_000,
      total_tokens: 12_000_000_000,
      requests: 35_800,
      sessions: 159,
    },
    {sessions: 159, active_days: 32},
    4710.83,
  );
  expect(heavy.sessions).toBe(159);
  expect(formatUsdCost(heavy.avgSessionCostUsd!)).toBe('$29.63');
  expect(formatTurnsPerSession(heavy.avgTurnsPerSession!, 'zh')).toBe('225');
  expect(heavy.avgOutputPerSession).toBe(393_711);

  expect(formatTurnsPerSession(4.5, 'en')).toBe('4.5');
  expect(formatTurnsPerSession(10.0, 'en')).toBe('10');

  const zero = summarizeSessionEfficiency({...emptyUsage(), requests: 0, sessions: 0}, {sessions: 0, active_days: 0}, 0);
  expect(zero).toEqual({
    sessions: 0,
    avgSessionCostUsd: 0,
    avgTurnsPerSession: null,
    avgOutputPerSession: null,
    avgTokensPerSession: null,
  });

  const legacy = summarizeSessionEfficiency({...emptyUsage(), requests: 50, total_tokens: 5_000}, undefined, 1.25);
  expect(legacy).toEqual({
    sessions: null,
    avgSessionCostUsd: null,
    avgTurnsPerSession: null,
    avgOutputPerSession: null,
    avgTokensPerSession: null,
  });
});

test('estimateTotalsCostUsd supports extended pricing parity (1h cache write, Haiku 5.5 >100k, speed, geo, web search)', () => {
  // 1h cache write = 1.6x 5m write (Opus 5.6: $8/M vs $5/M)
  const opus1h = estimateTotalsCostUsd(
    {
      ...emptyUsage(),
      input_tokens: 1_000_000,
      cache_creation_tokens: 1_000_000,
      cache_creation_1h_tokens: 1_000_000,
      total_tokens: 2_000_000,
    },
    'claude-opus-5-6',
  );
  expect(opus1h.costUsd).toBeCloseTo(4 + 8, 4);

  // Haiku 5.5 >100k context jumps 5x ($0.50/$2.50/$0.625/$0.05)
  const haikuLong = estimateTotalsCostUsd(
    {
      ...emptyUsage(),
      input_tokens: 200_000,
      output_tokens: 100_000,
      total_tokens: 300_000,
    },
    'claude-haiku-5-5',
  );
  expect(haikuLong.costUsd).toBeCloseTo(0.10 + 0.25, 4);

  // Speed 2x (fast on Opus 5.6) + inference_geo=us 1.1x + 3 web_search requests ($0.03)
  const extended = estimateTotalsCostUsd(
    {
      ...emptyUsage(),
      input_tokens: 1_000_000,
      total_tokens: 1_000_000,
      speed: 'fast',
      inference_geo: 'us',
      web_search_requests: 3,
    },
    'claude-opus-5-6',
  );
  expect(extended.costUsd).toBeCloseTo(4 * 2 * 1.1 + 0.03, 4);
});
