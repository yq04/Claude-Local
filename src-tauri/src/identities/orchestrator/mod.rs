// [INPUT]: vault/identity-vault、app_data_dir/smart_relay_v1.json、cli-slots/<32-hex>、默认 ~/.claude 与 ~/.claude.json、--orchestrate/--sentinel-hook/--relay-engine 无头协议及 Tauri 命令调用。
// [OUTPUT]: 模块化 SmartRelay 原生评估器、多路子代理隔离槽位获取/释放、原生哨兵钩子（`sentinel_hook`）与接力核心引擎（`relay_engine`）、--orchestrate/--sentinel-hook/--relay-engine 无头协议与 6 个 Tauri 命令（查询/保存/清除单个冷却/安装包装器+子代理定义/释放槽位/一键启动接力终端）。
// [POS]: 原生多路接力编排与子代理槽位隔离门面层；聚合 config/evaluator/slots/tooling/sentinel_hook/relay_engine 子模块，保持对外 API 简洁清晰。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
pub(crate) mod config;
pub(super) mod evaluator;
pub(crate) mod relay_engine;
pub(crate) mod sentinel_hook;
pub(super) mod slots;
#[cfg(test)]
mod tests;
pub(super) mod tooling;

pub use config::SmartRelayConfig;
pub(crate) use config::{acquire_orchestrate_lock, load_config, now_epoch_sec, save_config};
#[cfg(test)]
pub(crate) use config::validate_config_strict;

pub use evaluator::OrchestratorStateView;
pub(crate) use evaluator::{
    monitor_relay_snapshot_with_context, orchestrator_state_in,
    orchestrator_state_with_overrides_in,
};
// Single-purpose wrapper kept for regression tests / backwards compatibility.
#[cfg(test)]
pub(crate) use evaluator::monitor_relay_snapshot;
#[cfg(test)]
pub(crate) use evaluator::active_reset_cards;

pub use slots::SlotReleaseResult;
pub(crate) use slots::{
    derive_slot_anonymous_id, derive_slot_first_start_time, derive_slot_machine_id,
    derive_slot_user_id, live_slot_pids_in_dir, remove_idle_slot_dir, scrub_idle_slot_artifacts,
    slot_acquire_in, slot_lease_fresh_by_mtime, slot_pids_by_record, slot_release_in,
    slot_sessions_by_record,
};

pub use tooling::{InstallWrappersResult, LaunchRelayCliResult};
pub(crate) use tooling::{install_wrappers_in, launch_relay_cli_in};
#[cfg(test)]
pub(crate) use tooling::relay_switch_in;
#[cfg(test)]
pub(crate) use tooling::validate_launch_cwd;

use crate::cleaner::{identity, ClaudeProcess};
use config::{default_schema_one, ORCHESTRATE_STDIN_MAX_BYTES};
use serde::Deserialize;
use std::{
    io::{self, Read},
    path::Path,
};
use tauri::Manager;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct CliRequest {
    #[serde(default = "default_schema_one")]
    schema: u8,
    op: String,
    #[serde(default)]
    strategy: Option<String>,
    #[serde(default, alias = "thresholdPct")]
    threshold_pct: Option<u8>,
    #[serde(default, alias = "rateLimited")]
    rate_limited: Option<bool>,
    #[serde(default, alias = "authError")]
    auth_error: Option<bool>,
    #[serde(default, alias = "retryAfterSec")]
    retry_after_sec: Option<u64>,
    #[serde(default, alias = "fromRecordId")]
    from_record_id: Option<String>,
    #[serde(default, alias = "recordId")]
    record_id: Option<String>,
    #[serde(default, alias = "accountId")]
    account_id: Option<String>,
    #[serde(default, alias = "sessionTag")]
    session_tag: Option<String>,
    #[serde(default, alias = "sessionId")]
    session_id: Option<String>,
    #[serde(default)]
    proxy: Option<String>,
    #[serde(default, alias = "excludeRecordIds")]
    exclude_record_ids: Option<Vec<String>>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default, alias = "autoContinue")]
    auto_continue: Option<bool>,
    #[serde(default, alias = "extraArgs")]
    extra_args: Option<Vec<String>>,
    #[serde(default, alias = "handoffReason")]
    handoff_reason: Option<String>,
}

const RELAY_ENGINE_STDIN_MAX_BYTES: usize = 1024 * 1024;

fn read_bounded_stdin_limit(max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(4096);
    let stdin = io::stdin();
    let mut handle = stdin.lock().take((max_bytes + 1) as u64);
    handle
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取标准输入失败: {e}"))?;
    if buf.len() > max_bytes {
        return Err("relay.error.stdinTooLarge".into());
    }
    Ok(buf)
}

fn read_bounded_stdin() -> Result<Vec<u8>, String> {
    read_bounded_stdin_limit(ORCHESTRATE_STDIN_MAX_BYTES)
}

fn sweep_stale_relay_live_files(app_data_dir: &Path) -> Result<usize, String> {
    if let Ok(meta) = std::fs::symlink_metadata(app_data_dir) {
        if crate::cleaner::linked(&meta) {
            return Err("relay_engine.unsafePath".into());
        }
    }
    let live_dir = app_data_dir.join("relay-live");
    let Ok(meta) = std::fs::symlink_metadata(&live_dir) else {
        return Ok(0);
    };
    if !meta.is_dir() || crate::cleaner::linked(&meta) {
        return Err("relay_engine.unsafePath".into());
    }
    let now = std::time::SystemTime::now();
    let mut removed = 0usize;
    let Ok(rd) = std::fs::read_dir(&live_dir) else {
        return Ok(0);
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("relay-") || !name.ends_with(".json") {
            continue;
        }
        if let Ok(fmeta) = std::fs::symlink_metadata(&p) {
            if fmeta.is_file() && !crate::cleaner::linked(&fmeta) {
                let stale = fmeta
                    .modified()
                    .ok()
                    .and_then(|m| now.duration_since(m).ok())
                    .is_some_and(|d| d.as_secs() > 24 * 3600);
                if stale && std::fs::remove_file(&p).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    Ok(removed)
}

pub(crate) fn relay_engine_handle_json(stdin_bytes: &[u8]) -> (i32, String) {
    let err_json = |code: i32, reason: &str, msg: &str| -> (i32, String) {
        (
            code,
            serde_json::json!({
                "schema": 1,
                "ok": false,
                "reason": reason,
                "error": msg,
            })
            .to_string(),
        )
    };
    if stdin_bytes.len() > RELAY_ENGINE_STDIN_MAX_BYTES {
        return err_json(2, "relay.error.stdinTooLarge", "stdin payload exceeds 1 MiB");
    }
    let req: serde_json::Value = match serde_json::from_slice(stdin_bytes) {
        Ok(v) => v,
        Err(e) => return err_json(2, "relay.error.invalidRequest", &format!("invalid json: {e}")),
    };
    let Some(op) = req.get("op").and_then(serde_json::Value::as_str) else {
        return err_json(2, "relay_engine.missingOp", "op is required");
    };
    match op {
        "classify_tail" => {
            let lines: Vec<relay_engine::TailLine> =
                if let Some(raw_lines) = req.get("lines").and_then(serde_json::Value::as_array) {
                    raw_lines
                        .iter()
                        .map(|item| relay_engine::TailLine {
                            text: item
                                .get("text")
                                .or_else(|| item.get("raw"))
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            truncated: item
                                .get("truncated")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false),
                        })
                        .collect()
                } else if let Some(path) = req.get("path").and_then(serde_json::Value::as_str) {
                    let start_offset = req
                        .get("start_offset")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    let max_tail = req
                        .get("max_tail")
                        .and_then(serde_json::Value::as_u64)
                        .map(|v| v as usize)
                        .unwrap_or(64);
                    relay_engine::read_jsonl_tail_lines(Path::new(path), start_offset, max_tail)
                } else {
                    return err_json(
                        2,
                        "relay_engine.missingPath",
                        "classify_tail requires `path` or `lines`",
                    );
                };
            let any_truncated = lines.iter().any(|l| l.truncated);
            let signal = match relay_engine::classify_jsonl_tail(&lines) {
                relay_engine::TranscriptSignal::None => "none",
                relay_engine::TranscriptSignal::RateLimit => "rate_limit",
                relay_engine::TranscriptSignal::AuthFailure => "auth_failure",
                relay_engine::TranscriptSignal::AutoContinueNotice => "auto_continue",
            };
            (
                0,
                serde_json::json!({
                    "schema": 1,
                    "ok": true,
                    "op": "classify_tail",
                    "signal": signal,
                    "line_count": lines.len(),
                    "any_truncated": any_truncated,
                })
                .to_string(),
            )
        }
        "build_settings" => {
            let proxy = req
                .get("proxy")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let existing_owned: Vec<String> = req
                .get("existing_no_proxy")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let existing_refs: Vec<&str> = existing_owned.iter().map(String::as_str).collect();
            let mut extra_env = std::collections::BTreeMap::new();
            if let Some(obj) = req.get("extra_env").and_then(serde_json::Value::as_object) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        extra_env.insert(k.clone(), s.to_string());
                    }
                }
            }
            let settings =
                relay_engine::build_ephemeral_relay_settings(proxy, &existing_refs, &extra_env);
            let canonical_proxy = relay_engine::canonical_proxy_endpoint_key(proxy);
            (
                0,
                serde_json::json!({
                    "schema": 1,
                    "ok": true,
                    "op": "build_settings",
                    "settings": settings,
                    "canonical_proxy": canonical_proxy,
                })
                .to_string(),
            )
        }
        "scrub_fork" => {
            let Some(source) = req
                .get("source_jsonl")
                .or_else(|| req.get("path"))
                .and_then(serde_json::Value::as_str)
            else {
                return err_json(
                    2,
                    "relay_engine.missingSource",
                    "scrub_fork requires `source_jsonl`",
                );
            };
            let app_data_dir = req
                .get("app_data_dir")
                .and_then(serde_json::Value::as_str)
                .map(Path::new);
            let aliases_owned: Vec<String> = req
                .get("aliases")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let alias_refs: Vec<&str> = aliases_owned.iter().map(String::as_str).collect();
            match relay_engine::rewrite_fork_transcript(Path::new(source), app_data_dir, &alias_refs)
            {
                Some(res) => (
                    0,
                    serde_json::json!({
                        "schema": 1,
                        "ok": true,
                        "op": "scrub_fork",
                        "session_id": res.session_id,
                        "path": res.path.to_string_lossy(),
                        "kept_turns": res.kept_turns,
                    })
                    .to_string(),
                ),
                None => err_json(1, "relay_engine.forkRewriteFailed", "fork rewrite rejected or failed"),
            }
        }
        "write_live_ipc" => {
            let Some(app_data_dir) = req
                .get("app_data_dir")
                .and_then(serde_json::Value::as_str)
            else {
                return err_json(
                    2,
                    "relay_engine.missingAppDataDir",
                    "write_live_ipc requires `app_data_dir`",
                );
            };
            let threshold_pct = req
                .get("threshold_pct")
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(98);
            let child_pid = req
                .get("child_pid")
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u32::try_from(v).ok());
            let sweep_stale = req
                .get("sweep_stale")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true);
            match relay_engine::write_relay_live_state(
                Path::new(app_data_dir),
                threshold_pct,
                child_pid,
                sweep_stale,
            ) {
                Some(path) => (
                    0,
                    serde_json::json!({
                        "schema": 1,
                        "ok": true,
                        "op": "write_live_ipc",
                        "path": path.to_string_lossy(),
                        "relay_pid": std::process::id(),
                    })
                    .to_string(),
                ),
                None => err_json(1, "relay_engine.liveIpcWriteFailed", "failed to write relay-live state"),
            }
        }
        "sweep_live_ipc" => {
            let Some(app_data_dir) = req
                .get("app_data_dir")
                .and_then(serde_json::Value::as_str)
            else {
                return err_json(
                    2,
                    "relay_engine.missingAppDataDir",
                    "sweep_live_ipc requires `app_data_dir`",
                );
            };
            match sweep_stale_relay_live_files(Path::new(app_data_dir)) {
                Ok(removed) => (
                    0,
                    serde_json::json!({
                        "schema": 1,
                        "ok": true,
                        "op": "sweep_live_ipc",
                        "removed": removed,
                    })
                    .to_string(),
                ),
                Err(e) => err_json(1, &e, &e),
            }
        }
        "rich_status" => {
            let now = req
                .get("now_sec")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or_else(now_epoch_sec);
            let accounts: Vec<relay_engine::DashboardAccountRow> = req
                .get("accounts")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|item| relay_engine::DashboardAccountRow {
                            label: item
                                .get("label")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("account")
                                .to_string(),
                            is_current: item
                                .get("is_current")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false),
                            used_5h: item
                                .get("used_5h")
                                .and_then(serde_json::Value::as_u64)
                                .and_then(|v| u32::try_from(v).ok()),
                            used_7d: item
                                .get("used_7d")
                                .and_then(serde_json::Value::as_u64)
                                .and_then(|v| u32::try_from(v).ok()),
                            cooldown_remaining_sec: item
                                .get("cooldown_remaining_sec")
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0),
                            banned: item
                                .get("banned")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let last_request_ts_sec = req
                .get("last_request_ts_sec")
                .and_then(serde_json::Value::as_u64);
            let input = relay_engine::StatusDashboardInput {
                accounts,
                last_switch_from: req
                    .get("last_switch_from")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                last_switch_to: req
                    .get("last_switch_to")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                last_switch_reason: req
                    .get("last_switch_reason")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                last_switch_age_sec: req
                    .get("last_switch_age_sec")
                    .and_then(serde_json::Value::as_u64),
                last_request_ts_sec,
                now_sec: now,
            };
            let text = relay_engine::format_rich_status_dashboard(&input);
            let prompt_cache = relay_engine::prompt_cache_warmth_label(last_request_ts_sec, now);
            (
                0,
                serde_json::json!({
                    "schema": 1,
                    "ok": true,
                    "op": "rich_status",
                    "text": text,
                    "prompt_cache": prompt_cache,
                })
                .to_string(),
            )
        }
        _ => err_json(2, "relay.error.unknownOp", "unknown relay-engine op"),
    }
}

#[cfg(test)]
mod relay_engine_cli_tests {
    use super::*;

    #[test]
    fn relay_engine_json_dispatch_covers_all_six_ops() {
        let dir = std::env::temp_dir().join(format!(
            "claude-local-relay-cli-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 1. classify_tail (fail-closed on truncated tail, rate_limit on clean line)
        let (c1, out1) = relay_engine_handle_json(
            serde_json::json!({
                "op": "classify_tail",
                "lines": [{ "text": "{\"error\":\"rate_limit\"}", "truncated": true }]
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c1, 0);
        let v1: serde_json::Value = serde_json::from_str(&out1).unwrap();
        assert_eq!(v1["signal"], "none");
        assert_eq!(v1["any_truncated"], true);

        // 2. build_settings
        let (c2, out2) = relay_engine_handle_json(
            serde_json::json!({
                "op": "build_settings",
                "proxy": "http://127.0.0.1:7899",
                "existing_no_proxy": ["localhost", "api.anthropic.com."],
                "extra_env": { "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "SAFE_FLAG": "ok" }
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c2, 0);
        let v2: serde_json::Value = serde_json::from_str(&out2).unwrap();
        assert_eq!(v2["settings"]["env"]["HTTPS_PROXY"], "http://127.0.0.1:7899");
        assert!(v2["settings"]["env"]["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"].is_null());
        assert_eq!(v2["settings"]["env"]["SAFE_FLAG"], "ok");

        // 3. write_live_ipc + 4. sweep_live_ipc
        let (c3, out3) = relay_engine_handle_json(
            serde_json::json!({
                "op": "write_live_ipc",
                "app_data_dir": dir.to_string_lossy(),
                "threshold_pct": 95
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c3, 0);
        let v3: serde_json::Value = serde_json::from_str(&out3).unwrap();
        assert!(Path::new(v3["path"].as_str().unwrap()).is_file());

        let (c4, out4) = relay_engine_handle_json(
            serde_json::json!({
                "op": "sweep_live_ipc",
                "app_data_dir": dir.to_string_lossy()
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c4, 0);
        let v4: serde_json::Value = serde_json::from_str(&out4).unwrap();
        assert_eq!(v4["removed"], 0);

        // 5. scrub_fork
        let src_jsonl = dir.join("orig-session.jsonl");
        std::fs::write(
            &src_jsonl,
            "{\"type\":\"user\",\"uuid\":\"u1\",\"sessionId\":\"orig-session\",\"message\":{\"role\":\"user\",\"content\":\"hi\"}}\n",
        )
        .unwrap();
        let (c5, out5) = relay_engine_handle_json(
            serde_json::json!({
                "op": "scrub_fork",
                "source_jsonl": src_jsonl.to_string_lossy(),
                "app_data_dir": dir.to_string_lossy()
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c5, 0);
        let v5: serde_json::Value = serde_json::from_str(&out5).unwrap();
        assert_eq!(v5["ok"], true);
        assert_eq!(v5["kept_turns"], 1);

        // 6. rich_status
        let (c6, out6) = relay_engine_handle_json(
            serde_json::json!({
                "op": "rich_status",
                "now_sec": 1_700_000_500u64,
                "last_request_ts_sec": 1_700_000_400u64,
                "accounts": [{ "label": "A", "is_current": true, "used_5h": 20, "used_7d": 15 }]
            })
            .to_string()
            .as_bytes(),
        );
        assert_eq!(c6, 0);
        let v6: serde_json::Value = serde_json::from_str(&out6).unwrap();
        assert!(v6["prompt_cache"].as_str().unwrap().starts_with("HOT"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub(crate) fn orchestrate_handle_json_in(
    stdin_bytes: &[u8],
    app_data_dir: &Path,
    vault: &Path,
    home: &Path,
    now_sec: u64,
    procs: &[ClaudeProcess],
) -> (i32, String) {
    let err_json = |code: i32, reason: &str, msg: &str| -> (i32, String) {
        let payload = serde_json::json!({
            "schema": 1,
            "ok": false,
            "status": "error",
            "reason": reason,
            "error": msg,
        });
        (code, payload.to_string())
    };

    if stdin_bytes.len() > ORCHESTRATE_STDIN_MAX_BYTES {
        return err_json(2, "relay.error.stdinTooLarge", "stdin payload exceeds 128 KiB");
    }
    let req: CliRequest = match serde_json::from_slice(stdin_bytes) {
        Ok(r) => r,
        Err(e) => {
            return err_json(
                2,
                "relay.error.invalidRequest",
                &format!("invalid json: {e}"),
            )
        }
    };
    if req.schema != 1 {
        return err_json(2, "relay.error.invalidSchema", "unsupported schema version");
    }

    match req.op.as_str() {
        "status" => match orchestrator_state_with_overrides_in(
            app_data_dir,
            vault,
            home,
            now_sec,
            procs,
            req.threshold_pct,
            req.strategy.as_deref(),
        ) {
            Ok(state) => match serde_json::to_string(&state) {
                Ok(s) => (0, s),
                Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
            },
            Err(e) => err_json(1, &e, &e),
        },
        "relay_switch" => {
            let res = tooling::relay_switch_scoped_with_auth_in(
                app_data_dir,
                vault,
                home,
                req.strategy.as_deref(),
                req.threshold_pct,
                req.rate_limited,
                req.auth_error,
                req.from_record_id.as_deref(),
                req.handoff_reason.as_deref(),
                super::handoff::HandoffScope {
                    cwd: req.cwd.as_deref(),
                    session_id: req.session_id.as_deref(),
                },
                now_sec,
                procs,
            );
            let exit = if res.ok { 0 } else { 1 };
            match serde_json::to_string(&res) {
                Ok(s) => (exit, s),
                Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
            }
        }
        "slot_acquire" => {
            let selector = req.record_id.as_deref().or(req.account_id.as_deref());
            let res = slot_acquire_in(
                app_data_dir,
                vault,
                home,
                selector,
                req.session_tag.as_deref(),
                req.proxy.as_deref(),
                req.exclude_record_ids.as_deref(),
                now_sec,
                procs,
            );
            match serde_json::to_string(&res) {
                Ok(s) => (0, s),
                Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
            }
        }
        "slot_release" => {
            let Some(selector) = req.record_id.as_deref().or(req.account_id.as_deref()) else {
                return err_json(2, "relay.error.missingRecordId", "record_id is required");
            };
            match slot_release_in(
                app_data_dir,
                vault,
                home,
                selector,
                req.rate_limited,
                req.auth_error,
                req.retry_after_sec,
                now_sec,
                procs,
            ) {
                Ok(res) => match serde_json::to_string(&res) {
                    Ok(s) => (0, s),
                    Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
                },
                Err(e) => err_json(1, &e, &e),
            }
        }
        "install_wrappers" => match install_wrappers_in(home) {
            Ok(res) => match serde_json::to_string(&res) {
                Ok(s) => (0, s),
                Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
            },
            Err(e) => err_json(1, &e, &e),
        },
        "launch_relay_cli" => match launch_relay_cli_in(
            home,
            req.cwd.as_deref(),
            req.auto_continue,
            req.extra_args.as_deref(),
        ) {
            Ok(res) => match serde_json::to_string(&res) {
                Ok(s) => (0, s),
                Err(e) => err_json(1, "relay.error.serializeFailed", &e.to_string()),
            },
            Err(e) => err_json(1, &e, &e),
        },
        _ => err_json(2, "relay.error.unknownOp", "unknown orchestrator op"),
    }
}

pub fn headless(args: &[String]) -> Option<i32> {
    if let Some(pos) = args.iter().skip(1).position(|a| a == "--sentinel-hook") {
        let flag_idx = pos + 1;
        let (Some(event), Some(state_dir)) = (args.get(flag_idx + 1), args.get(flag_idx + 2))
        else {
            println!(
                "{}",
                serde_json::json!({
                    "schema": 1,
                    "ok": false,
                    "reason": "sentinel_hook.invalidArgs",
                    "error": "usage: --sentinel-hook <event> <state_dir>",
                })
            );
            return Some(2);
        };
        let res = sentinel_hook::run_sentinel_hook(event, Path::new(state_dir), io::stdin().lock());
        if let Some(out) = res.stdout_json {
            println!("{out}");
        }
        return Some(0);
    }
    if args.iter().skip(1).any(|a| a == "--relay-engine") {
        let stdin_bytes = match read_bounded_stdin_limit(RELAY_ENGINE_STDIN_MAX_BYTES) {
            Ok(b) => b,
            Err(reason) => {
                println!(
                    "{}",
                    serde_json::json!({
                        "schema": 1,
                        "ok": false,
                        "reason": reason,
                        "error": reason,
                    })
                );
                return Some(2);
            }
        };
        let (code, output) = relay_engine_handle_json(&stdin_bytes);
        println!("{output}");
        return Some(code);
    }
    if !args.iter().skip(1).any(|a| a == "--orchestrate") {
        return None;
    }
    let stdin_bytes = match read_bounded_stdin() {
        Ok(b) => b,
        Err(reason) => {
            println!(
                "{}",
                serde_json::json!({
                    "schema": 1,
                    "ok": false,
                    "status": "error",
                    "reason": reason,
                    "error": reason,
                })
            );
            return Some(2);
        }
    };
    let Some(app_data_dir) = identity::app_data_dir() else {
        println!(
            "{}",
            serde_json::json!({
                "schema": 1,
                "ok": false,
                "status": "error",
                "reason": "relay.error.appDataUnavailable",
                "error": "app data dir unavailable",
            })
        );
        return Some(1);
    };
    let vault = app_data_dir.join("identity-vault");
    let home = match identity::root() {
        Ok(h) => h,
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({
                    "schema": 1,
                    "ok": false,
                    "status": "error",
                    "reason": "relay.error.homeUnavailable",
                    "error": e,
                })
            );
            return Some(1);
        }
    };
    let procs = identity::running_processes();
    let (code, output) = orchestrate_handle_json_in(
        &stdin_bytes,
        &app_data_dir,
        &vault,
        &home,
        now_epoch_sec(),
        &procs,
    );
    println!("{output}");
    Some(code)
}

#[tauri::command]
pub async fn identities_orchestrator_state(
    app: tauri::AppHandle,
) -> Result<OrchestratorStateView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app
            .path()
            .app_data_dir()
            .map_err(|_| "relay.error.appDataUnavailable".to_string())?;
        let vault = app_dir.join("identity-vault");
        let home = identity::root()?;
        let procs = identity::running_processes();
        orchestrator_state_in(&app_dir, &vault, &home, now_epoch_sec(), &procs)
    })
    .await
    .map_err(|_| "编排状态读取被中断。".to_string())?
}

pub(crate) fn merge_config_preserving_runtime(
    disk: &SmartRelayConfig,
    mut incoming: SmartRelayConfig,
    now_sec: u64,
) -> SmartRelayConfig {
    let disk_max_tick = disk.rotation_tick.values().copied().max().unwrap_or(0);
    let inc_max_tick = incoming.rotation_tick.values().copied().max().unwrap_or(0);
    let disk_has_newer_rotations = disk_max_tick > inc_max_tick;

    for (k, &disk_tick) in &disk.rotation_tick {
        if k == "current" {
            continue;
        }
        incoming
            .rotation_tick
            .entry(k.clone())
            .and_modify(|inc| *inc = (*inc).max(disk_tick))
            .or_insert(disk_tick);
    }
    for (k, &disk_sunk) in &disk.sunk_order {
        if k == "current" {
            continue;
        }
        incoming
            .sunk_order
            .entry(k.clone())
            .and_modify(|inc| *inc = (*inc).max(disk_sunk))
            .or_insert(disk_sunk);
    }
    incoming.cooldown_until_sec.remove("current");
    incoming.rotation_tick.remove("current");
    incoming.sunk_order.remove("current");
    incoming.slot_proxies.remove("current");
    if disk_has_newer_rotations {
        for (k, &disk_ts) in &disk.cooldown_until_sec {
            if k != "current" && disk_ts > now_sec {
                incoming
                    .cooldown_until_sec
                    .entry(k.clone())
                    .and_modify(|inc| *inc = (*inc).max(disk_ts))
                    .or_insert(disk_ts);
            }
        }
        if disk.no_return_account_id.is_some() && disk.no_return_until_sec > now_sec {
            incoming.no_return_account_id = disk.no_return_account_id.clone();
            incoming.no_return_until_sec = disk.no_return_until_sec;
        }
        for excl_id in &disk.excluded_account_ids {
            if excl_id != "current"
                && disk.rotation_tick.get(excl_id).copied().unwrap_or(0) > inc_max_tick
                && !incoming.excluded_account_ids.iter().any(|x| x == excl_id)
            {
                incoming.excluded_account_ids.push(excl_id.clone());
            }
        }
    } else {
        for (k, inc_ts) in incoming.cooldown_until_sec.iter_mut() {
            if let Some(&disk_ts) = disk.cooldown_until_sec.get(k) {
                if disk_ts > now_sec && *inc_ts < disk_ts {
                    *inc_ts = disk_ts;
                }
            }
        }
    }
    if incoming.strict_slot_isolation.is_none() {
        incoming.strict_slot_isolation = disk.strict_slot_isolation;
    }
    for (k, v) in &disk.extra {
        incoming.extra.entry(k.clone()).or_insert_with(|| v.clone());
    }
    incoming
}

pub(crate) fn clear_cooldown_in(
    app_data_dir: &Path,
    vault: &Path,
    home: &Path,
    id: &str,
    now_sec: u64,
    procs: &[ClaudeProcess],
) -> Result<OrchestratorStateView, String> {
    let clean_id = id.trim();
    if clean_id == "current" || !config::safe_record_key(clean_id) {
        return Err("relay.error.invalidAccountId".into());
    }
    {
        let _lock = acquire_orchestrate_lock(app_data_dir)?;
        let mut cfg = config::load_config(app_data_dir);
        cfg.cooldown_until_sec.remove(clean_id);
        cfg.cooldown_until_sec.remove("current");
        if cfg.no_return_account_id.as_deref() == Some(clean_id) {
            cfg.no_return_account_id = None;
            cfg.no_return_until_sec = 0;
        }
        let next_tick = cfg
            .rotation_tick
            .values()
            .copied()
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        cfg.rotation_tick.insert(clean_id.to_string(), next_tick);
        config::save_config(app_data_dir, &cfg)?;
    }
    orchestrator_state_in(app_data_dir, vault, home, now_sec, procs)
}

#[tauri::command]
pub async fn identities_orchestrator_clear_cooldown(
    app: tauri::AppHandle,
    id: String,
) -> Result<OrchestratorStateView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app
            .path()
            .app_data_dir()
            .map_err(|_| "relay.error.appDataUnavailable".to_string())?;
        let vault = app_dir.join("identity-vault");
        let home = identity::root()?;
        let procs = identity::running_processes();
        clear_cooldown_in(&app_dir, &vault, &home, &id, now_epoch_sec(), &procs)
    })
    .await
    .map_err(|_| "冷却清除被中断。".to_string())?
}

#[tauri::command]
pub async fn identities_orchestrator_configure(
    app: tauri::AppHandle,
    config: SmartRelayConfig,
) -> Result<OrchestratorStateView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app_dir = app
            .path()
            .app_data_dir()
            .map_err(|_| "relay.error.appDataUnavailable".to_string())?;
        let validated = config::validate_config_strict(config)?;
        let now_sec = now_epoch_sec();
        {
            let _lock = acquire_orchestrate_lock(&app_dir)?;
            let disk = config::load_config(&app_dir);
            let merged = merge_config_preserving_runtime(&disk, validated, now_sec);
            config::save_config(&app_dir, &merged)?;
        }
        let vault = app_dir.join("identity-vault");
        let home = identity::root()?;
        let procs = identity::running_processes();
        orchestrator_state_in(&app_dir, &vault, &home, now_sec, &procs)
    })
    .await
    .map_err(|_| "编排配置保存被中断。".to_string())?
}

#[tauri::command]
pub async fn identities_install_cli_wrappers() -> Result<InstallWrappersResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = identity::root()?;
        install_wrappers_in(&home)
    })
    .await
    .map_err(|_| "CLI 包装脚本安装被中断。".to_string())?
}

#[tauri::command]
pub async fn identities_release_cli_slot(
    app: tauri::AppHandle,
    record_id: String,
) -> Result<SlotReleaseResult, String> {
    let write_guard = crate::cleaner::Cleaner::acquire_write_app(&app)?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_guard;
        let app_dir = worker
            .path()
            .app_data_dir()
            .map_err(|_| "relay.error.appDataUnavailable".to_string())?;
        let vault = app_dir.join("identity-vault");
        let home = identity::root()?;
        let procs = identity::running_processes();
        slot_release_in(
            &app_dir,
            &vault,
            &home,
            &record_id,
            None,
            None,
            None,
            now_epoch_sec(),
            &procs,
        )
    })
    .await
    .map_err(|_| "槽位释放被中断。".to_string())
    .and_then(|r| r)
}

#[tauri::command]
pub async fn identities_launch_relay_cli(
    cwd: Option<String>,
    auto_continue: Option<bool>,
) -> Result<LaunchRelayCliResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = identity::root()?;
        launch_relay_cli_in(&home, cwd.as_deref(), auto_continue, None)
    })
    .await
    .map_err(|_| "relay.error.launchTerminalFailed".to_string())?
}
