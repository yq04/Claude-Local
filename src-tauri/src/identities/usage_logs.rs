// [INPUT]: Private SQLite usage ledger (`usage.sqlite`), read-only identity catalog (`identities.sqlite`), and validated filter/sort/pagination parameters.
// [OUTPUT]: Paginated per-request telemetry (`usage_request_logs_read`) with millisecond timestamps, end-to-end duration, effective output TPS, API-equivalent USD cost & cache savings (Haiku 5.5 >100k long-context tier; ledger lacks 1h-write/geo/web-search fields), filtered aggregate KPIs (weighted TPS, avg/P95 duration) and dynamic filter option lists (retaining 100% of banned-account request logs with `banned` badge flag).
// [POS]: Read-only per-request log query child of identities::usage; never exposes raw prompts, paths, request IDs or credentials.
// [PROTOCOL]: Update this header and identities/CLAUDE.md when query parameters or response fields change.
use super::{
    attribution, identity_db_readonly, ingest_projects, live_account_key, named_end, named_start,
    now, offset_end, offset_start, open_ledger, parse_timezone, UsageAccount, USAGE_LOCK,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};
use tauri::Manager;

const MAX_SEARCH_CHARS: usize = 64;
const MIN_PAGE_SIZE: u32 = 10;
const MAX_PAGE_SIZE: u32 = 100;
const DEFAULT_PAGE_SIZE: u32 = 25;
/// Physical upper bound for valid per-request output TPS (tokens/sec). Any row whose
/// duration yields a higher rate reflects an interleaved/incomplete timing anchor and
/// is excluded from latency/TPS metrics rather than displaying corrupted spikes.
const MAX_SANE_TPS: f64 = 2_000.0;

#[derive(Clone, Debug, Serialize)]
pub struct RequestLogEntry {
    pub id: String,
    pub event_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_key: Option<String>,
    pub ts: u64,
    pub ts_ms: u64,
    pub ts_precise: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_plan: Option<String>,
    pub account_current: bool,
    pub model: String,
    pub effort: String,
    pub speed: String,
    pub stop_reason: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    pub estimated_cost_usd: f64,
    pub cache_savings_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_hit_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tps: Option<f64>,
    pub tool_count: u32,
    pub sidechain: bool,
    pub source_kind: String,
    pub weak: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RequestLogsSummary {
    pub total_requests: u64,
    pub total_tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_cost_usd: f64,
    pub total_cache_savings_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_tokens: Option<f64>,
    pub timed_requests: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p95_duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_tps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peak_tps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overall_cache_hit_rate: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RequestLogsAccountOption {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    pub current: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub banned: bool,
    pub requests: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RequestLogsSnapshot {
    pub generated_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracking_since: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    pub total_count: u64,
    pub page: u32,
    pub page_size: u32,
    pub summary: RequestLogsSummary,
    pub items: Vec<RequestLogEntry>,
    pub available_accounts: Vec<RequestLogsAccountOption>,
    pub available_models: Vec<String>,
    pub available_efforts: Vec<String>,
    pub has_unattributed: bool,
    pub unattributed_count: u64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub(in crate::identities) struct RequestLogsQuery<'a> {
    pub period: &'a str,
    pub account_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub source_filter: Option<&'a str>,
    pub session_key: Option<&'a str>,
    pub search: Option<&'a str>,
    pub sort_by: &'a str,
    pub sort_desc: bool,
    pub page: u32,
    pub page_size: u32,
    pub offset_minutes: i32,
    pub timezone: Option<&'a str>,
}

/// Single-source Anthropic API per-1M-token USD pricing backed by `crate::generated_specs`.
pub(in crate::identities) fn resolve_model_pricing_for_input(
    model: &str,
    total_input_tokens: f64,
) -> (f64, f64, f64, f64) {
    let lower = model.to_ascii_lowercase();
    let tier = crate::generated_specs::MODEL_PRICING_TIERS
        .iter()
        .find(|t| {
            let name_ok = t.match_substrings.is_empty()
                || t.match_substrings.iter().any(|sub| lower.contains(sub));
            let min_ok = t
                .min_total_input_exclusive
                .is_none_or(|min_v| total_input_tokens > min_v);
            let max_ok = t
                .max_total_input
                .is_none_or(|max_v| total_input_tokens <= max_v);
            name_ok && min_ok && max_ok
        })
        .unwrap_or_else(|| {
            crate::generated_specs::MODEL_PRICING_TIERS
                .last()
                .expect("MODEL_PRICING_TIERS must not be empty")
        });
    (
        tier.input_per_m,
        tier.output_per_m,
        tier.cache_write_5m_per_m,
        tier.cache_read_per_m,
    )
}

#[cfg(test)]
pub(in crate::identities) fn resolve_model_pricing(model: &str) -> (f64, f64, f64, f64) {
    resolve_model_pricing_for_input(model, 0.0)
}

pub(in crate::identities) fn speed_cost_multiplier(model: &str, speed: &str) -> f64 {
    let m = model.to_ascii_lowercase();
    let sp = speed.trim().to_ascii_lowercase();
    crate::generated_specs::SPEED_MULTIPLIERS
        .iter()
        .find(|r| r.speed == sp && r.match_substrings.iter().any(|sub| m.contains(sub)))
        .map_or(1.0, |r| r.multiplier)
}

/// Haiku 5.5 switches to its long-context tier once one request's total input
/// (`input + cache creation + cache read`) exceeds this many tokens.
const HAIKU_5_5_LONG_CONTEXT_INPUT: u64 =
    crate::generated_specs::HAIKU_5_5_LONG_CONTEXT_THRESHOLD_TOKENS as u64;

/// Per-request USD estimate aligned with `profile/local_usage.rs::estimate_turn_cost_usd` and
/// `crate::generated_specs::MODEL_PRICING_TIERS` where the ledger schema allows it.
///
/// Known, intentional gaps (no ledger schema migration in this phase): the `events` table stores
/// only a combined cache-creation count, so every cache write is priced at the 5-minute rate
/// (no 1-hour write premium); it has no `inference_geo` column, so the 1.1x US-only inference
/// multiplier is not applied; and it has no `server_tool_use.web_search_requests` count, so the
/// $0.01-per-search surcharge is omitted. Estimates can therefore be lower than the live HUD.
pub(in crate::identities) fn estimate_request_cost(
    model: &str,
    input: u64,
    output: u64,
    creation: u64,
    cache_read: u64,
    speed: &str,
) -> (f64, f64) {
    let total_input = input.saturating_add(creation).saturating_add(cache_read);
    let (p_in, p_out, p_write, p_read) =
        resolve_model_pricing_for_input(model, total_input as f64);
    let mult = speed_cost_multiplier(model, speed);
    let cost = ((input as f64 * p_in
        + output as f64 * p_out
        + creation as f64 * p_write
        + cache_read as f64 * p_read)
        / 1_000_000.0)
        * mult;
    let savings = ((cache_read as f64 * (p_in - p_read).max(0.0)) / 1_000_000.0) * mult;
    (cost, savings)
}

fn compute_tps(output_tokens: u64, duration_ms: Option<u64>) -> Option<f64> {
    let ms = duration_ms?;
    if output_tokens == 0 || ms < 100 {
        return None;
    }
    let val = output_tokens as f64 / (ms as f64 / 1000.0);
    (val.is_finite() && val <= MAX_SANE_TPS).then(|| (val * 10.0).round() / 10.0)
}

fn sanitize_duration_ms(output_tokens: u64, duration_ms: Option<u64>) -> Option<u64> {
    let ms = duration_ms?;
    if ms == 0 {
        return None;
    }
    if output_tokens > 0 {
        let raw_tps = output_tokens as f64 / (ms as f64 / 1000.0);
        if !raw_tps.is_finite() || raw_tps > MAX_SANE_TPS {
            return None;
        }
    }
    Some(ms)
}

fn compute_cache_hit(input: u64, creation: u64, cache_read: u64) -> Option<f64> {
    let denom = input.saturating_add(creation).saturating_add(cache_read);
    if denom == 0 {
        None
    } else {
        Some(cache_read as f64 / denom as f64)
    }
}

fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// SQLite cost expression mirroring `estimate_request_cost` (model tier, Haiku 5.5 >100k
/// long-context tier, and speed multiplier) so `ORDER BY cost LIMIT/OFFSET` runs in SQL.
fn sql_cost_expr() -> &'static str {
    "((CASE \
        WHEN LOWER(model) LIKE '%haiku%' THEN \
            CASE \
                WHEN (LOWER(model) LIKE '%haiku-5-5%' OR LOWER(model) LIKE '%haiku-5.5%') \
                     AND (MAX(input,0)+MAX(creation,0)+MAX(cache_read,0)) > 100000 \
                    THEN MAX(input,0)*0.50 + MAX(output,0)*2.50 + MAX(creation,0)*0.625 + MAX(cache_read,0)*0.05 \
                WHEN LOWER(model) LIKE '%haiku-5-5%' OR LOWER(model) LIKE '%haiku-5.5%' \
                    THEN MAX(input,0)*0.10 + MAX(output,0)*0.50 + MAX(creation,0)*0.125 + MAX(cache_read,0)*0.01 \
                WHEN LOWER(model) LIKE '%3-5-haiku%' OR LOWER(model) LIKE '%3.5-haiku%' \
                    THEN MAX(input,0)*0.80 + MAX(output,0)*4.00 + MAX(creation,0)*1.00 + MAX(cache_read,0)*0.08 \
                ELSE MAX(input,0)*1.00 + MAX(output,0)*5.00 + MAX(creation,0)*1.25 + MAX(cache_read,0)*0.10 \
            END \
        WHEN LOWER(model) LIKE '%opus%' THEN \
            CASE \
                WHEN LOWER(model) LIKE '%opus-5-6%' OR LOWER(model) LIKE '%opus-5.6%' \
                     OR LOWER(model) LIKE '%opus-5-5%' OR LOWER(model) LIKE '%opus-5.5%' \
                    THEN MAX(input,0)*4.00 + MAX(output,0)*20.00 + MAX(creation,0)*5.00 + MAX(cache_read,0)*0.20 \
                WHEN LOWER(model) LIKE '%opus-4-5%' OR LOWER(model) LIKE '%opus-4.5%' \
                     OR LOWER(model) LIKE '%opus-4-6%' OR LOWER(model) LIKE '%opus-4.6%' \
                     OR LOWER(model) LIKE '%opus-4-7%' OR LOWER(model) LIKE '%opus-4.7%' \
                     OR LOWER(model) LIKE '%opus-4-8%' OR LOWER(model) LIKE '%opus-4.8%' \
                     OR LOWER(model) LIKE '%opus-5%' \
                    THEN MAX(input,0)*5.00 + MAX(output,0)*25.00 + MAX(creation,0)*6.25 + MAX(cache_read,0)*0.50 \
                ELSE MAX(input,0)*15.00 + MAX(output,0)*75.00 + MAX(creation,0)*18.75 + MAX(cache_read,0)*1.50 \
            END \
        WHEN LOWER(model) LIKE '%fable%' OR LOWER(model) LIKE '%mythos%' THEN \
            CASE \
                WHEN LOWER(model) LIKE '%mythos-preview%' \
                    THEN MAX(input,0)*25.00 + MAX(output,0)*125.00 + MAX(creation,0)*31.25 + MAX(cache_read,0)*2.50 \
                WHEN LOWER(model) LIKE '%fable-5-2%' OR LOWER(model) LIKE '%fable-5.2%' \
                     OR LOWER(model) LIKE '%mythos-5-2%' OR LOWER(model) LIKE '%mythos-5.2%' \
                    THEN MAX(input,0)*8.00 + MAX(output,0)*40.00 + MAX(creation,0)*10.00 + MAX(cache_read,0)*0.20 \
                WHEN LOWER(model) LIKE '%fable-5-1%' OR LOWER(model) LIKE '%fable-5.1%' \
                     OR LOWER(model) LIKE '%mythos-5-1%' OR LOWER(model) LIKE '%mythos-5.1%' \
                    THEN MAX(input,0)*10.00 + MAX(output,0)*50.00 + MAX(creation,0)*12.50 + MAX(cache_read,0)*0.25 \
                ELSE MAX(input,0)*10.00 + MAX(output,0)*50.00 + MAX(creation,0)*12.50 + MAX(cache_read,0)*1.00 \
            END \
        WHEN LOWER(model) LIKE '%sonnet-5-6%' OR LOWER(model) LIKE '%sonnet-5.6%' \
             OR LOWER(model) LIKE '%sonnet-5-5%' OR LOWER(model) LIKE '%sonnet-5.5%' \
            THEN MAX(input,0)*2.00 + MAX(output,0)*10.00 + MAX(creation,0)*2.50 + MAX(cache_read,0)*0.10 \
        WHEN LOWER(model) LIKE '%sonnet-5%' \
            THEN MAX(input,0)*2.00 + MAX(output,0)*10.00 + MAX(creation,0)*2.50 + MAX(cache_read,0)*0.20 \
        ELSE MAX(input,0)*3.00 + MAX(output,0)*15.00 + MAX(creation,0)*3.75 + MAX(cache_read,0)*0.30 \
    END) / 1000000.0) * (CASE \
        WHEN COALESCE(speed,'') = 'ultrafast' AND (LOWER(model) LIKE '%fable-5-2%' OR LOWER(model) LIKE '%fable-5.2%') THEN 4.0 \
        WHEN COALESCE(speed,'') = 'fast' AND (LOWER(model) LIKE '%fable-5-2%' OR LOWER(model) LIKE '%fable-5.2%' OR LOWER(model) LIKE '%opus-4-8%' OR LOWER(model) LIKE '%opus-4.8%' OR LOWER(model) LIKE '%opus-5%') THEN 2.0 \
        WHEN COALESCE(speed,'') = 'fast' AND (LOWER(model) LIKE '%opus-4-6%' OR LOWER(model) LIKE '%opus-4.6%' OR LOWER(model) LIKE '%opus-4-7%' OR LOWER(model) LIKE '%opus-4.7%') THEN 6.0 \
        ELSE 1.0 \
    END)"
}

struct AccountMeta {
    by_id: HashMap<String, (UsageAccount, Option<String>)>,
    key_to_id: HashMap<String, String>,
    fallback_id: Option<String>,
    fallback_before: Option<u64>,
}

fn resolve_account_meta(
    conn: &Connection,
    vault: &Path,
    home: &Path,
    snapshot_now: u64,
) -> AccountMeta {
    let db = identity_db_readonly(vault).ok();
    let active = db.as_ref().and_then(|d| {
        d.query_row("SELECT value FROM state WHERE key='active'", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .ok()
        .flatten()
    });
    let live = live_account_key(vault, home);
    let current = db
        .as_ref()
        .and_then(|d| {
            live.as_ref().and_then(|key| {
                d.query_row(
                    "SELECT id FROM identities WHERE account_key=?1 AND empty=0",
                    [key],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .ok()
                .flatten()
            })
        })
        .filter(|id| active.as_deref() == Some(id));

    let mut account_map: HashMap<String, UsageAccount> = HashMap::new();
    let mut key_to_id: HashMap<String, String> = HashMap::new();
    let mut summaries: HashMap<String, Value> = HashMap::new();

    if let Some(db) = db.as_ref() {
        if let Ok(mut q) = db.prepare("SELECT id,summary FROM identity_summaries") {
            if let Ok(rows) =
                q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for row in rows.flatten() {
                    if let Ok(v) = serde_json::from_str::<Value>(&row.1) {
                        summaries.insert(row.0, v);
                    }
                }
            }
        }
        if let Ok(mut q) = db.prepare(
            "SELECT id,name,account_key FROM identities WHERE empty=0 ORDER BY saved_at DESC,id",
        ) {
            if let Ok(rows) = q.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            }) {
                for (id, name, key) in rows.flatten() {
                    let email = summaries
                        .get(&id)
                        .and_then(|v| v.get("email"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let account = UsageAccount {
                        id: id.clone(),
                        name,
                        email,
                        current: current.as_deref() == Some(&id),
                        totals: Default::default(),
                    };
                    if let Some(key) = key.filter(|k| !k.is_empty()) {
                        key_to_id.entry(key.clone()).or_insert(id);
                        account_map.entry(key).or_insert(account);
                    }
                }
            }
        }
    }
    attribution::append_registry(conn, live.as_deref(), &mut account_map, &mut key_to_id);

    let manual_subs = crate::identities::subscription::read_store(vault);
    let ledger_root = crate::identities::profile::read_ledger_root(vault);
    let web_metadata_root = crate::identities::online::read_metadata_root(vault);

    let mut by_id: HashMap<String, (UsageAccount, Option<String>)> = HashMap::new();
    for acc in account_map.into_values() {
        let plan = summaries.get(&acc.id).and_then(|val| {
            let mut sum: crate::identities::profile::Summary =
                serde_json::from_value(val.clone()).ok()?;
            crate::identities::profile::apply_parsed_ledger_to_summary(
                ledger_root.as_ref(),
                &mut sum,
                0,
                snapshot_now,
            );
            crate::identities::online::apply_parsed_metadata(
                web_metadata_root.as_ref(),
                sum.quota_identity.as_deref(),
                &mut sum.web,
            );
            crate::identities::profile::apply_web_plan_tier(&mut sum.plan, &sum.web);
            crate::identities::profile::enforce_plan_quota_limits(
                sum.plan.as_deref(),
                &mut sum.quota_no_5h_limit,
            );
            let mut dummy_exp = None;
            crate::identities::subscription::apply_manual_with_plan(
                &manual_subs,
                sum.quota_identity.as_deref(),
                Some(acc.id.as_str()),
                &mut sum.plan,
                &mut sum.quota_no_5h_limit,
                &mut sum.web,
                &mut dummy_exp,
            );
            sum.plan
        });
        by_id.insert(acc.id.clone(), (acc, plan));
    }

    let saved_fallback: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='fallback_account_id'",
            [],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
        .filter(|id| by_id.contains_key(id));
    let fallback_before =
        attribution::fallback_before(conn, saved_fallback.is_some()).unwrap_or(None);

    AccountMeta {
        by_id,
        key_to_id,
        fallback_id: saved_fallback,
        fallback_before,
    }
}

pub(in crate::identities) fn read_request_logs_at(
    vault: &Path,
    home: &Path,
    query: &RequestLogsQuery<'_>,
    snapshot_now: u64,
) -> Result<RequestLogsSnapshot, String> {
    let tz = parse_timezone(query.timezone)?;
    offset_start(query.period, snapshot_now, query.offset_minutes)?;
    let start = match tz {
        Some(timezone) => named_start(query.period, snapshot_now, timezone)?,
        None => offset_start(query.period, snapshot_now, query.offset_minutes)?,
    };
    let end = match tz {
        Some(timezone) => named_end(query.period, snapshot_now, timezone)?,
        None => offset_end(query.period, snapshot_now, query.offset_minutes),
    };

    let ledger_path = vault.join("usage.sqlite");
    let mut warnings = Vec::new();
    let conn = open_ledger(&ledger_path)?;
    ingest_projects(&conn, vault, home, snapshot_now, &mut warnings);

    let tracking_since: Option<u64> = conn
        .query_row(
            "SELECT value FROM meta WHERE key='tracking_since'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok());

    let AccountMeta {
        by_id: accounts_by_id,
        key_to_id,
        fallback_id,
        fallback_before,
    } = resolve_account_meta(&conn, vault, home, snapshot_now);

    let ts_from = start.unwrap_or(0).min(i64::MAX as u64) as i64;
    let ts_to = end
        .map(|e| e.saturating_sub(1))
        .unwrap_or(snapshot_now)
        .min(snapshot_now)
        .min(i64::MAX as u64) as i64;

    // 1. Collect period-wide filter options & weak-id flag via lightweight SQLite GROUP BY
    //    queries (O(#distinct models/efforts/accounts), never loading every event row).
    let mut available_models = BTreeSet::new();
    let mut available_efforts = BTreeSet::new();
    let mut account_counts: HashMap<String, u64> = HashMap::new();
    let mut has_unattributed = false;
    let mut unattributed_count: u64 = 0;

    if let Ok(mut q) = conn.prepare(
        "SELECT model FROM events WHERE ts>=?1 AND ts<=?2 GROUP BY model ORDER BY model ASC",
    ) {
        if let Ok(rows) = q.query_map(params![ts_from, ts_to], |r| r.get::<_, String>(0)) {
            for m in rows.flatten() {
                available_models.insert(m);
            }
        }
    }
    if let Ok(mut q) = conn.prepare(
        "SELECT effort FROM events WHERE ts>=?1 AND ts<=?2 AND effort!='' GROUP BY effort ORDER BY effort ASC",
    ) {
        if let Ok(rows) = q.query_map(params![ts_from, ts_to], |r| r.get::<_, String>(0)) {
            for ef in rows.flatten() {
                available_efforts.insert(ef);
            }
        }
    }
    let fb_before_i64 = fallback_before.map(|v| v.min(i64::MAX as u64) as i64);
    if let Ok(mut q) = conn.prepare(
        "SELECT COALESCE(account_key,''), CASE WHEN (?3 IS NOT NULL AND ts <= ?3) THEN 1 ELSE 0 END, COUNT(*) \
         FROM events WHERE ts>=?1 AND ts<=?2 GROUP BY 1, 2",
    ) {
        if let Ok(rows) = q.query_map(params![ts_from, ts_to, fb_before_i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? != 0,
                r.get::<_, i64>(2)?.max(0) as u64,
            ))
        }) {
            for (owner, before_fb, cnt) in rows.flatten() {
                let resolved = key_to_id
                    .get(&owner)
                    .cloned()
                    .or_else(|| if before_fb { fallback_id.clone() } else { None });
                if let Some(aid) = resolved {
                    *account_counts.entry(aid).or_insert(0) += cnt;
                } else {
                    has_unattributed = true;
                    unattributed_count = unattributed_count.saturating_add(cnt);
                }
            }
        }
    }
    let has_weak: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM events WHERE weak=1 AND ts>=?1 AND ts<=?2)",
            params![ts_from, ts_to],
            |r| r.get(0),
        )
        .unwrap_or(false);

    // 2. Build parameterized WHERE clause matching the exact legacy filter semantics.
    let mut where_parts: Vec<String> = vec!["ts>=? AND ts<=?".into()];
    let mut bind_vals: Vec<rusqlite::types::Value> = vec![ts_from.into(), ts_to.into()];

    let all_known_keys: Vec<String> = key_to_id.keys().cloned().collect();
    let push_in_keys = |expr: &str,
                        keys: &[String],
                        parts: &mut Vec<String>,
                        binds: &mut Vec<rusqlite::types::Value>,
                        negated: bool| {
        if keys.is_empty() {
            if negated {
                parts.push("1=1".into());
            } else {
                parts.push("1=0".into());
            }
            return;
        }
        let ph = vec!["?"; keys.len()].join(",");
        if negated {
            parts.push(format!("{expr} NOT IN ({ph})"));
        } else {
            parts.push(format!("{expr} IN ({ph})"));
        }
        for k in keys {
            binds.push(k.clone().into());
        }
    };

    if let Some(filter_acc) = query.account_id {
        match filter_acc {
            "unattributed" => {
                if !all_known_keys.is_empty() {
                    let ph = vec!["?"; all_known_keys.len()].join(",");
                    for k in &all_known_keys {
                        bind_vals.push(k.clone().into());
                    }
                    if let (Some(_), Some(fb_ts)) = (fallback_id.as_ref(), fb_before_i64) {
                        where_parts.push(format!(
                            "(COALESCE(account_key,'') NOT IN ({ph}) AND ts > ?)"
                        ));
                        bind_vals.push(fb_ts.into());
                    } else {
                        where_parts.push(format!("COALESCE(account_key,'') NOT IN ({ph})"));
                    }
                } else if let (Some(_), Some(fb_ts)) = (fallback_id.as_ref(), fb_before_i64) {
                    where_parts.push("ts > ?".into());
                    bind_vals.push(fb_ts.into());
                }
            }
            target => {
                let target_keys: Vec<String> = key_to_id
                    .iter()
                    .filter(|(_, v)| v.as_str() == target)
                    .map(|(k, _)| k.clone())
                    .collect();
                let is_fb = fallback_id.as_deref() == Some(target) && fb_before_i64.is_some();
                if is_fb {
                    let fb_ts = fb_before_i64.unwrap();
                    let mut sub = Vec::new();
                    if !target_keys.is_empty() {
                        let ph = vec!["?"; target_keys.len()].join(",");
                        sub.push(format!("COALESCE(account_key,'') IN ({ph})"));
                        for k in &target_keys {
                            bind_vals.push(k.clone().into());
                        }
                    }
                    if !all_known_keys.is_empty() {
                        let ph = vec!["?"; all_known_keys.len()].join(",");
                        sub.push(format!(
                            "(COALESCE(account_key,'') NOT IN ({ph}) AND ts <= ?)"
                        ));
                        for k in &all_known_keys {
                            bind_vals.push(k.clone().into());
                        }
                        bind_vals.push(fb_ts.into());
                    } else {
                        sub.push("ts <= ?".into());
                        bind_vals.push(fb_ts.into());
                    }
                    where_parts.push(format!("({})", sub.join(" OR ")));
                } else {
                    push_in_keys(
                        "COALESCE(account_key,'')",
                        &target_keys,
                        &mut where_parts,
                        &mut bind_vals,
                        false,
                    );
                }
            }
        }
    }

    if let Some(mf) = query
        .model
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all")
    {
        where_parts.push("LOWER(model) = ?".into());
        bind_vals.push(mf.into());
    }
    if let Some(ef) = query
        .effort
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all")
    {
        if ef == "none" {
            where_parts.push("COALESCE(effort,'') = ''".into());
        } else {
            where_parts.push("LOWER(COALESCE(effort,'')) = ?".into());
            bind_vals.push(ef.into());
        }
    }
    if let Some(sf) = query
        .source_filter
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all")
    {
        match sf.as_str() {
            "main" => where_parts.push("(sidechain = 0 AND COALESCE(source_kind,'main') != 'slot')".into()),
            "subagent" => where_parts.push("sidechain != 0".into()),
            "slot" => where_parts.push("COALESCE(source_kind,'main') = 'slot'".into()),
            _ => {}
        }
    }
    if let Some(sp) = query
        .session_key
        .map(|s| s.trim().trim_start_matches('#').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        where_parts.push("LOWER(COALESCE(session_key,'')) LIKE ? ESCAPE '\\'".into());
        bind_vals.push(format!("{}%", escape_like(&sp)).into());
    }
    if let Some(needle) = query
        .search
        .map(|s| s.trim().trim_start_matches('#').to_lowercase())
        .filter(|s| !s.is_empty())
    {
        let escaped = escape_like(&needle);
        let prefix_pat = format!("{escaped}%");
        let contains_pat = format!("%{escaped}%");
        let mut or_parts = vec![
            "LOWER(event_key) LIKE ? ESCAPE '\\'".to_string(),
            "LOWER(COALESCE(session_key,'')) LIKE ? ESCAPE '\\'".to_string(),
            "LOWER(model) LIKE ? ESCAPE '\\'".to_string(),
            "LOWER(COALESCE(effort,'')) LIKE ? ESCAPE '\\'".to_string(),
            "LOWER(COALESCE(stop_reason,'')) LIKE ? ESCAPE '\\'".to_string(),
            "LOWER(COALESCE(speed,'')) LIKE ? ESCAPE '\\'".to_string(),
        ];
        bind_vals.push(prefix_pat.clone().into());
        bind_vals.push(prefix_pat.into());
        bind_vals.push(contains_pat.clone().into());
        bind_vals.push(contains_pat.clone().into());
        bind_vals.push(contains_pat.clone().into());
        bind_vals.push(contains_pat.into());

        // Account-name search uses Rust Unicode `to_lowercase()` so CJK/non-ASCII names match.
        let matching_account_ids: Vec<String> = accounts_by_id
            .iter()
            .filter(|(_, (acc, _))| acc.name.to_lowercase().contains(&needle))
            .map(|(id, _)| id.clone())
            .collect();
        let matching_keys: Vec<String> = key_to_id
            .iter()
            .filter(|(_, id)| matching_account_ids.iter().any(|m| m == *id))
            .map(|(k, _)| k.clone())
            .collect();
        if !matching_keys.is_empty() {
            let ph = vec!["?"; matching_keys.len()].join(",");
            or_parts.push(format!("COALESCE(account_key,'') IN ({ph})"));
            for k in &matching_keys {
                bind_vals.push(k.clone().into());
            }
        }
        if let (Some(fb_id), Some(fb_ts)) = (fallback_id.as_ref(), fb_before_i64) {
            if matching_account_ids.iter().any(|m| m == fb_id) {
                if !all_known_keys.is_empty() {
                    let ph = vec!["?"; all_known_keys.len()].join(",");
                    or_parts.push(format!(
                        "(COALESCE(account_key,'') NOT IN ({ph}) AND ts <= ?)"
                    ));
                    for k in &all_known_keys {
                        bind_vals.push(k.clone().into());
                    }
                    bind_vals.push(fb_ts.into());
                } else {
                    or_parts.push("ts <= ?".into());
                    bind_vals.push(fb_ts.into());
                }
            }
        }
        where_parts.push(format!("({})", or_parts.join(" OR ")));
    }
    let where_sql = where_parts.join(" AND ");

    // 3. Push KPI totals & USD cost aggregation down into SQLite `GROUP BY (model, speed, >100k)`.
    let mut summary = RequestLogsSummary::default();
    let agg_sql = format!(
        "SELECT model, COALESCE(speed,''), \
         CASE WHEN (MAX(input,0)+MAX(creation,0)+MAX(cache_read,0)) > {HAIKU_5_5_LONG_CONTEXT_INPUT} THEN 1 ELSE 0 END, \
         COUNT(*), SUM(MAX(input,0)), SUM(MAX(output,0)), SUM(MAX(creation,0)), SUM(MAX(cache_read,0)) \
         FROM events WHERE {where_sql} GROUP BY 1, 2, 3"
    );
    {
        let mut agg_stmt = conn
            .prepare(&agg_sql)
            .map_err(|_| "usage ledger unavailable")?;
        let agg_rows = agg_stmt
            .query_map(rusqlite::params_from_iter(bind_vals.iter()), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get::<_, i64>(3)?.max(0) as u64,
                    r.get::<_, i64>(4)?.max(0) as u64,
                    r.get::<_, i64>(5)?.max(0) as u64,
                    r.get::<_, i64>(6)?.max(0) as u64,
                    r.get::<_, i64>(7)?.max(0) as u64,
                ))
            })
            .map_err(|_| "usage ledger unavailable")?;
        for (model, speed, is_long_ctx, cnt, sum_in, sum_out, sum_cr, sum_rd) in agg_rows.flatten()
        {
            let synthetic_total_input = if is_long_ctx {
                crate::generated_specs::HAIKU_5_5_LONG_CONTEXT_THRESHOLD_TOKENS + 1.0
            } else {
                0.0
            };
            let (p_in, p_out, p_write, p_read) =
                resolve_model_pricing_for_input(&model, synthetic_total_input);
            let mult = speed_cost_multiplier(&model, &speed);
            let grp_cost = ((sum_in as f64 * p_in
                + sum_out as f64 * p_out
                + sum_cr as f64 * p_write
                + sum_rd as f64 * p_read)
                / 1_000_000.0)
                * mult;
            let grp_savings = ((sum_rd as f64 * (p_in - p_read).max(0.0)) / 1_000_000.0) * mult;
            summary.total_requests = summary.total_requests.saturating_add(cnt);
            summary.input_tokens = summary.input_tokens.saturating_add(sum_in);
            summary.output_tokens = summary.output_tokens.saturating_add(sum_out);
            summary.cache_creation_tokens = summary.cache_creation_tokens.saturating_add(sum_cr);
            summary.cache_read_tokens = summary.cache_read_tokens.saturating_add(sum_rd);
            summary.total_tokens = summary
                .total_tokens
                .saturating_add(sum_in)
                .saturating_add(sum_out)
                .saturating_add(sum_cr)
                .saturating_add(sum_rd);
            summary.total_cost_usd += grp_cost;
            summary.total_cache_savings_usd += grp_savings;
        }
    }
    if summary.total_requests > 0 {
        summary.avg_cost_usd = Some(summary.total_cost_usd / summary.total_requests as f64);
        summary.avg_tokens = Some(summary.total_tokens as f64 / summary.total_requests as f64);
    }
    summary.overall_cache_hit_rate = compute_cache_hit(
        summary.input_tokens,
        summary.cache_creation_tokens,
        summary.cache_read_tokens,
    );

    // 4. Push duration & TPS KPIs (sane duration/TPS filter + exact P95 via LIMIT 1 OFFSET).
    let sane_dur_cond = "duration_ms IS NOT NULL AND duration_ms > 0 AND (MAX(output,0) = 0 OR (CAST(MAX(output,0) AS REAL) * 1000.0 / duration_ms) <= 2000.0)";
    let dur_sql = format!(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0), \
         COALESCE(SUM(CASE WHEN MAX(output,0) > 0 AND duration_ms >= 100 THEN MAX(output,0) ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN MAX(output,0) > 0 AND duration_ms >= 100 THEN duration_ms ELSE 0 END), 0), \
         MAX(CASE WHEN MAX(output,0) > 0 AND duration_ms >= 100 THEN CAST(MAX(output,0) AS REAL) * 1000.0 / duration_ms ELSE NULL END) \
         FROM events WHERE {where_sql} AND {sane_dur_cond}"
    );
    if let Ok((timed_cnt, sum_dur_ms, timed_out_sum, timed_dur_sum, peak_raw)) = conn.query_row(
        &dur_sql,
        rusqlite::params_from_iter(bind_vals.iter()),
        |r| {
            Ok((
                r.get::<_, i64>(0)?.max(0) as u64,
                r.get::<_, i64>(1)?.max(0) as u64,
                r.get::<_, i64>(2)?.max(0) as u64,
                r.get::<_, i64>(3)?.max(0) as u64,
                r.get::<_, Option<f64>>(4)?,
            ))
        },
    ) {
        if timed_cnt > 0 {
            summary.timed_requests = timed_cnt;
            summary.avg_duration_ms = Some(sum_dur_ms / timed_cnt);
            let p95_idx = ((timed_cnt as f64 * 0.95).ceil() as u64)
                .saturating_sub(1)
                .min(timed_cnt - 1);
            let p95_sql = format!(
                "SELECT duration_ms FROM events WHERE {where_sql} AND {sane_dur_cond} \
                 ORDER BY duration_ms ASC LIMIT 1 OFFSET {p95_idx}"
            );
            summary.p95_duration_ms = conn
                .query_row(&p95_sql, rusqlite::params_from_iter(bind_vals.iter()), |r| {
                    Ok(r.get::<_, i64>(0)?.max(0) as u64)
                })
                .ok();
        }
        if timed_out_sum > 0 && timed_dur_sum >= 100 {
            let weighted = timed_out_sum as f64 / (timed_dur_sum as f64 / 1000.0);
            if weighted.is_finite() {
                summary.avg_tps = Some((weighted * 10.0).round() / 10.0);
            }
        }
        if let Some(p) = peak_raw.filter(|v| v.is_finite() && *v <= MAX_SANE_TPS) {
            summary.peak_tps = Some((p * 10.0).round() / 10.0);
        }
    }

    // 5. Paginated page query with SQL ORDER BY + LIMIT/OFFSET (O(page_size) memory).
    let total_count = summary.total_requests;
    let page_size = query.page_size.clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE);
    let total_pages = total_count.div_ceil(page_size as u64).max(1) as u32;
    let page = query.page.clamp(1, total_pages);
    let offset = (page.saturating_sub(1) as u64).saturating_mul(page_size as u64);

    let dir = if query.sort_desc { "DESC" } else { "ASC" };
    let ts_ms_expr = "COALESCE(ts_ms, ts * 1000)";
    let total_tok_expr = "(MAX(input,0)+MAX(output,0)+MAX(creation,0)+MAX(cache_read,0))";
    let denom_expr = "(MAX(input,0)+MAX(creation,0)+MAX(cache_read,0))";
    let tps_valid_expr = format!("({sane_dur_cond} AND MAX(output,0) > 0 AND duration_ms >= 100)");
    let tps_val_expr = "(ROUND((CAST(MAX(output,0) AS REAL) * 1000.0 / duration_ms) * 10.0) / 10.0)";
    let order_sql = match query.sort_by {
        "tokens" => format!("{total_tok_expr} {dir}, {ts_ms_expr} DESC, event_key DESC"),
        "output" => format!("MAX(output,0) {dir}, {ts_ms_expr} DESC, event_key DESC"),
        "cost" => format!("({}) {dir}, {ts_ms_expr} DESC, event_key DESC", sql_cost_expr()),
        "tps" => format!(
            "(CASE WHEN {tps_valid_expr} THEN 0 ELSE 1 END) ASC, \
             (CASE WHEN {tps_valid_expr} THEN {tps_val_expr} ELSE NULL END) {dir}, \
             {ts_ms_expr} DESC, event_key DESC"
        ),
        "duration" => format!(
            "(CASE WHEN {sane_dur_cond} THEN 0 ELSE 1 END) ASC, \
             (CASE WHEN {sane_dur_cond} THEN duration_ms ELSE NULL END) {dir}, \
             {ts_ms_expr} DESC, event_key DESC"
        ),
        "cache_hit" => format!(
            "(CASE WHEN {denom_expr} > 0 THEN 0 ELSE 1 END) ASC, \
             (CASE WHEN {denom_expr} > 0 THEN CAST(MAX(cache_read,0) AS REAL) / {denom_expr} ELSE NULL END) {dir}, \
             {ts_ms_expr} DESC, event_key DESC"
        ),
        _ => format!("{ts_ms_expr} {dir}, {ts_ms_expr} DESC, event_key DESC"),
    };

    let page_sql = format!(
        "SELECT event_key, session_key, ts, ts_ms, model, COALESCE(effort,''), \
         input, output, creation, cache_read, reasoning, COALESCE(account_key,''), \
         weak, sidechain, duration_ms, COALESCE(stop_reason,''), COALESCE(tool_count,0), \
         COALESCE(speed,''), COALESCE(source_kind,'main') \
         FROM events WHERE {where_sql} ORDER BY {order_sql} LIMIT ? OFFSET ?"
    );
    let mut page_binds = bind_vals;
    page_binds.push((page_size as i64).into());
    page_binds.push((offset as i64).into());

    let mut items: Vec<RequestLogEntry> = Vec::with_capacity(page_size as usize);
    {
        let mut stmt = conn
            .prepare(&page_sql)
            .map_err(|_| "usage ledger unavailable")?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(page_binds.iter()), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, i64>(2)?.max(0) as u64,
                    r.get::<_, Option<i64>>(3)?.map(|v| v.max(0) as u64),
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?.max(0) as u64,
                    r.get::<_, i64>(7)?.max(0) as u64,
                    r.get::<_, i64>(8)?.max(0) as u64,
                    r.get::<_, i64>(9)?.max(0) as u64,
                    r.get::<_, Option<i64>>(10)?.map(|v| v.max(0) as u64),
                    r.get::<_, String>(11)?,
                    r.get::<_, i64>(12)? != 0,
                    r.get::<_, i64>(13)? != 0,
                    r.get::<_, Option<i64>>(14)?.map(|v| v.max(0) as u64),
                    r.get::<_, String>(15)?,
                    r.get::<_, i64>(16)?.max(0) as u32,
                    r.get::<_, String>(17)?,
                    r.get::<_, String>(18)?,
                ))
            })
            .map_err(|_| "usage ledger unavailable")?;

        for (
            event_key,
            session_key,
            ts,
            ts_ms_opt,
            model,
            effort,
            input,
            output,
            creation,
            cache_read,
            reasoning,
            owner,
            weak,
            sidechain,
            duration_ms,
            stop_reason,
            tool_count,
            speed,
            source_kind,
        ) in rows.flatten()
        {
            let resolved_id = key_to_id.get(&owner).cloned().or_else(|| {
                fallback_before
                    .filter(|before| ts <= *before)
                    .and_then(|_| fallback_id.clone())
            });
            let acc_meta = resolved_id
                .as_deref()
                .and_then(|id| accounts_by_id.get(id));
            let total_tokens = input
                .saturating_add(output)
                .saturating_add(creation)
                .saturating_add(cache_read);
            let (estimated_cost_usd, cache_savings_usd) =
                estimate_request_cost(&model, input, output, creation, cache_read, &speed);
            let cache_hit_rate = compute_cache_hit(input, creation, cache_read);
            let duration_ms = sanitize_duration_ms(output, duration_ms);
            let tps = compute_tps(output, duration_ms);
            let ts_precise = ts_ms_opt.is_some();
            let ts_ms = ts_ms_opt.unwrap_or_else(|| ts.saturating_mul(1000));
            let short_id = event_key.chars().take(12).collect::<String>();

            items.push(RequestLogEntry {
                id: short_id,
                event_key,
                session_key,
                ts,
                ts_ms,
                ts_precise,
                account_id: resolved_id,
                account_name: acc_meta.map(|(a, _)| a.name.clone()),
                account_email: acc_meta.and_then(|(a, _)| a.email.clone()),
                account_plan: acc_meta.and_then(|(_, p)| p.clone()),
                account_current: acc_meta.is_some_and(|(a, _)| a.current),
                model,
                effort,
                speed,
                stop_reason,
                input_tokens: input,
                output_tokens: output,
                cache_creation_tokens: creation,
                cache_read_tokens: cache_read,
                total_tokens,
                reasoning_tokens: reasoning,
                estimated_cost_usd,
                cache_savings_usd,
                cache_hit_rate,
                duration_ms,
                tps,
                tool_count,
                sidechain,
                source_kind,
                weak,
            });
        }
    }

    let banned_ids = crate::identities::banned::load_ids(vault);
    let mut available_accounts: Vec<RequestLogsAccountOption> = accounts_by_id
        .into_values()
        .map(|(acc, plan)| {
            let banned = banned_ids.contains(&acc.id);
            RequestLogsAccountOption {
                requests: account_counts.get(&acc.id).copied().unwrap_or(0),
                id: acc.id,
                name: acc.name,
                email: acc.email,
                plan,
                current: acc.current,
                banned,
            }
        })
        .collect();
    available_accounts.sort_by(|a, b| {
        b.current
            .cmp(&a.current)
            .then_with(|| b.requests.cmp(&a.requests))
            .then_with(|| a.name.cmp(&b.name))
    });

    if has_weak {
        warnings.push("weak_ids".into());
    }
    if !warnings.is_empty() {
        warnings.sort();
        warnings.dedup();
    }

    Ok(RequestLogsSnapshot {
        generated_at: snapshot_now,
        tracking_since,
        timezone: tz.map(|t| t.name().to_string()),
        total_count,
        page,
        page_size,
        summary,
        items,
        available_accounts,
        available_models: available_models.into_iter().collect(),
        available_efforts: available_efforts.into_iter().collect(),
        has_unattributed,
        unattributed_count,
        warnings,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn usage_request_logs_read(
    app: tauri::AppHandle,
    period: String,
    account_id: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    source_filter: Option<String>,
    session_key: Option<String>,
    search: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
    page: Option<u32>,
    page_size: Option<u32>,
    offset_minutes: i32,
    timezone: Option<String>,
) -> Result<RequestLogsSnapshot, String> {
    parse_timezone(timezone.as_deref())?;
    if !(-840..=840).contains(&offset_minutes) {
        return Err("offset_minutes must be within ±840".into());
    }
    if !matches!(
        period.as_str(),
        "all" | "today" | "yesterday" | "week" | "month"
    ) {
        return Err("period must be all/today/yesterday/week/month".into());
    }
    if let Some(id) = account_id.as_deref() {
        if id != "unattributed" && !crate::identities::valid_id(id) {
            return Err("account_id is invalid".into());
        }
    }
    if let Some(sf) = source_filter.as_deref() {
        if !matches!(sf, "all" | "main" | "subagent" | "slot") {
            return Err("source_filter is invalid".into());
        }
    }
    if let Some(sk) = session_key.as_deref() {
        let trimmed = sk.trim().trim_start_matches('#');
        if !trimmed.is_empty()
            && (trimmed.len() > 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("session_key is invalid".into());
        }
    }
    let clean_search = search.map(|s| s.chars().take(MAX_SEARCH_CHARS).collect::<String>());
    let sort_field = match sort_by.as_deref().unwrap_or("time") {
        s @ ("time" | "tokens" | "output" | "cost" | "tps" | "duration" | "cache_hit") => {
            s.to_string()
        }
        _ => return Err("sort_by is invalid".into()),
    };
    let sort_desc = !matches!(sort_dir.as_deref(), Some("asc"));
    let page_num = page.unwrap_or(1).max(1);
    let size_num = page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE);

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vault = app
            .path()
            .app_data_dir()
            .map_err(|_| "usage ledger unavailable")?
            .join("identity-vault");
        let home = crate::cleaner::identity::root()?;
        let query = RequestLogsQuery {
            period: &period,
            account_id: account_id.as_deref(),
            model: model.as_deref(),
            effort: effort.as_deref(),
            source_filter: source_filter.as_deref(),
            session_key: session_key.as_deref(),
            search: clean_search.as_deref(),
            sort_by: &sort_field,
            sort_desc,
            page: page_num,
            page_size: size_num,
            offset_minutes,
            timezone: timezone.as_deref(),
        };
        read_request_logs_at(&vault, &home, &query, now())
    })
    .await
    .map_err(|_| "usage request logs worker interrupted".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(tag: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "cl-usage-logs-sql-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let vault = root.join("identity-vault");
        let home = root.join("home");
        fs::create_dir_all(&vault).unwrap();
        fs::create_dir_all(&home).unwrap();
        (root, vault, home)
    }

    fn base_query<'a>() -> RequestLogsQuery<'a> {
        RequestLogsQuery {
            period: "all",
            account_id: None,
            model: None,
            effort: None,
            source_filter: None,
            session_key: None,
            search: None,
            sort_by: "time",
            sort_desc: true,
            page: 1,
            page_size: 10,
            offset_minutes: 0,
            timezone: None,
        }
    }

    #[test]
    fn sql_pushdown_pagination_filters_sorts_and_kpis_match_expected() {
        let (root, vault, home) = fixture("parity");
        let conn = open_ledger(&vault.join("usage.sqlite")).unwrap();
        let snap_now = 1_700_000_500u64;

        // Seed 14 diverse rows across models, speeds, efforts, sources, durations (including >2000 TPS outlier).
        for i in 0..12u64 {
            let key = format!("ev_{i:02}_abc");
            let model = if i % 3 == 0 {
                "claude-haiku-5-5"
            } else if i % 3 == 1 {
                "claude-opus-5-6"
            } else {
                "claude-sonnet-5-6"
            };
            let effort = if i % 2 == 0 { "high" } else { "" };
            let speed = if i == 1 { "fast" } else { "" };
            let input = if i == 0 { 120_000 } else { 1_000 + i * 100 };
            let output = 100 + i * 10;
            let dur = if i == 2 {
                // Impossible TPS (>2000): must be excluded from latency/TPS KPIs and sort last.
                Some(10i64)
            } else if i == 3 {
                None
            } else {
                Some((1_000 + i * 250) as i64)
            };
            let sidechain = i64::from(i == 4);
            let source_kind = if i == 5 { "slot" } else { "main" };
            let acct = if i < 6 { "k_alpha" } else { "k_unmapped" };
            conn.execute(
                "INSERT INTO events(event_key,message_key,session_key,ts,ts_ms,duration_ms,model,effort,stop_reason,tool_count,speed,source_kind,input,output,creation,cache_read,reasoning,account_key,weak,sidechain) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'end_turn',1,?9,?10,?11,?12,50,200,NULL,?13,0,?14)",
                params![
                    key,
                    format!("m_{i}"),
                    if i < 4 { "deadbeef01" } else { "cafebabe02" },
                    (1_700_000_000 + i) as i64,
                    ((1_700_000_000 + i) * 1000) as i64,
                    dur,
                    model,
                    effort,
                    speed,
                    source_kind,
                    input as i64,
                    output as i64,
                    acct,
                    sidechain,
                ],
            )
            .unwrap();
        }
        drop(conn);

        // Page 1 (size 10) + Page 2 (2 rows) + out-of-range page clamping.
        let p1 = read_request_logs_at(&vault, &home, &base_query(), snap_now).unwrap();
        assert_eq!(p1.total_count, 12);
        assert_eq!(p1.page, 1);
        assert_eq!(p1.items.len(), 10);
        assert_eq!(p1.items[0].event_key, "ev_11_abc");
        assert_eq!(p1.summary.timed_requests, 10, "outlier + NULL must be excluded");
        assert_eq!(p1.available_models.len(), 3);
        assert_eq!(p1.available_efforts, vec!["high"]);
        assert!(p1.has_unattributed);
        assert_eq!(p1.unattributed_count, 12);

        let mut q2 = base_query();
        q2.page = 99;
        let p2 = read_request_logs_at(&vault, &home, &q2, snap_now).unwrap();
        assert_eq!(p2.page, 2);
        assert_eq!(p2.items.len(), 2);
        assert_eq!(p2.items[1].event_key, "ev_00_abc");

        // Verify KPI USD cost matches row-by-row estimate_request_cost (including Haiku 5.5 >100k tier & Opus 5.6 fast).
        let mut expected_cost = 0.0;
        for row in p1.items.iter().chain(p2.items.iter()) {
            expected_cost += estimate_request_cost(
                &row.model,
                row.input_tokens,
                row.output_tokens,
                row.cache_creation_tokens,
                row.cache_read_tokens,
                &row.speed,
            )
            .0;
        }
        assert!(
            (p1.summary.total_cost_usd - expected_cost).abs() < 1e-12,
            "SQL summary cost {} != row sum {}",
            p1.summary.total_cost_usd,
            expected_cost
        );

        // Verify sorting by cost DESC places Haiku >100k or Opus 5.6 fast first and matches row costs strictly.
        let mut q_cost = base_query();
        q_cost.sort_by = "cost";
        q_cost.page_size = 25;
        let r_cost = read_request_logs_at(&vault, &home, &q_cost, snap_now).unwrap();
        for w in r_cost.items.windows(2) {
            assert!(
                w[0].estimated_cost_usd + 1e-15 >= w[1].estimated_cost_usd,
                "cost sort violated: {} < {}",
                w[0].estimated_cost_usd,
                w[1].estimated_cost_usd
            );
        }

        // Verify duration/TPS sorts push NULL and >2000 TPS outlier strictly last.
        for sort_key in ["duration", "tps"] {
            let mut q_s = base_query();
            q_s.sort_by = sort_key;
            q_s.sort_desc = false;
            q_s.page_size = 25;
            let rs = read_request_logs_at(&vault, &home, &q_s, snap_now).unwrap();
            assert_eq!(rs.items.len(), 12);
            let tail_two: BTreeSet<&str> = rs.items[10..]
                .iter()
                .map(|x| x.event_key.as_str())
                .collect();
            assert_eq!(tail_two, BTreeSet::from(["ev_02_abc", "ev_03_abc"]));
        }

        // Verify source_filter, effort=none, session_key prefix, and LIKE wildcard escaping.
        let mut q_sub = base_query();
        q_sub.source_filter = Some("subagent");
        assert_eq!(
            read_request_logs_at(&vault, &home, &q_sub, snap_now)
                .unwrap()
                .total_count,
            1
        );
        let mut q_slot = base_query();
        q_slot.source_filter = Some("slot");
        assert_eq!(
            read_request_logs_at(&vault, &home, &q_slot, snap_now)
                .unwrap()
                .total_count,
            1
        );
        let mut q_ef = base_query();
        q_ef.effort = Some("none");
        assert_eq!(
            read_request_logs_at(&vault, &home, &q_ef, snap_now)
                .unwrap()
                .total_count,
            6
        );
        let mut q_sess = base_query();
        q_sess.session_key = Some("deadbeef");
        assert_eq!(
            read_request_logs_at(&vault, &home, &q_sess, snap_now)
                .unwrap()
                .total_count,
            4
        );
        let mut q_esc = base_query();
        q_esc.search = Some("ev_%");
        assert_eq!(
            read_request_logs_at(&vault, &home, &q_esc, snap_now)
                .unwrap()
                .total_count,
            0,
            "LIKE wildcard % must be escaped"
        );

        let _ = fs::remove_dir_all(root);
    }
}
