#!/usr/bin/env python3
# -*- coding: utf-8 -*-
# [INPUT]: Passive UTF-8 statusLine data (default ~/.claude, PID-scoped relay-live/relay-<pid>.json with legacy CLAUDE_LOCAL_RELAY_* fallback, smart_relay_v1.json with 80/85/90/95/98/100 thresholds, quota_web_metadata.json, manual_subscriptions.json, and symlink-safe managed cli-slots), isolated account evidence, strict quota_archive frames and bounded sibling Rust quota protocol.
# [OUTPUT]: Serialized atomic quota summaries with validated observed percentages, Free/Pro/Max/Ultra downgrade-safe plan resolution, Ultra five_hour=null (cleared on numeric 5h or Free/Pro downgrade), model-scoped weekly pools, speed/Mythos pricing, trusted-reset inference, SmartRelay statusLine hints aligned with subscription expiry (non-next_renewal / manual EOD grace) & manual reset-card calibration, and original observations.
# [POS]: Sole quota-ledger writer; standalone legacy rules mirror Rust without polling or editing Claude configuration.
# [PROTOCOL]: Update scripts/CLAUDE.md when changing window evidence or persistence behavior.
"""
claude-quota v6: passive quota collector with the bundled Rust window-state core
融合 GitHub 开源标杆架构 (ryoppippi/ccusage + Maciek-roboblog/Claude-Code-Usage-Monitor + sirmalloc/ccstatusline + Haleclipse/CCometixLine):
1. 被动式 statusLine 响应头收割 (--statusline): 实时捕获 Claude Code 2.1.x 每轮 /v1/messages 响应头中的
   anthropic-ratelimit-unified-5h/7d-utilization 与 resets_at，仅读取 ~/.claude.json，将锚点写入本地版 quota_ledger.json 与 SQLite 摘要表；
2. Claude Code 2.1.x 内核级 qHr 精确计费表: 完整对齐 opus-5-5/5-6 ($4/$20/$5/$8/$0.20)、haiku-5-5 ($0.10/$0.50)、
   opus-4-7/4-8 ($5/$25)、sonnet-5-5/5-6 ($2/$10/$0.10) 及 US 推理倍率 (1.1x)；
3. 跨文件全局 (message.id, requestId) 去重 + 单账号快照自适应标定 (Adaptive Window Calibration)；
4. Python remains the sole ledger/SQLite writer and preserves its lock/atomic replacement. The packaged collector calls the sibling claude-local.exe with bounded JSON for shared Rust window merging; standalone script use without that executable reports and retains the explicit legacy_python path. Trusted elapsed server resets retain their original boundary/observation as reset_inferred, never as a new server observation. No statusLine configuration is changed.
"""
import sys
import os
import re
import stat
import json
import math
import ctypes
import hashlib
import struct
import sqlite3
import tempfile
import subprocess
import time
from pathlib import Path
from contextlib import contextmanager
from datetime import datetime, timezone, timedelta
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

sys.stdout.reconfigure(encoding="utf-8")

# 经 Claude Code 2.1.302 qHr 真实模型计费表 + 全局跨文件去重后双官方快照实证标定：
# Pro 账号默认 5h 窗口 100% ≈ $32.00 USD ($0.320/1%)，7d 周限额 100% ≈ $242.50 USD ($2.425/1%)
# 同时支持从各账号自身官方快照窗口内真实会话流自动计算自适应费率 (Adaptive Calibration)
PRO_WEEKLY_COST_USD = 242.5
PRO_5H_COST_USD = 32.0
CURRENT_QUOTA_VERSION = 7
QUOTA_SOURCES = ("server_anchor", "local_estimate", "reset_inferred", "unknown")


def observed_percentage(value) -> float | None:
    """Validate observed percentages before rounding; preserve legacy numeric strings."""
    if isinstance(value, bool):
        return None
    try:
        number = float(value)
    except (TypeError, ValueError, OverflowError):
        return None
    # A one-point rounding overshoot is tolerated; timestamps and other
    # out-of-contract values must not become a trusted exhausted window.
    return min(100.0, number) if math.isfinite(number) and 0 <= number <= 101 else None


def clean_anchor_percentages(anchor):
    """Copy only valid observed windows; never mutate a source cache in place."""
    if not isinstance(anchor, dict):
        return None
    cleaned = dict(anchor)
    if "no_five_hour" in cleaned:
        if cleaned.get("no_five_hour") is True:
            cleaned["no_five_hour"] = True
        else:
            cleaned.pop("no_five_hour", None)
    if "scoped_fable_7d" in cleaned:
        sf = cleaned.get("scoped_fable_7d")
        sf_pct = observed_percentage(sf.get("pct")) if isinstance(sf, dict) else None
        sf_reset = sf.get("resetsAt") if isinstance(sf, dict) else None
        if (sf_pct is not None and isinstance(sf_reset, (int, float))
                and not isinstance(sf_reset, bool) and math.isfinite(sf_reset) and int(sf_reset) > 0):
            sf_copy = {"pct": sf_pct, "resetsAt": int(sf_reset)}
            sf_obs = sf.get("fetchedAtMs")
            if isinstance(sf_obs, (int, float)) and not isinstance(sf_obs, bool) and sf_obs > 0:
                sf_copy["fetchedAtMs"] = int(sf_obs)
            cleaned["scoped_fable_7d"] = sf_copy
        else:
            cleaned.pop("scoped_fable_7d", None)
    utilization = cleaned.get("utilization")
    if not isinstance(utilization, dict):
        return cleaned
    utilization = dict(utilization)
    for window in ("five_hour", "seven_day"):
        raw = utilization.get(window)
        if isinstance(raw, dict) and raw.get("utilization") is not None:
            percentage = observed_percentage(raw["utilization"])
            if percentage is None:
                utilization.pop(window)
            else:
                utilization[window] = {**raw, "utilization": percentage}
    cleaned["utilization"] = utilization
    return cleaned


def quota_identity(account: dict) -> str | None:
    """Non-secret provenance fingerprint; independent of the vault's HMAC identity."""
    uuid = str(account.get("accountUuid") or "").strip()
    email = str(account.get("emailAddress") or "").strip().lower()
    org = str(account.get("organizationUuid") or account.get("organizationName") or "").strip()
    if not uuid and not email:
        return None
    return hashlib.sha256(json.dumps([uuid, email, org], ensure_ascii=False,
                                      separators=(",", ":")).encode("utf-8")).hexdigest()


def same_quota_account(info: dict, entry: dict) -> bool:
    left, right = info.get("quota_identity"), entry.get("quota_identity")
    if left and right:
        return left == right
    anchor = entry.get("server_anchor") or {}
    uuid = entry.get("account_uuid") or anchor.get("accountUuid")
    if uuid and not (info.get("account_uuid") or (info.get("server_anchor") or {}).get("accountUuid")):
        return False
    info_uuid = info.get("account_uuid") or (info.get("server_anchor") or {}).get("accountUuid")
    if info_uuid and uuid != info_uuid:
        return False
    info_org_uuid = info.get("organization_uuid")
    entry_org_uuid = entry.get("organization_uuid")
    if info_org_uuid and entry_org_uuid:
        return info_org_uuid == entry_org_uuid
    org = info.get("organization") or info.get("organization_name")
    entry_org = entry.get("organization") or entry.get("organization_name")
    if org and entry_org:
        return org == entry_org
    if (info_org_uuid or org) and (entry_org_uuid or entry_org):
        return bool(info_uuid and uuid == info_uuid)
    return not (info_org_uuid or org)


def ledger_account(accounts: dict, email: str, info: dict) -> dict:
    primary = accounts.get(email.lower()) or {}
    identity = info.get("quota_identity")
    candidate = (accounts.get(email.lower() + "#" + identity) or {}) if identity else {}
    primary_match = bool(primary and same_quota_account(info, primary))
    candidate_match = bool(candidate and same_quota_account(info, candidate))
    if primary_match and candidate_match:
        p_ms = int(primary.get("quota_observed_at_ms") or 0)
        c_ms = int(candidate.get("quota_observed_at_ms") or 0)
        return candidate if c_ms > p_ms else primary
    if primary_match:
        return primary
    if candidate_match:
        return candidate
    return primary


def tier_multiplier(plan_str: str) -> float:
    p = (plan_str or "").lower()
    if "20x" in p:
        return 20.0
    if "5x" in p:
        return 5.0
    if "max" in p:
        return 5.0
    return 1.0



def window_fetched_at_ms(anchor: dict | None, window: str) -> int:
    if not isinstance(anchor, dict):
        return 0
    top_ms = anchor_fetched_at_ms(anchor)
    observed_windows = anchor.get("server_anchor_observed_windows")
    util = anchor.get("utilization")
    if isinstance(util, dict):
        win = util.get(window)
        if isinstance(win, dict):
            val = win.get("fetchedAtMs")
            if isinstance(val, (int, float)) and val > 0:
                w_ms = int(val)
                if top_ms > w_ms and not isinstance(observed_windows, list):
                    sib_key = "seven_day" if window == "five_hour" else "five_hour"
                    sib = util.get(sib_key)
                    sib_val = sib.get("fetchedAtMs") if isinstance(sib, dict) else None
                    if sib_val is None or int(sib_val) == w_ms:
                        return top_ms
                return w_ms
    if isinstance(observed_windows, list) and window not in observed_windows:
        return 0
    return top_ms


def aggregate_quota_source(s5: str | None, s7: str | None) -> str:
    return s5 if s5 == s7 and s5 in QUOTA_SOURCES else "unknown"


def aggregate_observed_at_ms(t5: int | None, t7: int | None) -> int | None:
    valid = [int(t) for t in (t5, t7) if isinstance(t, (int, float)) and t > 0]
    return max(valid) if valid else None


QUOTA_WINDOWS = (("5h", "five_hour"), ("7d", "seven_day"))

QUOTA_CORE_TIMEOUT_SEC = 2.0
QUOTA_CORE_MAX_BYTES = 1024 * 1024
QUOTA_CORE_MAX_ITEMS = 256
# quota_cache.json entry schema: v6 adds the .baga size/mtime_ns stamp.
QUOTA_CACHE_VERSION = 6


class QuotaCoreError(RuntimeError):
    """The bundled native quota core failed or returned an invalid response."""


def _is_plain_regular_file(path: Path) -> bool:
    """True only for an existing regular file that is neither a symlink nor a reparse point."""
    try:
        info = os.lstat(path)
    except OSError:
        return False
    if stat.S_ISLNK(info.st_mode) or not stat.S_ISREG(info.st_mode):
        return False
    return not (getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400))


def _quota_core_executable() -> Path:
    """Return the native core: sibling layout first, then the installed app for deployed scripts.

    The %LOCALAPPDATA% probe is limited to the deployed ``~/.local/bin`` layout so repository
    test runs never invoke an executable installed on the host machine.
    """
    here = Path(__file__).resolve().parent
    sibling = here.parent / "claude-local.exe"
    if sibling.is_file():
        return sibling
    if here.name.lower() == "bin" and here.parent.name.lower() == ".local":
        local_app = os.environ.get("LOCALAPPDATA")
        if local_app:
            installed = Path(local_app) / "Programs" / "Claude-Local" / "claude-local.exe"
            if _is_plain_regular_file(installed):
                return installed
    return sibling


def quota_backend() -> str:
    return "rust" if _quota_core_executable().is_file() else "legacy_python"


def _state_to_core(state: tuple) -> dict:
    used, reset, source, observed = state
    return {"used": used, "reset_at": reset, "source": source, "observed_at_ms": observed}


def _state_from_core(state, now_sec: int | None = None) -> tuple:
    if not isinstance(state, dict) or set(state) != {"used", "reset_at", "source", "observed_at_ms"}:
        raise QuotaCoreError("quota core returned an invalid window state")
    used, reset, source, observed = (state.get("used"), state.get("reset_at"), state.get("source"),
                                     state.get("observed_at_ms"))
    if used is not None and (type(used) is not int or not 0 <= used <= 100):
        raise QuotaCoreError("quota core returned invalid usage")
    if reset is not None and (type(reset) is not int or not 0 <= reset <= 253402300799):
        raise QuotaCoreError("quota core returned invalid reset time")
    if source not in QUOTA_SOURCES:
        raise QuotaCoreError("quota core returned invalid source")
    if observed is not None and (type(observed) is not int or not 0 <= observed <= 253402300799999):
        raise QuotaCoreError("quota core returned invalid observation time")
    if (used is None) != (source == "unknown") or (source == "unknown" and reset is not None):
        raise QuotaCoreError("quota core returned inconsistent window state")
    if source == "reset_inferred" and not (
            used == 0 and reset is not None and observed is not None and 0 < observed < reset * 1000
            and (now_sec is None or reset <= now_sec)):
        raise QuotaCoreError("quota core returned invalid reset inference")
    return used, reset, source, observed


def _normalize_window_state(state: tuple, now_sec: int) -> tuple:
    """Mirror the pure Rust rules only for the explicit standalone compatibility path."""
    used, reset, source, observed = state
    observed = observed if observed is not None and observed > 0 else None
    elapsed_evidence = (reset is not None and reset <= now_sec and observed is not None
                        and observed < reset * 1000)
    if source == "reset_inferred":
        return (0, reset, source, observed) if used == 0 and elapsed_evidence else (None, None, "unknown", observed)
    if source == "server_anchor" and used is not None and elapsed_evidence:
        return 0, reset, "reset_inferred", observed
    if source == "unknown" or used is None or reset is None or reset <= now_sec:
        return None, None, "unknown", observed
    return used, reset, source, observed


def _legacy_merge_window_state(current: tuple, candidate: tuple, now_sec: int) -> tuple:
    """Python-only compatibility path used only when the bundled core is absent."""
    original_source = current[2]
    current = _normalize_window_state(current, now_sec)
    candidate = _normalize_window_state(candidate, now_sec)
    cu, cr, cs, ct = current
    nu, nr, ns, nt = candidate
    if nu is None or ns == "unknown":
        return current
    if ns == "reset_inferred" and original_source == "local_estimate":
        return current
    if cs == "reset_inferred" and ns == "local_estimate" and nr is not None and nr > now_sec:
        return candidate
    if cu is None or cs == "unknown":
        if ct is not None and nt is not None and nt < ct:
            return current
        return candidate
    if ct is None and cs == "local_estimate":
        return current
    if ct is not None and nt is None:
        return current
    if ct is not None and nt is not None and nt < ct:
        return current
    if ct == nt and cr != nr:
        return current
    newer_authoritative_server_lowering = (
        ns == "server_anchor" and ct is not None and nt is not None and nt > ct
    )
    if cr == nr and cu > nu and not newer_authoritative_server_lowering:
        return cu, cr, cs, max((value for value in (ct, nt) if value is not None), default=None)
    return candidate


def merge_window_states(current_states: list[tuple], candidate_states: list[tuple], now_sec: int) -> list[tuple]:
    if len(current_states) != len(candidate_states) or len(current_states) > QUOTA_CORE_MAX_ITEMS:
        raise ValueError("invalid quota window batch")
    executable = _quota_core_executable()
    if not executable.is_file():
        return [_legacy_merge_window_state(current, candidate, int(now_sec))
                for current, candidate in zip(current_states, candidate_states)]

    payload = {
        "schema": 1,
        "op": "merge_windows",
        "now_sec": int(now_sec),
        "items": [{"current": _state_to_core(current), "candidate": _state_to_core(candidate)}
                  for current, candidate in zip(current_states, candidate_states)],
    }
    encoded = json.dumps(payload, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    if len(encoded) > QUOTA_CORE_MAX_BYTES:
        raise QuotaCoreError("quota core request exceeds 1 MiB")
    creationflags = getattr(subprocess, "CREATE_NO_WINDOW", 0) if os.name == "nt" else 0
    try:
        completed = subprocess.run(
            [str(executable), "--quota-core"], input=encoded, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, timeout=QUOTA_CORE_TIMEOUT_SEC, check=False,
            shell=False, creationflags=creationflags,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise QuotaCoreError("quota core execution failed") from exc
    if completed.returncode != 0 or len(completed.stdout) > QUOTA_CORE_MAX_BYTES:
        raise QuotaCoreError("quota core returned an error or oversized response")
    try:
        response = json.loads(completed.stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise QuotaCoreError("quota core returned invalid JSON") from exc
    if (not isinstance(response, dict) or set(response) != {"schema", "items"}
            or type(response.get("schema")) is not int or response.get("schema") != 1
            or not isinstance(response.get("items"), list)
            or len(response["items"]) != len(current_states)):
        raise QuotaCoreError("quota core returned an invalid response shape")
    return [_state_from_core(item, int(now_sec)) for item in response["items"]]


def _expired_anchor_state(entry: dict, suffix: str, window: str, now_sec: int) -> tuple | None:
    """Recover an erased window only from its original, same-account server boundary."""
    if entry.get(f"quota_{suffix}_source") == "local_estimate" or (
            entry.get(f"quota_{suffix}_source") is None and entry.get("quota_source") == "local_estimate"):
        return None
    anchor = entry.get("server_anchor")
    if not isinstance(anchor, dict) or not anchor.get("accountUuid"):
        return None
    if entry.get("account_uuid") and entry["account_uuid"] != anchor["accountUuid"]:
        return None
    raw = (anchor.get("utilization") or {}).get(window)
    if not isinstance(raw, dict):
        return None
    raw_used = observed_percentage(raw.get("utilization"))
    if raw_used is None:
        return None
    reset_dt = parse_reset_dt(raw.get("resets_at"))
    if reset_dt is None:
        return None
    reset = int(reset_dt.timestamp())
    observed_windows = entry.get("server_anchor_observed_windows")
    if not raw.get("fetchedAtMs") and isinstance(observed_windows, list) and window not in observed_windows:
        return None
    observed = window_fetched_at_ms(anchor, window)
    if not (0 < observed < reset * 1000 and reset <= now_sec):
        return None
    return 0, reset, "reset_inferred", observed


def entry_window_state(entry: dict, suffix: str, window: str, now_sec: int | None = None) -> tuple[int | None, int | None, str, int | None]:
    """Read one persisted window, retaining legacy global provenance only for compatible entries."""
    anchor = entry.get("server_anchor") if isinstance(entry.get("server_anchor"), dict) else {}
    util = anchor.get("utilization") if isinstance(anchor.get("utilization"), dict) else {}
    anchor_window = util.get(window) if isinstance(util.get(window), dict) else {}
    explicit_source = entry.get(f"quota_{suffix}_source") in QUOTA_SOURCES
    source = entry.get(f"quota_{suffix}_source")
    if source not in QUOTA_SOURCES:
        source = entry.get("quota_source")
        if source not in QUOTA_SOURCES:
            source = "server_anchor" if anchor_fetched_at_ms(anchor) or anchor_window else "unknown"
    observed = entry.get(f"quota_{suffix}_observed_at_ms")
    if not (isinstance(observed, (int, float)) and observed > 0):
        observed = window_fetched_at_ms(anchor, window)
        if not observed and not explicit_source:
            observed = entry.get("quota_observed_at_ms")
    if not (isinstance(observed, (int, float)) and observed > 0):
        observed = None
    used = entry.get(f"quota_{suffix}_used")
    reset = entry.get(f"quota_{suffix}_reset_at")
    if source == "server_anchor" and anchor_window:
        anchor_used = anchor_window.get("utilization")
        anchor_reset = parse_reset_dt(anchor_window.get("resets_at"))
        if anchor_used is not None:
            used = observed_percentage(anchor_used)
        if anchor_reset is not None:
            reset = int(anchor_reset.timestamp())
    try:
        percentage = observed_percentage(used)
        used = int(round(percentage)) if percentage is not None else None
        reset = int(reset) if reset is not None else None
    except (TypeError, ValueError, OverflowError):
        used, reset = None, None
    now_sec = int(time.time()) if now_sec is None else int(now_sec)
    if source == "reset_inferred":
        inferred = _expired_anchor_state(entry, suffix, window, now_sec)
        if inferred is not None and used == 0 and reset == inferred[1] and observed == inferred[3]:
            return inferred
        return None, None, "unknown", int(observed) if observed else None
    if source == "unknown" or used is None:
        inferred = _expired_anchor_state(entry, suffix, window, now_sec)
        if inferred is not None and (observed is None or inferred[3] >= observed):
            return inferred
        return None, None, "unknown", int(observed) if observed else None
    return used, reset, source, int(observed) if observed else None


def info_window_state(info: dict, suffix: str, window: str, now_sec: int | None = None) -> tuple[int | None, int | None, str, int | None]:
    used = info.get(f"used_{suffix}")
    reset = info.get(f"reset_{suffix}_ts")
    source = info.get(f"quota_{suffix}_source")
    explicit_source = source in QUOTA_SOURCES
    if source not in QUOTA_SOURCES:
        source = info.get("quota_source")
    observed = info.get(f"quota_{suffix}_observed_at_ms")
    if not (isinstance(observed, (int, float)) and observed > 0):
        observed = window_fetched_at_ms(info.get("server_anchor"), window)
        if not observed and not explicit_source:
            observed = info.get("quota_observed_at_ms")
    try:
        percentage = observed_percentage(used)
        used = int(round(percentage)) if percentage is not None else None
        reset = int(reset) if reset is not None else None
    except (TypeError, ValueError, OverflowError):
        used, reset = None, None
    if source not in QUOTA_SOURCES:
        source = "server_anchor" if used is not None and anchor_fetched_at_ms(info.get("server_anchor")) else ("local_estimate" if used is not None else "unknown")
    if used is None:
        source = "unknown"
    if source == "unknown":
        inferred = _expired_anchor_state(info, suffix, window, int(time.time()) if now_sec is None else int(now_sec))
        if inferred is not None and (observed is None or inferred[3] >= observed):
            return inferred
    return used, reset, source, int(observed) if isinstance(observed, (int, float)) and observed > 0 else None


def parse_reset_dt(val) -> datetime | None:
    if val is None:
        return None
    if isinstance(val, (int, float)):
        if val > 1_000_000_000:
            return datetime.fromtimestamp(float(val), tz=timezone.utc)
        return None
    if isinstance(val, str):
        s = val.strip()
        if not s:
            return None
        if s.isdigit():
            ts = int(s)
            if ts > 1_000_000_000:
                return datetime.fromtimestamp(float(ts), tz=timezone.utc)
        try:
            return datetime.fromisoformat(s.replace("Z", "+00:00")).astimezone(timezone.utc)
        except Exception:
            return None
    return None


def decrypt_baga(vault_dir: str, master_key: bytes, filename: str) -> bytes:
    from quota_archive import authenticated_chunks

    path = os.path.join(vault_dir, filename)
    with open(path, "rb") as f:
        return b"".join(authenticated_chunks(f, master_key))


def estimate_turn_cost_usd(model: str, usage: dict) -> float:
    """Exact Claude Code 2.1.302 internal qHr model pricing catalog + Xgt geo/tool multipliers."""
    if not isinstance(usage, dict):
        return 0.0
    m = (model or "").lower()
    in_tok = float(usage.get("input_tokens") or 0)
    out_tok = float(usage.get("output_tokens") or 0)
    cr_tok = float(usage.get("cache_read_input_tokens") or 0)
    cc = usage.get("cache_creation")
    if isinstance(cc, dict):
        cw_1h = float(cc.get("ephemeral_1h_input_tokens") or 0)
        cw_5m = float(cc.get("ephemeral_5m_input_tokens") or 0)
    else:
        cw_1h, cw_5m = 0.0, 0.0
    cw_tot = float(usage.get("cache_creation_input_tokens") or 0)
    if cw_tot > cw_1h + cw_5m:
        cw_5m += cw_tot - (cw_1h + cw_5m)

    total_in = in_tok + cr_tok + cw_1h + cw_5m
    if "haiku-5-5" in m or "haiku-5.5" in m:
        if total_in > 100_000:
            p_in, p_out, p_cw5, p_cw1h, p_cr = 0.50, 2.50, 0.625, 1.00, 0.05
        else:
            p_in, p_out, p_cw5, p_cw1h, p_cr = 0.10, 0.50, 0.125, 0.20, 0.01
    elif "3-5-haiku" in m or "3.5-haiku" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 0.80, 4.00, 1.00, 1.60, 0.08
    elif "haiku" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 1.00, 5.00, 1.25, 2.00, 0.10
    elif any(k in m for k in ("opus-5-6", "opus-5.6", "opus-5-5", "opus-5.5")):
        p_in, p_out, p_cw5, p_cw1h, p_cr = 4.00, 20.00, 5.00, 8.00, 0.20
    elif any(
        k in m
        for k in (
            "opus-4-5",
            "opus-4-6",
            "opus-4-7",
            "opus-4-8",
            "opus-5",
            "opus-4.5",
            "opus-4.6",
            "opus-4.7",
            "opus-4.8",
        )
    ):
        p_in, p_out, p_cw5, p_cw1h, p_cr = 5.00, 25.00, 6.25, 10.00, 0.50
    elif "opus" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 15.00, 75.00, 18.75, 30.00, 1.50
    elif any(k in m for k in ("sonnet-5-6", "sonnet-5.6", "sonnet-5-5", "sonnet-5.5")):
        p_in, p_out, p_cw5, p_cw1h, p_cr = 2.00, 10.00, 2.50, 4.00, 0.10
    elif "sonnet-5" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 2.00, 10.00, 2.50, 4.00, 0.20
    elif "mythos-preview" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 25.00, 125.00, 31.25, 50.00, 2.50
    elif any(k in m for k in ("fable-5-2", "fable-5.2", "mythos-5-2", "mythos-5.2")):
        p_in, p_out, p_cw5, p_cw1h, p_cr = 8.00, 40.00, 10.00, 16.00, 0.20
    elif any(k in m for k in ("fable-5-1", "fable-5.1", "mythos-5-1", "mythos-5.1")):
        p_in, p_out, p_cw5, p_cw1h, p_cr = 10.00, 50.00, 12.50, 20.00, 0.25
    elif "fable" in m or "mythos" in m:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 10.00, 50.00, 12.50, 20.00, 1.00
    else:
        p_in, p_out, p_cw5, p_cw1h, p_cr = 3.00, 15.00, 3.75, 6.00, 0.30

    cost = (in_tok * p_in + out_tok * p_out + cw_5m * p_cw5 + cw_1h * p_cw1h + cr_tok * p_cr) / 1_000_000.0
    speed = str(usage.get("speed") or "").strip().lower()
    if speed == "ultrafast" and ("fable-5-2" in m or "fable-5.2" in m):
        cost *= 4.0
    elif speed == "fast":
        if any(k in m for k in ("fable-5-2", "fable-5.2", "opus-4-8", "opus-4.8", "opus-5")):
            cost *= 2.0
        elif any(k in m for k in ("opus-4-6", "opus-4.6", "opus-4-7", "opus-4.7")):
            cost *= 6.0
    if str(usage.get("inference_geo") or "").lower() == "us":
        cost *= 1.1
    st = usage.get("server_tool_use")
    if isinstance(st, dict):
        reqs = float(st.get("web_search_requests") or 0)
        if reqs > 0:
            cost += reqs * 0.01
    return cost


MAX_JSONL_LINE_BYTES = 2 * 1024 * 1024


def _iter_bounded_jsonl_lines(fp: str):
    """Stream .jsonl lines without loading whole files into RAM; skip any single line > 2 MiB."""
    with open(fp, "rb") as bf:
        while True:
            chunk = bf.readline(MAX_JSONL_LINE_BYTES + 1)
            if not chunk:
                break
            if len(chunk) > MAX_JSONL_LINE_BYTES:
                while chunk and not chunk.endswith(b"\n"):
                    chunk = bf.readline(65536)
                continue
            yield chunk.decode("utf-8", errors="replace")


def parse_jsonl_lines_into(
    fp: str,
    lines,
    global_turns: dict[tuple[str, str], tuple[datetime, float]],
    fallback_slices: list[tuple[datetime, float]],
) -> datetime | None:
    """Parse an iterable of .jsonl lines into a shared cross-file deduplicated turn map."""
    file_cs_slices: list[tuple[datetime, float]] = []
    saw_assistant_usage = False
    current_dt: datetime | None = None
    last_dt: datetime | None = None
    prev_cumulative_cost = 0.0

    for line_idx, line in enumerate(lines):
        if len(line) > MAX_JSONL_LINE_BYTES or not line.strip():
            continue
        if '"timestamp"' not in line and '"cost-state"' not in line:
            continue
        try:
            obj = json.loads(line)
        except Exception:
            continue

        ts_str = obj.get("timestamp")
        if isinstance(ts_str, str) and ts_str:
            try:
                current_dt = datetime.fromisoformat(ts_str.replace("Z", "+00:00")).astimezone(timezone.utc)
                if last_dt is None or current_dt > last_dt:
                    last_dt = current_dt
            except Exception:
                pass

        rec_type = obj.get("type")
        if rec_type == "assistant" and current_dt is not None:
            msg = obj.get("message")
            if isinstance(msg, dict):
                usage = msg.get("usage")
                if isinstance(usage, dict):
                    c = estimate_turn_cost_usd(str(msg.get("model") or ""), usage)
                    if c > 0:
                        saw_assistant_usage = True
                        msg_id = str(msg.get("id") or "")
                        req_id = str(obj.get("requestId") or "")
                        dedup_key = (
                            (msg_id, req_id)
                            if (msg_id or req_id)
                            else (f"{fp}#{int(current_dt.timestamp())}", str(line_idx))
                        )
                        global_turns[dedup_key] = (current_dt, c)
        elif rec_type == "cost-state":
            total_cost = float(obj.get("totalCostUSD") or 0.0)
            eff_dt = current_dt
            if eff_dt is None:
                start_ms = obj.get("startTime")
                dur_ms = obj.get("totalDuration") or 0
                if isinstance(start_ms, (int, float)) and start_ms > 0:
                    eff_dt = datetime.fromtimestamp((start_ms + dur_ms) / 1000.0, tz=timezone.utc)
            if eff_dt is not None and total_cost > prev_cumulative_cost:
                delta = total_cost - prev_cumulative_cost
                file_cs_slices.append((eff_dt, delta))
                prev_cumulative_cost = total_cost

    if not saw_assistant_usage:
        fallback_slices.extend(file_cs_slices)
    return last_dt


def collect_session_slices_from_dir(proj_root: str) -> tuple[list[tuple[datetime, float]], datetime | None]:
    global_turns: dict[tuple[str, str], tuple[datetime, float]] = {}
    fallback_slices: list[tuple[datetime, float]] = []
    latest_dt: datetime | None = None
    if not os.path.isdir(proj_root):
        return [], None
    for root, _dirs, files in os.walk(proj_root):
        for fn in files:
            if fn.endswith(".jsonl"):
                fp = os.path.join(root, fn)
                try:
                    file_last_dt = parse_jsonl_lines_into(
                        fp, _iter_bounded_jsonl_lines(fp), global_turns, fallback_slices
                    )
                    if file_last_dt and (latest_dt is None or file_last_dt > latest_dt):
                        latest_dt = file_last_dt
                except Exception:
                    pass
    all_slices = list(global_turns.values()) + fallback_slices
    return all_slices, latest_dt


def inspect_baga_archive(
    vault_dir: str, master_key: bytes, archive: str
) -> tuple[dict, dict, list[tuple[datetime, float]], datetime | None]:
    """Decrypt .baga and unpack only manifest + config/project slots in a single tar.exe call."""
    zst_bytes = decrypt_baga(vault_dir, master_key, archive)
    p_man = subprocess.run(
        [r"C:\Windows\System32\tar.exe", "-xOf", "-", "manifest.json"],
        input=zst_bytes,
        capture_output=True,
    )
    if p_man.returncode != 0 or not p_man.stdout:
        return {}, {}, [], None
    manifest = json.loads(p_man.stdout.decode("utf-8", errors="replace"))
    cj_slot = None
    cred_slot = None
    proj_slot = None
    for idx, src in enumerate(manifest.get("sources", [])):
        p_str = str(src.get("path", "")).replace("\\", "/")
        if p_str.endswith("/.claude.json"):
            cj_slot = idx
        elif p_str.endswith("/.credentials.json"):
            cred_slot = idx
        elif p_str.endswith("/.claude/projects"):
            proj_slot = idx

    targets = [f"data/{s}" for s in (cj_slot, cred_slot, proj_slot) if s is not None]
    if not targets:
        return {}, {}, [], None

    with tempfile.TemporaryDirectory(prefix="claude-local-quota-") as tmpdir:
        p = subprocess.run(
            [r"C:\Windows\System32\tar.exe", "-xf", "-", "-C", tmpdir, *targets],
            input=zst_bytes,
            capture_output=True,
        )
        if p.returncode != 0:
            raise RuntimeError(f"tar extract failed: {p.stderr.decode('utf-8', errors='replace')}")
        baga_cj = {}
        baga_cred = {}
        if cj_slot is not None:
            fp = os.path.join(tmpdir, "data", str(cj_slot))
            if os.path.isfile(fp):
                with open(fp, "r", encoding="utf-8", errors="replace") as f:
                    baga_cj = json.load(f)
        if cred_slot is not None:
            fp = os.path.join(tmpdir, "data", str(cred_slot))
            if os.path.isfile(fp):
                with open(fp, "r", encoding="utf-8", errors="replace") as f:
                    baga_cred = json.load(f)
        proj_dir = os.path.join(tmpdir, "data", str(proj_slot)) if proj_slot is not None else None
        slices, latest_dt = (
            collect_session_slices_from_dir(proj_dir)
            if (proj_dir and os.path.isdir(proj_dir))
            else ([], None)
        )
        return baga_cj, baga_cred, slices, latest_dt


def format_duration(seconds: float) -> str:
    if seconds <= 0:
        return "已重置"
    mins = max(1, int(seconds // 60))
    days = mins // (24 * 60)
    hours = (mins % (24 * 60)) // 60
    rem_mins = mins % 60
    if days > 0:
        return f"{days}天{hours}小时后重置"
    if hours > 0:
        return f"{hours}小时{rem_mins}分后重置"
    return f"{rem_mins}分钟后重置"


def format_compact_eta(seconds: float) -> str:
    if seconds <= 0:
        return "已重置"
    mins = max(1, int(seconds // 60))
    days = mins // 1440
    hours = (mins % 1440) // 60
    rem_mins = mins % 60
    if days > 0:
        return f"{days}d{hours}h"
    if hours > 0:
        return f"{hours}h{rem_mins:02d}m"
    return f"{rem_mins}m"


def walk_5h_blocks(
    slices: list[tuple[datetime, float]],
    after_dt: datetime,
    now_utc: datetime,
) -> tuple[float, datetime | None]:
    """Walk chronological slices after `after_dt` using Anthropic's 5-hour discrete block rule."""
    ordered = sorted((dt, c) for dt, c in slices if dt >= after_dt and c > 0)
    block_end: datetime | None = None
    block_cost = 0.0
    for dt, cost in ordered:
        if block_end is None or dt >= block_end:
            hour_floor = dt.replace(minute=0, second=0, microsecond=0)
            cand_end = hour_floor + timedelta(hours=5)
            if cand_end <= dt:
                cand_end = dt + timedelta(hours=5)
            block_end = cand_end
            block_cost = cost
        else:
            block_cost += cost
    if block_end is not None and now_utc < block_end:
        return block_cost, block_end
    return 0.0, None


def evaluate_quota(
    cj: dict,
    slices: list[tuple[datetime, float]],
    latest_dt: datetime | None,
    plan_str: str,
    now_utc: datetime,
    active_since_dt: datetime | None = None,
) -> dict:
    acc_uuid = ((cj.get("oauthAccount") or {}).get("accountUuid") or "") if isinstance(cj, dict) else ""
    raw_cu = cj.get("cachedUsageUtilization", {}) if isinstance(cj, dict) else {}
    cu_uuid = (raw_cu.get("accountUuid") or "") if isinstance(raw_cu, dict) else ""
    # Validate snapshot accountUuid against oauthAccount.accountUuid
    cu = raw_cu if (isinstance(raw_cu, dict) and (not acc_uuid or not cu_uuid or acc_uuid == cu_uuid)) else {}

    util = cu.get("utilization", {}) if isinstance(cu, dict) else {}
    fetched_ms = anchor_fetched_at_ms(cu) or None
    fetched_5h_ms = window_fetched_at_ms(cu, "five_hour") or fetched_ms
    fetched_7d_ms = window_fetched_at_ms(cu, "seven_day") or fetched_ms
    snap_dt = (
        datetime.fromtimestamp(fetched_ms / 1000.0, tz=timezone.utc)
        if fetched_ms
        else datetime.fromtimestamp(0, tz=timezone.utc)
    )
    snap_5h_dt = (
        datetime.fromtimestamp(fetched_5h_ms / 1000.0, tz=timezone.utc)
        if fetched_5h_ms
        else snap_dt
    )
    snap_7d_dt = (
        datetime.fromtimestamp(fetched_7d_ms / 1000.0, tz=timezone.utc)
        if fetched_7d_ms
        else snap_dt
    )
    mult = tier_multiplier(plan_str)
    default_usd_per_pct_7d = (PRO_WEEKLY_COST_USD * mult) / 100.0
    default_usd_per_pct_5h = (PRO_5H_COST_USD * mult) / 100.0
    usd_per_pct_7d = default_usd_per_pct_7d
    usd_per_pct_5h = default_usd_per_pct_5h

    w7 = util.get("seven_day") or {}
    raw_7d_used = observed_percentage(w7.get("utilization"))
    reset_7d_dt = parse_reset_dt(w7.get("resets_at"))

    w5 = util.get("five_hour") or {}
    raw_5h_used = observed_percentage(w5.get("utilization"))
    reset_5h_dt = parse_reset_dt(w5.get("resets_at"))

    # Adaptive per-account window rate calibration from official snapshot + pre-snapshot slices
    if raw_7d_used is not None and reset_7d_dt is not None and fetched_7d_ms and raw_7d_used >= 15.0:
        snap_w7_start = reset_7d_dt - timedelta(days=7)
        if active_since_dt is not None and active_since_dt > snap_w7_start:
            snap_w7_start = active_since_dt
        cost_before_snap_7d = sum(
            c for dt, c in slices if snap_w7_start <= dt <= snap_7d_dt + timedelta(seconds=5)
        )
        if cost_before_snap_7d >= 5.0 * mult:
            emp_7d = cost_before_snap_7d / raw_7d_used
            if 0.70 * default_usd_per_pct_7d <= emp_7d <= 3.50 * default_usd_per_pct_7d:
                usd_per_pct_7d = emp_7d

    if raw_5h_used is not None and reset_5h_dt is not None and fetched_5h_ms and raw_5h_used >= 15.0:
        snap_w5_start = reset_5h_dt - timedelta(hours=5)
        if active_since_dt is not None and active_since_dt > snap_w5_start:
            snap_w5_start = active_since_dt
        cost_before_snap_5h = sum(
            c for dt, c in slices if snap_w5_start <= dt <= snap_5h_dt + timedelta(seconds=5)
        )
        if cost_before_snap_5h >= 1.5 * mult:
            emp_5h = cost_before_snap_5h / raw_5h_used
            if 0.70 * default_usd_per_pct_5h <= emp_5h <= 3.50 * default_usd_per_pct_5h:
                usd_per_pct_5h = emp_5h

    # --- 7-day weekly window (with automatic multi-week rollover) ---
    if raw_7d_used is not None and reset_7d_dt and now_utc >= reset_7d_dt:
        while now_utc >= reset_7d_dt:
            reset_7d_dt += timedelta(days=7)
        cycle_start_7d = reset_7d_dt - timedelta(days=7)
        if active_since_dt is not None and active_since_dt > cycle_start_7d:
            cycle_start_7d = active_since_dt
        cost_in_cycle = sum(c for dt, c in slices if dt >= cycle_start_7d)
        used_7d = min(100, int(round(cost_in_cycle / usd_per_pct_7d)))
        rem_7d = max(0, 100 - used_7d)
        diff_7d = (reset_7d_dt - now_utc).total_seconds()
        local_7d = reset_7d_dt.astimezone().strftime("%m-%d %H:%M")
        if used_7d == 0:
            note_7d = f"🟢 已满血重置 | {format_duration(diff_7d)} ({local_7d})"
        else:
            note_7d = f"{format_duration(diff_7d)} ({local_7d}) [新周期实时流 ${cost_in_cycle:.2f}]"
    elif raw_7d_used is not None and reset_7d_dt:
        win_start_7d = reset_7d_dt - timedelta(days=7)
        if active_since_dt is not None and active_since_dt > win_start_7d:
            win_start_7d = active_since_dt
        cost_after_snap = sum(
            c for dt, c in slices if dt > snap_7d_dt + timedelta(seconds=5) and dt >= win_start_7d
        )
        extra_7d_pct = (cost_after_snap / usd_per_pct_7d) if usd_per_pct_7d > 0 else 0.0
        used_7d = min(100, int(round(raw_7d_used + extra_7d_pct)))
        rem_7d = max(0, 100 - used_7d)
        diff_7d = (reset_7d_dt - now_utc).total_seconds()
        local_7d = reset_7d_dt.astimezone().strftime("%m-%d %H:%M")
        note_7d = f"{format_duration(diff_7d)} ({local_7d})"
        if cost_after_snap >= 0.15:
            note_7d += f" [实时会话流 +${cost_after_snap:.2f} ≈ +{max(1, int(round(extra_7d_pct)))}%]"
    else:
        win_start_7d = now_utc - timedelta(days=7)
        if active_since_dt is not None and active_since_dt > win_start_7d:
            win_start_7d = active_since_dt
        cost_7d = sum(c for dt, c in slices if dt >= win_start_7d)
        used_7d = min(100, int(round(cost_7d / usd_per_pct_7d)))
        rem_7d = max(0, 100 - used_7d)
        note_7d = f"按近7天会话流实时推算 (${cost_7d:.2f})"

    # --- 5-hour session block window (with automatic discrete block chaining) ---
    eff_reset_5h_dt = reset_5h_dt
    if raw_5h_used is None or reset_5h_dt is None or now_utc >= reset_5h_dt:
        after_dt = reset_5h_dt if reset_5h_dt is not None else (now_utc - timedelta(days=7))
        if active_since_dt is not None and active_since_dt > after_dt:
            after_dt = active_since_dt
        block_cost, active_block_end = walk_5h_blocks(slices, after_dt, now_utc)
        eff_reset_5h_dt = active_block_end
        used_5h = min(100, int(round(block_cost / usd_per_pct_5h)))
        rem_5h = max(0, 100 - used_5h)
        if active_block_end is not None:
            diff_5h = (active_block_end - now_utc).total_seconds()
            local_5h = active_block_end.astimezone().strftime("%H:%M")
            note_5h = f"{format_duration(diff_5h)} ({local_5h}) [实时会话流 ${block_cost:.2f}]"
        else:
            note_5h = "🟢 5h 窗口已重置 (发消息即开启新 5h 周期)"
    else:
        win_start_5h = reset_5h_dt - timedelta(hours=5)
        floor_dt = max(snap_5h_dt + timedelta(seconds=5), win_start_5h)
        cost_after_snap_5h = sum(
            c
            for dt, c in slices
            if dt > floor_dt
            and (active_since_dt is None or dt >= active_since_dt)
            and (now_utc - dt).total_seconds() <= 5 * 3600
        )
        extra_5h_pct = cost_after_snap_5h / usd_per_pct_5h
        used_5h = min(100, int(round(raw_5h_used + extra_5h_pct)))
        rem_5h = max(0, 100 - used_5h)
        diff_5h = (reset_5h_dt - now_utc).total_seconds()
        local_5h = reset_5h_dt.astimezone().strftime("%H:%M")
        note_5h = f"{format_duration(diff_5h)} ({local_5h})"
        if cost_after_snap_5h >= 0.12:
            note_5h += f" [实时会话流 +${cost_after_snap_5h:.2f} ≈ +{max(1, int(round(extra_5h_pct)))}%]"

    if rem_7d == 0:
        note_5h = "⛔ 受 7d 周限额耗尽锁死 (即使 5h 重置也无法调用)"

    # --- Last 1 hour burn rate ---
    cost_last_1h = sum(
        c
        for dt, c in slices
        if 0 <= (now_utc - dt).total_seconds() <= 3600
        and (active_since_dt is None or dt >= active_since_dt)
    )
    burn_pct_5h_per_hr = (cost_last_1h / usd_per_pct_5h) if usd_per_pct_5h > 0 else 0.0

    effective_rem = min(rem_5h, rem_7d)
    fetched_str = (
        snap_dt.astimezone().strftime("%Y-%m-%d %H:%M:%S")
        if fetched_ms
        else "纯会话流推算"
    )
    if active_since_dt is not None:
        acct_dts = [dt for dt, _ in slices if dt >= active_since_dt]
        if fetched_ms:
            acct_dts.append(snap_dt)
        last_active_dt = max(acct_dts, default=None)
    else:
        last_active_dt = max([dt for dt, _ in slices] + ([latest_dt] if latest_dt else []), default=None)
    last_active_str = (
        last_active_dt.astimezone().strftime("%Y-%m-%d %H:%M:%S")
        if last_active_dt
        else fetched_str
    )

    return {
        "used_5h": used_5h,
        "rem_5h": rem_5h,
        "note_5h": note_5h,
        "reset_5h_ts": int(eff_reset_5h_dt.timestamp()) if eff_reset_5h_dt else None,
        "used_7d": used_7d,
        "rem_7d": rem_7d,
        "note_7d": note_7d,
        "reset_7d_ts": int(reset_7d_dt.timestamp()) if reset_7d_dt else None,
        "effective_rem": effective_rem,
        "burn_1h_usd": round(cost_last_1h, 2),
        "burn_5h_pct_hr": round(burn_pct_5h_per_hr, 1),
        "fetched_str": fetched_str,
        "last_active_str": last_active_str,
        "has_quota_data": bool(w5 or w7 or slices),
    }


def render_bar(remain_pct: int, width: int = 16) -> str:
    filled = int(round((remain_pct / 100.0) * width))
    filled = max(0, min(width, filled))
    return "█" * filled + "░" * (width - filled)


def resolve_account_plan(oa: dict | None, acc: dict | None, fallback: str | None = None) -> str:
    oa = oa if isinstance(oa, dict) else {}
    acc = acc if isinstance(acc, dict) else {}
    raw_sub = str(oa.get("subscriptionType") or "").strip()
    sub_low = raw_sub.lower()
    rate_low = str(oa.get("rateLimitTier") or "").strip().lower()
    billing_low = str(acc.get("billingType") or "").strip().lower()
    if sub_low == "ultra":
        return "Ultra"
    if sub_low in ("max", "") and "20x" in rate_low:
        return "Max 20x"
    if sub_low in ("max", "") and "5x" in rate_low:
        return "Max 5x"
    if sub_low == "max":
        return "Max"
    if sub_low == "free":
        return "Free"
    if sub_low == "team":
        return "Team"
    if sub_low == "enterprise":
        return "Enterprise"
    if sub_low == "pro":
        return "Pro"
    if raw_sub:
        return raw_sub.capitalize()
    if billing_low == "free":
        return "Free"
    if "subscription" in billing_low:
        if fallback in ("Pro", "Max", "Max 5x", "Max 20x", "Ultra", "Team", "Enterprise"):
            return fallback
        return "Pro"
    return fallback if fallback else "Pro"


def _plan_disallows_no_5h(plan_val) -> bool:
    if not isinstance(plan_val, str):
        return False
    low = plan_val.strip().lower()
    return low in ("free", "pro", "team", "enterprise") or low.startswith("max")


def format_account(
    cj: dict,
    cred: dict,
    slices: list[tuple[datetime, float]],
    latest_dt: datetime | None,
    now_utc: datetime,
    active_since_dt: datetime | None = None,
) -> dict:
    acc = cj.get("oauthAccount", {}) if isinstance(cj, dict) else {}
    oa = cred.get("claudeAiOauth", {}) if isinstance(cred, dict) else {}

    email = acc.get("emailAddress") or "未知邮箱"
    display = acc.get("displayName") or "未命名"
    org = acc.get("organizationName")
    plan = resolve_account_plan(oa, acc, fallback="Pro")

    exp_ms = oa.get("expiresAt", 0)
    has_refresh = bool(oa.get("refreshToken"))
    raw_rt_exp = oa.get("refreshTokenExpiresAt")
    refresh_token_expires_at = None
    if (isinstance(raw_rt_exp, (int, float)) and not isinstance(raw_rt_exp, bool)
            and math.isfinite(raw_rt_exp) and raw_rt_exp > 0):
        rt_int = int(raw_rt_exp)
        refresh_token_expires_at = rt_int // 1000 if rt_int >= 100_000_000_000 else rt_int
    rem_token_min = round((exp_ms - now_utc.timestamp() * 1000) / 60000.0, 1) if exp_ms else -1
    if rem_token_min > 5:
        auth_str = f"🟢 凭据有效 (余 {int(rem_token_min)} 分钟)"
        auth_status = "valid"
    elif has_refresh:
        auth_str = "🟡 待自动续期 (含 refreshToken)"
        auth_status = "refresh_needed"
    else:
        auth_str = "🔴 需重新登录"
        auth_status = "expired"

    q = evaluate_quota(cj, slices, latest_dt, plan, now_utc, active_since_dt=active_since_dt)
    candidate_anchor = clean_anchor_percentages(cj.get("cachedUsageUtilization"))
    if not isinstance(candidate_anchor, dict) or (acc.get("accountUuid") and candidate_anchor.get("accountUuid") != acc.get("accountUuid")):
        candidate_anchor = None
    window_results = {}
    for suffix, window, used_key, reset_key, span in (
        ("5h", "five_hour", "used_5h", "reset_5h_ts", timedelta(hours=5)),
        ("7d", "seven_day", "used_7d", "reset_7d_ts", timedelta(days=7)),
    ):
        raw_window = (((candidate_anchor or {}).get("utilization") or {}).get(window) or {})
        raw_reset = parse_reset_dt(raw_window.get("resets_at"))
        raw_used = observed_percentage(raw_window.get("utilization"))
        observed = window_fetched_at_ms(candidate_anchor, window) or None
        if (raw_used is not None and raw_reset is not None and raw_reset > now_utc
                and observed and q.get(used_key) is not None):
            snap_win_dt = datetime.fromtimestamp(observed / 1000.0, tz=timezone.utc)
            floor_dt = max(snap_win_dt + timedelta(seconds=5), raw_reset - span)
            if active_since_dt is not None and active_since_dt > floor_dt:
                floor_dt = active_since_dt
            post_snap_local_ms = max(
                (int(dt.timestamp() * 1000) for dt, cost in slices if floor_dt < dt <= now_utc and cost > 0),
                default=None,
            )
            if post_snap_local_ms is not None and q[used_key] > int(round(raw_used)):
                state = (q[used_key], q[reset_key], "local_estimate", max(observed, post_snap_local_ms))
            else:
                state = (int(round(raw_used)), q[reset_key], "server_anchor", observed)
        else:
            evidence_start = max(now_utc - span, active_since_dt or (now_utc - span))
            local_evidence = active_since_dt is not None and any(
                evidence_start <= dt <= now_utc and cost > 0 for dt, cost in slices
            )
            local_reset = q.get(reset_key)
            local_reset_dt = datetime.fromtimestamp(local_reset, tz=timezone.utc) if local_reset else None
            if local_evidence and q.get(used_key) is not None and local_reset_dt and local_reset_dt > now_utc:
                observed_local = max((int(dt.timestamp() * 1000) for dt, cost in slices
                                      if evidence_start <= dt <= now_utc and cost > 0), default=None)
                state = (q[used_key], local_reset, "local_estimate", observed_local)
            else:
                state = (None, None, "unknown", observed)
                inferred = _expired_anchor_state(
                    {"server_anchor": candidate_anchor, "account_uuid": acc.get("accountUuid")},
                    suffix, window, int(now_utc.timestamp()))
                if inferred is not None:
                    state = inferred
        used, reset, source, observed = state
        q[used_key] = used
        q[f"rem_{suffix}"] = max(0, 100 - used) if used is not None else None
        q[reset_key] = reset
        if source == "reset_inferred":
            q[f"note_{suffix}"] = suffix
        window_results[suffix] = state
    quota_source = aggregate_quota_source(window_results["5h"][2], window_results["7d"][2])
    no_5h_limit = bool(
        isinstance(candidate_anchor, dict)
        and candidate_anchor.get("no_five_hour") is True
        and window_results["5h"][0] is None
    )
    if no_5h_limit and window_results["7d"][2] in QUOTA_SOURCES and window_results["7d"][2] != "unknown":
        quota_source = window_results["7d"][2]
    fable_7d_used = None
    fable_7d_reset = None
    if isinstance(candidate_anchor, dict) and isinstance(candidate_anchor.get("scoped_fable_7d"), dict):
        sf = candidate_anchor["scoped_fable_7d"]
        sf_pct = observed_percentage(sf.get("pct"))
        sf_reset = sf.get("resetsAt")
        if sf_pct is not None and isinstance(sf_reset, int) and sf_reset > int(now_utc.timestamp()):
            fable_7d_used = sf_pct
            fable_7d_reset = sf_reset
    if all(window_results[s][0] is not None for s in ("5h", "7d")):
        q["effective_rem"] = min(q["rem_5h"], q["rem_7d"])
    elif no_5h_limit and window_results["7d"][0] is not None:
        q["effective_rem"] = q["rem_7d"]
    else:
        q["effective_rem"] = None
    if q["effective_rem"] == 0:
        avail_badge = "🔴 额度已耗尽 (不可用)"
    elif q["effective_rem"] is None:
        avail_badge = "⚪ 额度未知"
    elif q["effective_rem"] <= 20:
        avail_badge = f"🟠 额度紧张 (可用 {q['effective_rem']}%)"
    else:
        avail_badge = f"🟢 额度充足 (可用 {q['effective_rem']}%)"

    return {
        "display": display,
        "email": email,
        "organization": org,
        "account_uuid": acc.get("accountUuid"),
        "organization_uuid": acc.get("organizationUuid"),
        "quota_identity": quota_identity(acc),
        "quota_observed_at_ms": aggregate_observed_at_ms(window_results["5h"][3], window_results["7d"][3]),
        "quota_source": quota_source,
        "quota_5h_source": window_results["5h"][2],
        "quota_7d_source": window_results["7d"][2],
        "quota_5h_observed_at_ms": window_results["5h"][3],
        "quota_7d_observed_at_ms": window_results["7d"][3],
        "quota_no_5h_limit": no_5h_limit,
        "quota_7d_fable_used": fable_7d_used,
        "quota_7d_fable_reset_at": fable_7d_reset,
        "refresh_token_expires_at": refresh_token_expires_at,
        "server_anchor": candidate_anchor,
        "plan": plan,
        "auth_status": auth_status,
        "auth_expires_at": int(exp_ms) if exp_ms else None,
        "auth_has_refresh": has_refresh,
        "auth_str": auth_str,
        "avail_badge": avail_badge,
        **q,
    }


def apply_ledger_fallback_to_account(info: dict, ledger_accounts: dict, saved_at_ms: int, now_utc: datetime) -> None:
    email_key = (info.get("email") or "").strip().lower()
    if not email_key:
        return
    entry = ledger_account(ledger_accounts, email_key, info)
    if not entry:
        return
    if not same_quota_account(info, entry):
        return
    # A legacy row with neither identity nor account/organization anchors is not
    # safe to apply merely because its email matches.
    anchor = entry.get("server_anchor") if isinstance(entry.get("server_anchor"), dict) else {}
    if not entry.get("quota_identity") and not (entry.get("account_uuid") or anchor.get("accountUuid")):
        return

    now_sec = int(now_utc.timestamp())
    suffixes = [suffix for suffix, _ in QUOTA_WINDOWS]
    current_states = [info_window_state(info, suffix, window, now_sec) for suffix, window in QUOTA_WINDOWS]
    candidate_states = [entry_window_state(entry, suffix, window, now_sec) for suffix, window in QUOTA_WINDOWS]
    merged_states = merge_window_states(current_states, candidate_states, now_sec)
    merged = {}
    for (suffix, _), state in zip(QUOTA_WINDOWS, merged_states):
        used, reset, source, observed = state
        merged[suffix] = (used, reset, source, observed)
        info[f"used_{suffix}"] = used
        info[f"reset_{suffix}_ts"] = reset
        info[f"quota_{suffix}_source"] = source
        info[f"quota_{suffix}_observed_at_ms"] = observed
        info[f"rem_{suffix}"] = max(0, 100 - used) if used is not None else None
        if used is None:
            info[f"note_{suffix}"] = "额度未知"
        elif source == "reset_inferred":
            info[f"note_{suffix}"] = suffix
        else:
            reset_dt = datetime.fromtimestamp(reset, tz=timezone.utc)
            diff = (reset_dt - now_utc).total_seconds()
            local = reset_dt.astimezone().strftime("%m-%d %H:%M" if suffix == "7d" else "%H:%M")
            info[f"note_{suffix}"] = f"{format_duration(diff)} ({local})"

    info["quota_source"] = aggregate_quota_source(merged["5h"][2], merged["7d"][2])
    info["quota_observed_at_ms"] = aggregate_observed_at_ms(merged["5h"][3], merged["7d"][3])
    # The server anchor is a cache of per-window evidence; retain the ledger's
    # merged copy so an unobserved window is not lost on the next write.
    if entry.get("server_anchor"):
        info["server_anchor"] = entry["server_anchor"]
    if entry.get("plan") == "Ultra" and not info.get("plan_tier_cleared") and info.get("plan") in (None, "Max", "Pro / Max"):
        info["plan"] = "Ultra"
    eff_anchor = info.get("server_anchor") if isinstance(info.get("server_anchor"), dict) else {}
    no_5h_limit = bool(
        not _plan_disallows_no_5h(info.get("plan"))
        and (eff_anchor.get("no_five_hour") is True or entry.get("quota_no_5h_limit") is True)
        and merged["5h"][0] is None
    )
    info["quota_no_5h_limit"] = no_5h_limit
    if no_5h_limit and merged["7d"][2] in QUOTA_SOURCES and merged["7d"][2] != "unknown":
        info["quota_source"] = merged["7d"][2]
    sf = eff_anchor.get("scoped_fable_7d")
    if isinstance(sf, dict) and isinstance(sf.get("resetsAt"), int) and sf["resetsAt"] > now_sec:
        sf_pct = observed_percentage(sf.get("pct"))
        if sf_pct is not None:
            info["quota_7d_fable_used"] = sf_pct
            info["quota_7d_fable_reset_at"] = sf["resetsAt"]
    if all(merged[s][0] is not None for s in ("5h", "7d")):
        info["effective_rem"] = min(info["rem_5h"], info["rem_7d"])
        if info["effective_rem"] == 0:
            info["avail_badge"] = "🔴 额度已耗尽 (不可用)"
        elif info["effective_rem"] <= 20:
            info["avail_badge"] = f"🟠 额度紧张 (可用 {info['effective_rem']}%)"
        else:
            info["avail_badge"] = f"🟢 额度充足 (可用 {info['effective_rem']}%)"
    elif no_5h_limit and merged["7d"][0] is not None:
        info["effective_rem"] = info["rem_7d"]
        if info["effective_rem"] == 0:
            info["avail_badge"] = "🔴 额度已耗尽 (不可用)"
        elif info["effective_rem"] <= 20:
            info["avail_badge"] = f"🟠 额度紧张 (可用 {info['effective_rem']}%)"
        else:
            info["avail_badge"] = f"🟢 额度充足 (可用 {info['effective_rem']}%)"
    else:
        info["effective_rem"] = None
        info["avail_badge"] = "⚪ 额度未知"


class LedgerUnavailable(OSError):
    """An existing quota store cannot be used as a write base (corrupt or unreadable)."""


def quarantine_corrupt_file(path: str | os.PathLike) -> str:
    """Atomically move a corrupt store aside as ``<name>.corrupt.<UTC>``; caller holds the writer lock."""
    base = f"{os.fspath(path)}.corrupt.{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')}"
    target = base
    suffix = 0
    while os.path.lexists(target):
        suffix += 1
        target = f"{base}-{suffix}"
    os.replace(os.fspath(path), target)
    return target


def _parse_ledger_bytes(raw: bytes) -> dict | None:
    try:
        data = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        return None
    if isinstance(data, dict) and isinstance(data.get("accounts"), dict):
        return data
    return None


def load_ledger(app_dir: str, *, for_write: bool = False) -> dict:
    """Read quota_ledger.json.

    Display paths (default) treat any unreadable/corrupt ledger as empty and never write.
    The writer path (``for_write=True``, writer lock held) only starts empty when the file
    is absent: transient OSErrors propagate, and a corrupt ledger is quarantined to
    ``quota_ledger.json.corrupt.<UTC>`` before refusing this write with LedgerUnavailable.
    """
    ledger_path = os.path.join(app_dir, "quota_ledger.json")
    if not for_write:
        try:
            with open(ledger_path, "rb") as f:
                data = _parse_ledger_bytes(f.read())
        except OSError:
            data = None
        return data if data is not None else {"accounts": {}}
    try:
        with open(ledger_path, "rb") as f:
            raw = f.read()
    except FileNotFoundError:
        return {"accounts": {}}
    data = _parse_ledger_bytes(raw)
    if data is None:
        quarantine_corrupt_file(ledger_path)
        raise LedgerUnavailable("quota ledger is corrupt; quarantined and write refused")
    return data


@contextmanager
def ledger_writer_lock(app_dir: str):
    """Serialize statusLine/CLI writers without locking Claude's own files."""
    with open(os.path.join(app_dir, ".quota-writer.lock"), "a+b") as lock:
        lock.seek(0, os.SEEK_END)
        if lock.tell() == 0:
            lock.write(b"0")
            lock.flush()
        acquired = False
        for _ in range(250):
            lock.seek(0)
            try:
                if os.name == "nt":
                    import msvcrt
                    msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                else:
                    import fcntl
                    fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                acquired = True
                break
            except OSError:
                time.sleep(0.01)
        if not acquired:
            raise TimeoutError("quota ledger writer busy")
        try:
            yield
        finally:
            lock.seek(0)
            if os.name == "nt":
                import msvcrt
                msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                import fcntl
                fcntl.flock(lock.fileno(), fcntl.LOCK_UN)


def save_ledger_and_sync_sqlite(app_dir: str, vault_dir: str, accounts_out: list[dict], now_utc: datetime) -> bool:
    """Locked ledger + summary write; False means this write was abandoned (fail-closed)."""
    # A missing local directory is the migration/staging window: never recreate it
    # or fall back to the official application's data root.
    if not os.path.isdir(app_dir):
        return False
    try:
        with ledger_writer_lock(app_dir):
            _save_ledger_and_sync_sqlite(app_dir, vault_dir, accounts_out, now_utc)
    except (OSError, TimeoutError, QuotaCoreError, sqlite3.Error):
        return False
    return True


def anchor_fetched_at_ms(anchor) -> int:
    value = anchor.get("fetchedAtMs") if isinstance(anchor, dict) else None
    return int(value) if isinstance(value, (int, float)) and value > 0 else 0


def _save_ledger_and_sync_sqlite(app_dir: str, vault_dir: str, accounts_out: list[dict], now_utc: datetime) -> None:
    now_sec = int(now_utc.timestamp())
    ledger = load_ledger(app_dir, for_write=True)
    accs = ledger.setdefault("accounts", {})
    accepted_accounts = []
    for item in accounts_out:
        if item.get("role") not in ("current", "saved"):
            continue
        email = (item.get("email") or "").strip()
        if not email or "@" not in email:
            continue
        key = email.lower()
        prev_entry = accs.get(key) if isinstance(accs.get(key), dict) else {}
        if prev_entry and not same_quota_account(item, prev_entry):
            # Preserve the legacy/other-organization slot; a new observation gets
            # its own provenance-qualified slot without changing archive/HMAC IDs.
            if not item.get("quota_identity"):
                continue
            key += "#" + item["quota_identity"]
            prev_entry = accs.get(key) or {}
        elif item.get("quota_identity"):
            dup_key = key + "#" + item["quota_identity"]
            dup_entry = accs.get(dup_key)
            if isinstance(dup_entry, dict) and same_quota_account(item, dup_entry):
                accs.pop(dup_key, None)
                if int(dup_entry.get("quota_observed_at_ms") or 0) > int(prev_entry.get("quota_observed_at_ms") or 0):
                    prev_entry = dup_entry
        prev_anchor = clean_anchor_percentages(prev_entry.get("server_anchor"))
        incoming_anchor = clean_anchor_percentages(item.get("server_anchor"))
        incoming_ms = anchor_fetched_at_ms(incoming_anchor)
        # Inputs are computed before acquiring this lock. Each window is merged
        # by its own observed time below, so a partial/older anchor cannot erase
        # another window's newer observation.
        if not incoming_anchor and int(prev_entry.get("updated_at_sec") or 0) > now_sec:
            continue
        item = dict(item)
        observed = item.get("server_anchor_observed_windows")
        explicit_no_5h = isinstance(incoming_anchor, dict) and incoming_anchor.get("no_five_hour") is True
        if explicit_no_5h:
            item["plan"] = "Ultra"
        elif prev_entry.get("plan") == "Ultra" and not item.get("plan_tier_cleared") and item.get("plan") in (None, "Max", "Pro / Max"):
            item["plan"] = "Ultra"
        plan_blocks_no_5h = (not explicit_no_5h) and _plan_disallows_no_5h(item.get("plan"))
        if (isinstance(incoming_anchor, dict) and isinstance(prev_anchor, dict)
                and incoming_anchor.get("accountUuid")
                and incoming_anchor.get("accountUuid") == prev_anchor.get("accountUuid")
                ):
            utilization = dict(incoming_anchor.get("utilization") or {})
            previous_utilization = prev_anchor.get("utilization") or {}
            baseline_ms = int(item.get("server_anchor_base_fetched_at_ms") or 0)
            for window, suffix in (("five_hour", "5h"), ("seven_day", "7d")):
                if window == "five_hour" and explicit_no_5h and incoming_ms >= window_fetched_at_ms(prev_anchor, "five_hour"):
                    utilization.pop("five_hour", None)
                    continue
                previous_window_ms = window_fetched_at_ms(prev_anchor, window)
                incoming_window_ms = window_fetched_at_ms(incoming_anchor, window)
                stale_window = previous_window_ms > 0 and incoming_window_ms > 0 and incoming_window_ms < previous_window_ms
                window_observed = window in observed if isinstance(observed, list) else True
                if ((not window_observed or stale_window) and window in previous_utilization
                        and (window not in utilization or stale_window or anchor_fetched_at_ms(prev_anchor) > baseline_ms)):
                    previous_window = dict(previous_utilization[window])
                    previous_window.setdefault("fetchedAtMs", previous_window_ms or anchor_fetched_at_ms(prev_anchor))
                    utilization[window] = previous_window
                    old_used, old_reset, old_source, old_observed = entry_window_state(prev_entry, suffix, window, now_sec)
                    item[f"used_{suffix}"] = old_used
                    item[f"reset_{suffix}_ts"] = old_reset
                    item[f"quota_{suffix}_source"] = old_source
                    item[f"quota_{suffix}_observed_at_ms"] = old_observed
            merged_anchor_ms = max(anchor_fetched_at_ms(incoming_anchor), anchor_fetched_at_ms(prev_anchor))
            if not isinstance(observed, list) and anchor_fetched_at_ms(prev_anchor) > anchor_fetched_at_ms(incoming_anchor):
                incoming_anchor = dict(prev_anchor)
                if plan_blocks_no_5h:
                    incoming_anchor.pop("no_five_hour", None)
            else:
                incoming_anchor = {**incoming_anchor, "fetchedAtMs": merged_anchor_ms, "utilization": utilization}
                if "five_hour" in utilization or plan_blocks_no_5h:
                    incoming_anchor.pop("no_five_hour", None)
                elif explicit_no_5h:
                    incoming_anchor["no_five_hour"] = True
                elif prev_anchor.get("no_five_hour") is True and item.get("plan") == "Ultra" and not item.get("plan_tier_cleared"):
                    incoming_anchor["no_five_hour"] = True
                else:
                    incoming_anchor.pop("no_five_hour", None)
                prev_sf = prev_anchor.get("scoped_fable_7d")
                inc_sf = incoming_anchor.get("scoped_fable_7d")
                if inc_sf is None and isinstance(prev_sf, dict) and int(prev_sf.get("resetsAt") or 0) > now_sec:
                    incoming_anchor["scoped_fable_7d"] = dict(prev_sf)
                elif isinstance(inc_sf, dict) and isinstance(prev_sf, dict):
                    if int(prev_sf.get("fetchedAtMs") or 0) > int(inc_sf.get("fetchedAtMs") or 0) and int(prev_sf.get("resetsAt") or 0) > now_sec:
                        incoming_anchor["scoped_fable_7d"] = dict(prev_sf)
        elif isinstance(incoming_anchor, dict) and plan_blocks_no_5h:
            incoming_anchor = dict(incoming_anchor)
            incoming_anchor.pop("no_five_hour", None)
        current_states = [entry_window_state(prev_entry, suffix, window, now_sec) for suffix, window in QUOTA_WINDOWS]
        if isinstance(incoming_anchor, dict) and incoming_anchor.get("no_five_hour") is True and "five_hour" not in (incoming_anchor.get("utilization") or {}):
            current_states[0] = (None, None, "unknown", None)
        incoming_states = [info_window_state(item, suffix, window, now_sec) for suffix, window in QUOTA_WINDOWS]
        merged_values = merge_window_states(current_states, incoming_states, now_sec)
        merged_states = {}
        for idx_w, ((suffix, _), state) in enumerate(zip(QUOTA_WINDOWS, merged_values)):
            inc_u, inc_r, inc_s, inc_t = incoming_states[idx_w]
            if inc_u == 100 and inc_r is None and inc_s == "server_anchor" and inc_t is not None:
                cur_u, cur_r, cur_s, cur_t = current_states[idx_w]
                if cur_t is None or inc_t >= cur_t:
                    kept_reset = cur_r if (cur_r is not None and cur_r > now_sec) else None
                    state = (100, kept_reset, "server_anchor", inc_t)
            merged_states[suffix] = state
        for suffix, _ in QUOTA_WINDOWS:
            used, reset, source, observed_at = merged_states[suffix]
            item[f"used_{suffix}"] = used
            item[f"reset_{suffix}_ts"] = reset
            item[f"quota_{suffix}_source"] = source
            item[f"quota_{suffix}_observed_at_ms"] = observed_at
        if incoming_anchor is None and isinstance(prev_anchor, dict) and plan_blocks_no_5h:
            prev_anchor = dict(prev_anchor)
            prev_anchor.pop("no_five_hour", None)
        eff_anchor = incoming_anchor if isinstance(incoming_anchor, dict) else (prev_anchor if isinstance(prev_anchor, dict) else {})
        no_5h_active = bool(
            not plan_blocks_no_5h
            and eff_anchor.get("no_five_hour") is True
            and merged_states["5h"][0] is None
        )
        item["quota_no_5h_limit"] = no_5h_active
        agg_src = aggregate_quota_source(merged_states["5h"][2], merged_states["7d"][2])
        if no_5h_active and merged_states["7d"][2] in QUOTA_SOURCES and merged_states["7d"][2] != "unknown":
            agg_src = merged_states["7d"][2]
        item["quota_source"] = agg_src
        item["quota_observed_at_ms"] = aggregate_observed_at_ms(merged_states["5h"][3], merged_states["7d"][3])
        sf_entry = eff_anchor.get("scoped_fable_7d")
        if isinstance(sf_entry, dict) and int(sf_entry.get("resetsAt") or 0) > now_sec and observed_percentage(sf_entry.get("pct")) is not None:
            item["quota_7d_fable_used"] = observed_percentage(sf_entry.get("pct"))
            item["quota_7d_fable_reset_at"] = int(sf_entry["resetsAt"])
        else:
            item["quota_7d_fable_used"] = None
            item["quota_7d_fable_reset_at"] = None
        if item.get("refresh_token_expires_at") is None and prev_entry.get("refresh_token_expires_at") is not None:
            item["refresh_token_expires_at"] = prev_entry.get("refresh_token_expires_at")
        item["server_anchor"] = incoming_anchor
        accepted_accounts.append(item)
        accs[key] = {
            "email": email,
            "display_name": item.get("display"),
            "organization": item.get("organization"),
            "account_uuid": item.get("account_uuid") or prev_entry.get("account_uuid"),
            "organization_uuid": item.get("organization_uuid") or prev_entry.get("organization_uuid"),
            "quota_identity": item.get("quota_identity") or prev_entry.get("quota_identity"),
            "quota_observed_at_ms": item.get("quota_observed_at_ms"),
            "quota_source": item.get("quota_source") or "unknown",
            "quota_5h_source": item.get("quota_5h_source") or "unknown",
            "quota_7d_source": item.get("quota_7d_source") or "unknown",
            "quota_5h_observed_at_ms": item.get("quota_5h_observed_at_ms"),
            "quota_7d_observed_at_ms": item.get("quota_7d_observed_at_ms"),
            "plan": item.get("plan"),
            "auth_status": item.get("auth_status"),
            "quota_5h_used": item.get("used_5h"),
            "quota_5h_reset_at": item.get("reset_5h_ts"),
            "quota_7d_used": item.get("used_7d"),
            "quota_7d_reset_at": item.get("reset_7d_ts"),
            "quota_no_5h_limit": no_5h_active,
            **(
                {
                    "quota_7d_fable_used": item["quota_7d_fable_used"],
                    "quota_7d_fable_reset_at": item["quota_7d_fable_reset_at"],
                }
                if item.get("quota_7d_fable_used") is not None and item.get("quota_7d_fable_reset_at") is not None
                else {}
            ),
            **(
                {"refresh_token_expires_at": item["refresh_token_expires_at"]}
                if item.get("refresh_token_expires_at") is not None
                else {}
            ),
            "updated_at_sec": now_sec,
            **(
                {"server_anchor": item.get("server_anchor") or prev_anchor}
                if (item.get("server_anchor") or prev_anchor)
                else {}
            ),
        }
    if not accepted_accounts:
        return
    ledger_path = os.path.join(app_dir, "quota_ledger.json")
    temporary_path = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=app_dir,
                                         prefix=".quota-", suffix=".tmp", delete=False) as f:
            temporary_path = f.name
            json.dump(ledger, f, ensure_ascii=False, indent=2)
            f.flush()
            os.fsync(f.fileno())
        os.replace(temporary_path, ledger_path)
        temporary_path = None
    finally:
        if temporary_path and os.path.isfile(temporary_path):
            os.unlink(temporary_path)

    db_path = os.path.join(vault_dir, "identities.sqlite")
    if not os.path.isfile(db_path):
        return
    # mode=rw never creates a database; BEGIN IMMEDIATE takes the write lock up front so the
    # read-merge-write of summaries cannot interleave with the Rust writer. sqlite3.Error
    # propagates: save_ledger_and_sync_sqlite() abandons the write, online callers map it
    # to `unavailable`.
    conn = sqlite3.connect(f"{Path(db_path).resolve().as_uri()}?mode=rw", uri=True,
                           timeout=5.0, isolation_level=None)
    try:
        conn.execute("BEGIN IMMEDIATE")
        try:
            _sync_identity_summaries(conn, accepted_accounts)
            conn.execute("COMMIT")
        except BaseException:
            try:
                conn.execute("ROLLBACK")
            except sqlite3.Error:
                pass
            raise
    finally:
        conn.close()


# Rust-owned WebMetadata keys that a None from Python must never clear.
# === BEGIN GENERATED SPEC:summary_keep_keys ===
_SUMMARY_KEEP_KEYS = (
    "proxy",
    "subscription_expires_at",
    "subscription_renews_at",
    "manual_resets_remaining",
    "manual_resets_valid_until",
    "manual_resets_grant_ends_at",
    "manual_resets_grants",
    "metadata_observed_at_ms",
    "billing_observed_at_ms",
    "manual_resets_observed_at_ms",
)
# === END GENERATED SPEC:summary_keep_keys ===


def _merge_identity_summary(prev: dict, new_sum: dict) -> dict:
    """Start from every previous key, then overlay Python-owned values.

    Python keys whose new value is None are cleared (unless listed in _SUMMARY_KEEP_KEYS);
    keys Python does not own (e.g. Rust WebMetadata subscription_*_ymd, kyc_*) survive.
    """
    merged = dict(prev)
    for key, value in new_sum.items():
        if value is None:
            if key in _SUMMARY_KEEP_KEYS and prev.get(key) is not None:
                continue
            merged.pop(key, None)
        else:
            merged[key] = value
    # Remove None values to match Rust skip_serializing_if = Option::is_none
    return {k: v for k, v in merged.items() if v is not None}


def _sync_identity_summaries(conn: sqlite3.Connection, accepted_accounts: list[dict]) -> None:
    cur = conn.cursor()
    # Prune orphan rows not matching any non-empty identity record
    cur.execute("DELETE FROM identity_summaries WHERE id NOT IN (SELECT id FROM identities WHERE empty = 0)")
    rows = cur.execute("SELECT id, name FROM identities WHERE empty = 0").fetchall()
    existing_sums = {}
    for sid, sjson in cur.execute("SELECT id, summary FROM identity_summaries").fetchall():
        try:
            parsed_sum = json.loads(sjson)
        except (TypeError, ValueError):
            parsed_sum = None
        existing_sums[sid] = parsed_sum if isinstance(parsed_sum, dict) else {}

    by_email = {
        (a.get("email") or "").lower(): a
        for a in accepted_accounts
        if a.get("role") in ("current", "saved") and a.get("email")
    }
    by_identity = {a.get("quota_identity"): a for a in accepted_accounts if a.get("quota_identity")}
    for ident_id, ident_name in rows:
        prev = existing_sums.get(ident_id) or {}
        email_lower = (prev.get("email") or "").lower()
        matched = by_identity.get(prev.get("quota_identity")) or by_email.get(email_lower)
        if not matched:
            for a in accepted_accounts:
                if a.get("id") == ident_id:
                    matched = a
                    break
        if not matched:
            continue
        if prev.get("quota_identity") and matched.get("quota_identity") != prev["quota_identity"]:
            continue
        resolved_plan = matched.get("plan") or prev.get("plan") or "Pro"
        if prev.get("plan") == "Ultra" and not matched.get("plan_tier_cleared") and resolved_plan in ("Max", "Pro / Max"):
            resolved_plan = "Ultra"
        raw_no_5h = bool(matched.get("quota_no_5h_limit")) if matched.get("quota_no_5h_limit") is not None else bool(prev.get("quota_no_5h_limit") and matched.get("used_5h") is None)
        if _plan_disallows_no_5h(resolved_plan):
            raw_no_5h = False
        raw_rested_5h = (
            bool(matched.get("quota_5h_rested"))
            if matched.get("quota_5h_rested") is not None
            else bool(
                prev.get("quota_5h_rested") is True
                and not raw_no_5h
                and matched.get("used_5h") is None
                and matched.get("quota_5h_source") in (None, "unknown")
                and matched.get("used_7d") is not None
                and matched.get("quota_7d_source") not in (None, "unknown")
            )
        )
        new_sum = {
            "display_name": matched.get("display") or prev.get("display_name"),
            "email": matched.get("email") or prev.get("email"),
            "organization": matched.get("organization") or prev.get("organization"),
            "plan": resolved_plan,
            "auth_status": matched.get("auth_status") or prev.get("auth_status"),
            "quota_5h_used": matched.get("used_5h"),
            "quota_5h_reset_at": matched.get("reset_5h_ts"),
            "quota_7d_used": matched.get("used_7d"),
            "quota_7d_reset_at": matched.get("reset_7d_ts"),
            "quota_no_5h_limit": raw_no_5h,
            "quota_5h_rested": True if raw_rested_5h else None,
            "quota_7d_fable_used": matched.get("quota_7d_fable_used"),
            "quota_7d_fable_reset_at": matched.get("quota_7d_fable_reset_at"),
            "quota_checked": True,
            "quota_version": CURRENT_QUOTA_VERSION,
            "quota_identity": matched.get("quota_identity") or prev.get("quota_identity"),
            "quota_observed_at_ms": matched.get("quota_observed_at_ms") or prev.get("quota_observed_at_ms"),
            "quota_source": matched.get("quota_source") or "unknown",
            "quota_5h_source": matched.get("quota_5h_source") or "unknown",
            "quota_7d_source": matched.get("quota_7d_source") or "unknown",
            "quota_5h_observed_at_ms": matched.get("quota_5h_observed_at_ms") or prev.get("quota_5h_observed_at_ms"),
            "quota_7d_observed_at_ms": matched.get("quota_7d_observed_at_ms") or prev.get("quota_7d_observed_at_ms"),
            "auth_expires_at": matched.get("auth_expires_at") or prev.get("auth_expires_at"),
            "refresh_token_expires_at": matched.get("refresh_token_expires_at") or prev.get("refresh_token_expires_at"),
            "auth_has_refresh": (
                matched.get("auth_has_refresh")
                if matched.get("auth_has_refresh") is not None
                else prev.get("auth_has_refresh")
            ),
        }
        clean_sum = _merge_identity_summary(prev, new_sum)
        cur.execute(
            "INSERT INTO identity_summaries(id, summary) VALUES(?1, ?2) "
            "ON CONFLICT(id) DO UPDATE SET summary = excluded.summary",
            (ident_id, json.dumps(clean_sum, ensure_ascii=False)),
        )


_SLOT_ID_RE = re.compile(r"^[0-9a-f]{32}$")
_REPARSE_ATTR = getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)


def _is_safe_no_reparse_dir(path: Path) -> bool:
    try:
        info = path.lstat()
    except OSError:
        return False
    if stat.S_ISLNK(info.st_mode) or not stat.S_ISDIR(info.st_mode):
        return False
    if getattr(info, "st_file_attributes", 0) & _REPARSE_ATTR:
        return False
    return True


def _classify_claude_config_dir(env_claude_dir: str | None, app_dir: str) -> tuple[bool, str | None, bool]:
    """Identify symlink-safe managed slots under %APPDATA%\\ai.local.claude-local\\cli-slots\\<32-hex>."""
    if not env_claude_dir:
        return False, None, False
    cfg_abs = os.path.abspath(env_claude_dir)
    slots_root_abs = os.path.abspath(os.path.join(app_dir, "cli-slots"))
    if os.path.normcase(os.path.dirname(cfg_abs)) != os.path.normcase(slots_root_abs):
        return False, None, False
    slot_name = os.path.basename(cfg_abs)
    if not _SLOT_ID_RE.fullmatch(slot_name):
        return False, None, False
    if not _is_safe_no_reparse_dir(Path(os.path.abspath(app_dir))):
        return False, None, True
    if not _is_safe_no_reparse_dir(Path(slots_root_abs)):
        return False, None, True
    if not _is_safe_no_reparse_dir(Path(cfg_abs)):
        return False, None, True
    slot_cj = Path(cfg_abs) / ".claude.json"
    try:
        cj_info = slot_cj.lstat()
    except FileNotFoundError:
        cj_info = None
    except OSError:
        return False, None, True
    if cj_info is not None:
        if stat.S_ISLNK(cj_info.st_mode) or not stat.S_ISREG(cj_info.st_mode):
            return False, None, True
        if getattr(cj_info, "st_file_attributes", 0) & _REPARSE_ATTR:
            return False, None, True
    return True, slot_name, False


def _active_reset_cards_a1(meta: dict, now_sec: int) -> int:
    """Match Rust evaluator.rs::active_reset_cards Strategy A1 reset-card count."""
    if not isinstance(meta, dict):
        return 0
    raw_val = meta.get("manual_resets_remaining")
    raw_rem = (
        int(raw_val)
        if isinstance(raw_val, (int, float)) and not isinstance(raw_val, bool) and raw_val > 0
        else 0
    )
    grants = meta.get("manual_resets_grants")
    if isinstance(grants, list) and grants:
        has_positive = False
        future_sum = 0
        had_expired_positive = False
        for g in grants:
            if not isinstance(g, dict):
                continue
            left_val = g.get("resets_left")
            left = (
                int(left_val)
                if isinstance(left_val, (int, float)) and not isinstance(left_val, bool) and left_val > 0
                else 0
            )
            if left <= 0:
                continue
            has_positive = True
            ends_val = g.get("ends_at")
            if ends_val is None:
                future_sum += left
            elif isinstance(ends_val, (int, float)) and not isinstance(ends_val, bool) and int(ends_val) > now_sec:
                future_sum += left
            else:
                had_expired_positive = True
        if has_positive:
            if future_sum > 0:
                if had_expired_positive:
                    return min(raw_rem, future_sum) if raw_rem > 0 else future_sum
                return raw_rem if raw_rem > 0 else future_sum
            return raw_rem
    return raw_rem


_FINGERPRINT_64_RE = re.compile(r"^[0-9a-f]{64}$")
_MANUAL_EXPIRY_EOD_GRACE_SEC = 20 * 3600 - 1
_MAX_MANUAL_RESETS = 100
_MAX_U32 = 0xFFFFFFFF
_MAX_VALID_EPOCH_SEC = 253402300799
# === BEGIN GENERATED SPEC:max_web_meta_bytes ===
_MAX_WEB_META_BYTES = 2097152
# === END GENERATED SPEC:max_web_meta_bytes ===
_MAX_MANUAL_SUB_BYTES = 256 * 1024
_CANONICAL_MANUAL_PLANS = {
    p.lower(): p
    for p in ("Free", "Pro", "Max", "Max 5x", "Max 20x", "Ultra", "Team", "Enterprise")
}
_WEB_PLAN_TIERS = frozenset(("Ultra", "Team", "Enterprise"))


def _apply_web_plan_tier(plan: str | None, web_plan_tier: str | None) -> str | None:
    """Match Rust profile::apply_web_plan_tier."""
    clean_plan = plan.strip() if isinstance(plan, str) and plan.strip() else None
    if web_plan_tier == "Ultra":
        if clean_plan is None or clean_plan not in ("Free", "Pro", "Team", "Enterprise"):
            return "Ultra"
    elif web_plan_tier in ("Team", "Enterprise"):
        if clean_plan is None or clean_plan == "Pro / Max":
            return web_plan_tier
    return clean_plan


def _read_bounded_safe_json(path_str: str, max_bytes: int) -> dict | None:
    """Read a small regular non-symlink/non-reparse JSON object within max_bytes."""
    p = Path(path_str)
    try:
        st = p.lstat()
        if stat.S_ISLNK(st.st_mode) or not stat.S_ISREG(st.st_mode):
            return None
        if getattr(st, "st_file_attributes", 0) & _REPARSE_ATTR:
            return None
        if st.st_size <= 0 or st.st_size > max_bytes:
            return None
        raw = json.loads(p.read_text(encoding="utf-8"))
        return raw if isinstance(raw, dict) else None
    except Exception:
        return None


def _valid_pos_int(value, *, max_val: int | None = None) -> int | None:
    if isinstance(value, bool) or not isinstance(value, int) or value <= 0:
        return None
    if max_val is not None and value > max_val:
        return None
    return value


def _valid_nonneg_int(value, *, max_val: int | None = None) -> int | None:
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        return None
    if max_val is not None and value > max_val:
        return None
    return value


def _ymd_to_utc_noon_sec(raw: str) -> int | None:
    """Match Rust subscription.rs::parse_ymd + ymd_to_utc_noon_sec (2020..=2100)."""
    if not isinstance(raw, str):
        return None
    trimmed = raw.strip()
    if len(trimmed) != 10 or not trimmed.isascii() or trimmed[4] != "-" or trimmed[7] != "-":
        return None
    try:
        year = int(trimmed[0:4])
        month = int(trimmed[5:7])
        day = int(trimmed[8:10])
    except ValueError:
        return None
    if not (2020 <= year <= 2100) or not (1 <= month <= 12):
        return None
    try:
        dt = datetime(year, month, day, 12, 0, 0, tzinfo=timezone.utc)
    except ValueError:
        return None
    return int(dt.timestamp())


def _lookup_newer_manual_entry(
    by_qi: dict[str, dict],
    by_rec: dict[str, dict],
    qid: str,
    sid: str,
) -> dict | None:
    """Match Rust subscription.rs lookup_* precedence: newer updated_at_ms wins (tie -> by_identity)."""
    a = by_qi.get(qid) if qid else None
    b = by_rec.get(sid) if sid else None
    if a is not None and b is not None:
        return a if a["updated_at_ms"] >= b["updated_at_ms"] else b
    return a if a is not None else b


def _load_web_and_manual_stores(vault_dir: str, now_sec: int) -> dict:
    """Read and validate quota_web_metadata.json and manual_subscriptions.json once."""
    now_ms = now_sec * 1000
    max_obs_ms = now_ms + 300_000
    web_billing_by_qident: dict[str, dict] = {}
    web_resets_by_qident: dict[str, dict] = {}
    web_plan_tier_by_qident: dict[str, str] = {}
    manual_sub_by_qident: dict[str, dict] = {}
    manual_sub_by_record: dict[str, dict] = {}
    manual_plan_by_qident: dict[str, dict] = {}
    manual_plan_by_record: dict[str, dict] = {}
    manual_resets_by_qident: dict[str, dict] = {}
    manual_resets_by_record: dict[str, dict] = {}
    has_web_meta_file = False

    web_meta_path = os.path.join(vault_dir, "quota_web_metadata.json")
    wobj = _read_bounded_safe_json(web_meta_path, _MAX_WEB_META_BYTES)
    if (
        isinstance(wobj, dict)
        and wobj.get("version") == 1
        and isinstance(wobj.get("accounts"), dict)
    ):
        has_web_meta_file = True
        for raw_qid, meta in wobj["accounts"].items():
            qid = str(raw_qid)
            if not _FINGERPRINT_64_RE.fullmatch(qid) or not isinstance(meta, dict):
                continue
            tier = meta.get("plan_tier")
            if isinstance(tier, str) and tier in _WEB_PLAN_TIERS:
                web_plan_tier_by_qident[qid] = tier
            raw_b_ms = (
                meta.get("billing_observed_at_ms")
                if meta.get("billing_observed_at_ms") is not None
                else meta.get("metadata_observed_at_ms")
            )
            billing_ms = _valid_pos_int(raw_b_ms, max_val=max_obs_ms)
            b_kind = meta.get("billing_date_kind")
            b_date = _valid_pos_int(meta.get("billing_date"), max_val=_MAX_VALID_EPOCH_SEC)
            if (
                billing_ms is not None
                and b_kind in ("next_renewal", "access_until")
                and b_date is not None
            ):
                web_billing_by_qident[qid] = {
                    "billing_date": b_date,
                    "billing_date_kind": b_kind,
                    "billing_observed_at_ms": billing_ms,
                }

            raw_r_ms = (
                meta.get("manual_resets_observed_at_ms")
                if meta.get("manual_resets_observed_at_ms") is not None
                else meta.get("metadata_observed_at_ms")
            )
            reset_ms = _valid_pos_int(raw_r_ms, max_val=max_obs_ms)
            raw_rem = _valid_nonneg_int(meta.get("manual_resets_remaining"), max_val=_MAX_U32)
            valid_until = _valid_pos_int(
                meta.get("manual_resets_valid_until"),
                max_val=now_sec + 24 * 3600 + 300,
            )
            if reset_ms is not None and raw_rem is not None and valid_until is not None:
                observed_sec = reset_ms // 1000
                sanitized_grants = None
                raw_grants = meta.get("manual_resets_grants")
                if raw_rem > 0 and isinstance(raw_grants, list) and 1 <= len(raw_grants) <= 100:
                    g_sum = 0
                    g_ok = True
                    g_clean = []
                    for g in raw_grants:
                        if not isinstance(g, dict):
                            g_ok = False
                            break
                        left = _valid_pos_int(g.get("resets_left"), max_val=_MAX_U32)
                        if left is None:
                            g_ok = False
                            break
                        ends_raw = g.get("ends_at")
                        if ends_raw is None:
                            ends_clean = None
                        else:
                            ends_clean = _valid_pos_int(ends_raw, max_val=_MAX_VALID_EPOCH_SEC)
                            if ends_clean is None or ends_clean <= observed_sec:
                                g_ok = False
                                break
                        g_sum += left
                        g_clean.append({"resets_left": left, "ends_at": ends_clean})
                    if g_ok and g_sum == raw_rem:
                        sanitized_grants = g_clean
                rem = _active_reset_cards_a1(
                    {
                        "manual_resets_remaining": raw_rem,
                        "manual_resets_grants": sanitized_grants,
                    },
                    now_sec,
                )
                web_resets_by_qident[qid] = {"remaining": rem, "observed_at_ms": reset_ms}

    manual_sub_path = os.path.join(vault_dir, "manual_subscriptions.json")
    mobj = _read_bounded_safe_json(manual_sub_path, _MAX_MANUAL_SUB_BYTES)
    if isinstance(mobj, dict) and mobj.get("version") == 1:
        def _parse_sub_map(raw_map, key_re, dest: dict[str, dict]) -> None:
            if not isinstance(raw_map, dict):
                return
            for k, entry in raw_map.items():
                ks = str(k)
                if not key_re.fullmatch(ks) or not isinstance(entry, dict):
                    continue
                upd_ms = _valid_pos_int(entry.get("updated_at_ms"))
                exp_sec = _ymd_to_utc_noon_sec(entry.get("expiry_ymd"))
                if upd_ms is None or exp_sec is None:
                    continue
                rech = entry.get("recharge_ymd")
                if isinstance(rech, str) and rech.strip() and _ymd_to_utc_noon_sec(rech) is None:
                    continue
                dest[ks] = {"expiry_epoch_sec": exp_sec, "updated_at_ms": upd_ms}

        def _parse_plan_map(raw_map, key_re, dest: dict[str, dict]) -> None:
            if not isinstance(raw_map, dict):
                return
            for k, entry in raw_map.items():
                ks = str(k)
                if not key_re.fullmatch(ks) or not isinstance(entry, dict):
                    continue
                upd_ms = _valid_pos_int(entry.get("updated_at_ms"))
                mp = entry.get("manual_plan")
                if upd_ms is not None and isinstance(mp, str):
                    canonical = _CANONICAL_MANUAL_PLANS.get(mp.strip().lower())
                    if canonical is not None:
                        dest[ks] = {"manual_plan": canonical, "updated_at_ms": upd_ms}

        def _parse_resets_map(raw_map, key_re, dest: dict[str, dict]) -> None:
            if not isinstance(raw_map, dict):
                return
            for k, entry in raw_map.items():
                ks = str(k)
                if not key_re.fullmatch(ks) or not isinstance(entry, dict):
                    continue
                upd_ms = _valid_pos_int(entry.get("updated_at_ms"))
                rem = _valid_nonneg_int(entry.get("remaining"), max_val=_MAX_MANUAL_RESETS)
                if upd_ms is None or rem is None:
                    continue
                if rem > 0:
                    exp_ymd = entry.get("expiry_ymd")
                    if isinstance(exp_ymd, str) and exp_ymd.strip() and _ymd_to_utc_noon_sec(exp_ymd) is None:
                        continue
                dest[ks] = {"remaining": rem, "updated_at_ms": upd_ms}

        _parse_sub_map(mobj.get("by_identity"), _FINGERPRINT_64_RE, manual_sub_by_qident)
        _parse_sub_map(mobj.get("by_record"), _SLOT_ID_RE, manual_sub_by_record)
        _parse_plan_map(mobj.get("plan_by_identity"), _FINGERPRINT_64_RE, manual_plan_by_qident)
        _parse_plan_map(mobj.get("plan_by_record"), _SLOT_ID_RE, manual_plan_by_record)
        _parse_resets_map(mobj.get("resets_by_identity"), _FINGERPRINT_64_RE, manual_resets_by_qident)
        _parse_resets_map(mobj.get("resets_by_record"), _SLOT_ID_RE, manual_resets_by_record)

    return {
        "max_obs_ms": max_obs_ms,
        "has_web_meta_file": has_web_meta_file,
        "web_billing_by_qident": web_billing_by_qident,
        "web_resets_by_qident": web_resets_by_qident,
        "web_plan_tier_by_qident": web_plan_tier_by_qident,
        "manual_sub_by_qident": manual_sub_by_qident,
        "manual_sub_by_record": manual_sub_by_record,
        "manual_plan_by_qident": manual_plan_by_qident,
        "manual_plan_by_record": manual_plan_by_record,
        "manual_resets_by_qident": manual_resets_by_qident,
        "manual_resets_by_record": manual_resets_by_record,
    }


def _resolve_web_and_manual_for_account(
    stores: dict,
    qid: str,
    sid: str,
    sobj: dict | None,
    now_sec: int,
) -> dict:
    """Resolve effective reset cards, subscription expiry, and plan overrides for one account."""
    max_obs_ms = stores["max_obs_ms"]
    web_resets = stores["web_resets_by_qident"].get(qid) if qid else None
    if stores["has_web_meta_file"]:
        # Match Rust online.rs::apply_parsed_metadata: cached summary reset fields are not
        # authoritative once quota_web_metadata.json exists.
        if web_resets is not None:
            resets_rem = web_resets["remaining"]
            browser_resets_ms = web_resets["observed_at_ms"]
        else:
            resets_rem = 0
            browser_resets_ms = None
    elif isinstance(sobj, dict):
        resets_rem = _active_reset_cards_a1(sobj, now_sec)
        raw_sobj_r_ms = (
            sobj.get("manual_resets_observed_at_ms")
            if sobj.get("manual_resets_observed_at_ms") is not None
            else sobj.get("metadata_observed_at_ms")
        )
        browser_resets_ms = (
            _valid_pos_int(raw_sobj_r_ms, max_val=max_obs_ms)
            if sobj.get("manual_resets_remaining") is not None
            else None
        )
    else:
        resets_rem = 0
        browser_resets_ms = None

    manual_resets = _lookup_newer_manual_entry(
        stores["manual_resets_by_qident"], stores["manual_resets_by_record"], qid, sid
    )
    if manual_resets is not None and (
        browser_resets_ms is None or manual_resets["updated_at_ms"] >= browser_resets_ms
    ):
        resets_rem = manual_resets["remaining"]

    web_billing = stores["web_billing_by_qident"].get(qid) if qid else None
    browser_billing_ms = web_billing["billing_observed_at_ms"] if web_billing else None
    manual_sub = _lookup_newer_manual_entry(
        stores["manual_sub_by_qident"], stores["manual_sub_by_record"], qid, sid
    )
    if manual_sub is not None and (
        browser_billing_ms is None or manual_sub["updated_at_ms"] >= browser_billing_ms
    ):
        sub_expires_at = manual_sub["expiry_epoch_sec"] + _MANUAL_EXPIRY_EOD_GRACE_SEC
        sub_expired = sub_expires_at <= now_sec
    elif web_billing is not None:
        if web_billing["billing_date_kind"] == "next_renewal":
            sub_expires_at = None
            sub_expired = False
        else:
            sub_expires_at = web_billing["billing_date"]
            sub_expired = sub_expires_at <= now_sec
    else:
        sub_expires_at = None
        sub_expired = False

    web_plan_tier = stores["web_plan_tier_by_qident"].get(qid) if qid else None
    manual_plan_entry = _lookup_newer_manual_entry(
        stores["manual_plan_by_qident"], stores["manual_plan_by_record"], qid, sid
    )
    manual_plan = manual_plan_entry["manual_plan"] if manual_plan_entry is not None else None

    return {
        "manual_resets_remaining": resets_rem,
        "subscription_expires_at": sub_expires_at,
        "subscription_expired": sub_expired,
        "manual_plan": manual_plan,
        "web_plan_tier": web_plan_tier,
    }


def _read_saved_identity_records(
    vault_dir: str,
    now_sec: int | None = None,
    *,
    _stores: dict | None = None,
) -> dict[str, dict]:
    """Read saved identity id/name/email/plan/auth/reset-card/subscription-expiry metadata keyed by record id."""
    if now_sec is None:
        now_sec = int(datetime.now(timezone.utc).timestamp())
    stores = _stores if _stores is not None else _load_web_and_manual_stores(vault_dir, now_sec)
    records_by_id: dict[str, dict] = {}

    db_path = os.path.join(vault_dir, "identities.sqlite")
    if os.path.isfile(db_path):
        try:
            conn = _connect_sqlite_readonly(db_path, timeout=2.0)
            rows = conn.execute(
                "SELECT i.id, i.name, s.summary FROM identities i "
                "JOIN identity_summaries s ON i.id = s.id WHERE i.empty = 0"
            ).fetchall()
            conn.close()
            for ident_id, ident_name, sjson in rows:
                if not ident_id:
                    continue
                sid = str(ident_id)
                sname = str(ident_name or "")
                semail = ""
                splan = ""
                qid = ""
                rested_5h = False
                auth_status = None
                auth_has_refresh = None
                sobj = None
                try:
                    parsed = json.loads(sjson)
                    if isinstance(parsed, dict):
                        sobj = parsed
                        semail = (sobj.get("email") or "").strip().lower()
                        splan = str(sobj.get("plan") or "").strip()
                        qid = str(sobj.get("quota_identity") or "")
                        rested_5h = bool(sobj.get("quota_5h_rested"))
                        raw_as = sobj.get("auth_status")
                        if isinstance(raw_as, str) and raw_as.strip():
                            auth_status = raw_as.strip()
                        if isinstance(sobj.get("auth_has_refresh"), bool):
                            auth_has_refresh = sobj["auth_has_refresh"]
                except Exception:
                    sobj = None

                resolved = _resolve_web_and_manual_for_account(stores, qid, sid, sobj, now_sec)
                eff_plan = _apply_web_plan_tier(splan, resolved["web_plan_tier"]) or ""
                if resolved["manual_plan"] is not None:
                    eff_plan = resolved["manual_plan"]

                records_by_id[sid] = {
                    "id": sid,
                    "name": sname,
                    "email": semail,
                    "plan": eff_plan,
                    "manual_plan": resolved["manual_plan"],
                    "web_plan_tier": resolved["web_plan_tier"],
                    "quota_identity": qid,
                    "quota_5h_rested": rested_5h,
                    "auth_status": auth_status,
                    "auth_has_refresh": auth_has_refresh,
                    "manual_resets_remaining": resolved["manual_resets_remaining"],
                    "subscription_expires_at": resolved["subscription_expires_at"],
                    "subscription_expired": resolved["subscription_expired"],
                }
        except Exception:
            pass
    return records_by_id


def _is_missing_table_error(exc: BaseException) -> bool:
    return isinstance(exc, sqlite3.OperationalError) and str(exc).lower().startswith("no such table")


def _read_identity_guard_state(vault_dir: str, record_id: str | None = None) -> tuple[str, str | None, str | None]:
    """Read-only identity guard: (status, record_id, stored quota_identity).

    status is "missing" (no identities.sqlite), "ok", or "error" (database present but
    unreadable, locked past the timeout, or not a regular file). With record_id=None the
    record is state.active; otherwise the given managed slot id.
    """
    db_path = os.path.join(vault_dir, "identities.sqlite")
    try:
        db_info = os.stat(db_path)
    except FileNotFoundError:
        return "missing", None, None
    except OSError:
        return "error", None, None
    if not stat.S_ISREG(db_info.st_mode):
        return "error", None, None
    conn = None
    try:
        conn = _connect_sqlite_readonly(db_path, timeout=2.0)
        if record_id is None:
            try:
                row = conn.execute("SELECT value FROM state WHERE key = 'active'").fetchone()
            except sqlite3.OperationalError as exc:
                if _is_missing_table_error(exc):
                    return "ok", None, None
                raise
            if not row or not row[0]:
                return "ok", None, None
            target = str(row[0]).strip()
            if not _SLOT_ID_RE.fullmatch(target):
                return "ok", None, None
        else:
            target = record_id
        try:
            sum_row = conn.execute(
                "SELECT summary FROM identity_summaries WHERE id = ?", (target,)
            ).fetchone()
        except sqlite3.OperationalError as exc:
            if _is_missing_table_error(exc):
                return "ok", target, None
            raise
        if not sum_row or not sum_row[0]:
            return "ok", target, None
        try:
            sobj = json.loads(sum_row[0])
        except (TypeError, ValueError):
            return "ok", target, None
        if not isinstance(sobj, dict):
            return "ok", target, None
        stored_qi = str(sobj.get("quota_identity") or "").strip() or None
        return "ok", target, stored_qi
    except (sqlite3.Error, OSError, ValueError):
        return "error", None, None
    finally:
        if conn is not None:
            try:
                conn.close()
            except sqlite3.Error:
                pass


def _read_active_identity_guard(vault_dir: str) -> tuple[str | None, str | None]:
    """Read-only lookup of state.active and its stored identity_summaries quota_identity."""
    status, active_id, stored_qi = _read_identity_guard_state(vault_dir)
    if status != "ok":
        return None, None
    return active_id, stored_qi


def _connect_sqlite_readonly(db_path: str, timeout: float = 5.0) -> sqlite3.Connection:
    """Open strictly read-only (never creates or writes a database); failures propagate."""
    uri = f"{Path(db_path).resolve().as_uri()}?mode=ro"
    return sqlite3.connect(uri, uri=True, timeout=timeout)


def _load_smart_relay_filter(app_dir: str, now_sec: int) -> dict:
    """Read smart_relay_v1.json exclusions, cooldowns, and threshold without writing."""
    out = {
        "spent_threshold_pct": 98,
        "affinity_mode": "auto",
        "auto_continue": False,
        "excluded_ids": set(),
        "cooldown_ids": set(),
        "no_return_id": None,
        "preferred_id": None,
        "return_to_preferred": True,
        "preferred_return_threshold_pct": 90,
    }
    cfg_path = Path(os.path.join(app_dir, "smart_relay_v1.json"))
    try:
        st = cfg_path.lstat()
        if stat.S_ISLNK(st.st_mode) or not stat.S_ISREG(st.st_mode):
            return out
        if getattr(st, "st_file_attributes", 0) & _REPARSE_ATTR:
            return out
        if st.st_size <= 0 or st.st_size > 128 * 1024:
            return out
        raw = json.loads(cfg_path.read_text(encoding="utf-8"))
    except Exception:
        return out
    if not isinstance(raw, dict):
        return out
    thresh = raw.get("spentThresholdPct", raw.get("spent_threshold_pct"))
    if isinstance(thresh, int) and not isinstance(thresh, bool) and thresh in (80, 85, 90, 95, 98, 100):
        out["spent_threshold_pct"] = thresh
    affinity_mode = raw.get("affinityMode", raw.get("affinity_mode"))
    if isinstance(affinity_mode, str):
        affinity_norm = affinity_mode.strip().lower()
        if affinity_norm in ("auto", "session", "manual"):
            out["affinity_mode"] = affinity_norm
    auto_cont = raw.get("autoContinueOnRelay", raw.get("auto_continue_on_relay"))
    if isinstance(auto_cont, bool):
        out["auto_continue"] = auto_cont
    ret_pref = raw.get("returnToPreferred", raw.get("return_to_preferred"))
    if isinstance(ret_pref, bool):
        out["return_to_preferred"] = ret_pref
    ret_thresh = raw.get("preferredReturnThresholdPct", raw.get("preferred_return_threshold_pct"))
    if isinstance(ret_thresh, int) and not isinstance(ret_thresh, bool) and ret_thresh in (50, 70, 80, 85, 90):
        out["preferred_return_threshold_pct"] = ret_thresh
    pref_id = raw.get("preferredAccountId", raw.get("preferred_account_id"))
    if isinstance(pref_id, str) and pref_id.strip() and pref_id.strip() != "current":
        out["preferred_id"] = pref_id.strip()
    no_ret_id = raw.get("noReturnAccountId", raw.get("no_return_account_id"))
    no_ret_until = raw.get("noReturnUntilSec", raw.get("no_return_until_sec"))
    if (
        isinstance(no_ret_id, str)
        and no_ret_id.strip()
        and isinstance(no_ret_until, (int, float))
        and not isinstance(no_ret_until, bool)
        and int(no_ret_until) > now_sec
    ):
        out["no_return_id"] = no_ret_id.strip()
    excl = raw.get("excludedAccountIds", raw.get("excluded_account_ids"))
    if isinstance(excl, list):
        for item in excl:
            if isinstance(item, str) and item.strip():
                out["excluded_ids"].add(item.strip())
    cd_map = raw.get("cooldownUntilSec", raw.get("cooldown_until_sec"))
    if isinstance(cd_map, dict):
        for k, v in cd_map.items():
            if isinstance(k, str) and isinstance(v, (int, float)) and not isinstance(v, bool):
                if int(v) > now_sec:
                    out["cooldown_ids"].add(k.strip())
    return out


def _current_process_ancestor_pids(max_hops: int = 16) -> set[int]:
    """Return current process PID and up to `max_hops` parent PIDs without spawning subprocesses."""
    cur_pid = os.getpid()
    ancestors: set[int] = {cur_pid}
    ppid = os.getppid()
    if ppid and ppid > 0:
        ancestors.add(ppid)
    if sys.platform == "win32":
        try:
            class _PROCESSENTRY32W(ctypes.Structure):
                _fields_ = [
                    ("dwSize", ctypes.c_uint32),
                    ("cntUsage", ctypes.c_uint32),
                    ("th32ProcessID", ctypes.c_uint32),
                    ("th32DefaultHeapID", ctypes.c_size_t),
                    ("th32ModuleID", ctypes.c_uint32),
                    ("cntThreads", ctypes.c_uint32),
                    ("th32ParentProcessID", ctypes.c_uint32),
                    ("pcPriClassBase", ctypes.c_int32),
                    ("dwFlags", ctypes.c_uint32),
                    ("szExeFile", ctypes.c_wchar * 260),
                ]

            kernel32 = ctypes.windll.kernel32
            kernel32.CreateToolhelp32Snapshot.argtypes = [ctypes.c_uint32, ctypes.c_uint32]
            kernel32.CreateToolhelp32Snapshot.restype = ctypes.c_void_p
            kernel32.Process32FirstW.argtypes = [ctypes.c_void_p, ctypes.POINTER(_PROCESSENTRY32W)]
            kernel32.Process32FirstW.restype = ctypes.c_int
            kernel32.Process32NextW.argtypes = [ctypes.c_void_p, ctypes.POINTER(_PROCESSENTRY32W)]
            kernel32.Process32NextW.restype = ctypes.c_int
            kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
            kernel32.CloseHandle.restype = ctypes.c_int

            invalid_handle = ctypes.c_void_p(-1).value
            snap = kernel32.CreateToolhelp32Snapshot(0x00000002, 0)
            if snap and snap != invalid_handle:
                ppid_map: dict[int, int] = {}
                try:
                    entry = _PROCESSENTRY32W()
                    entry.dwSize = ctypes.sizeof(_PROCESSENTRY32W)
                    ok = kernel32.Process32FirstW(snap, ctypes.byref(entry))
                    while ok:
                        ppid_map[int(entry.th32ProcessID)] = int(entry.th32ParentProcessID)
                        ok = kernel32.Process32NextW(snap, ctypes.byref(entry))
                finally:
                    kernel32.CloseHandle(snap)
                walk = cur_pid
                for _ in range(max_hops):
                    parent = ppid_map.get(walk, 0)
                    if parent <= 0 or parent == walk or parent in ancestors:
                        break
                    ancestors.add(parent)
                    walk = parent
        except Exception:
            pass
    else:
        walk = ppid if ppid and ppid > 0 else cur_pid
        for _ in range(max_hops):
            try:
                stat_text = Path(f"/proc/{walk}/stat").read_text(encoding="ascii", errors="ignore")
                rparen = stat_text.rfind(")")
                if rparen < 0:
                    break
                fields = stat_text[rparen + 2:].split()
                if len(fields) < 2:
                    break
                parent = int(fields[1])
                if parent <= 0 or parent == walk or parent in ancestors:
                    break
                ancestors.add(parent)
                walk = parent
            except Exception:
                break
    return ancestors


def _is_symlink_or_reparse(path: Path) -> bool:
    try:
        st = os.lstat(path)
        if stat.S_ISLNK(st.st_mode):
            return True
        if getattr(st, "st_file_attributes", 0) & 0x400:
            return True
    except OSError:
        return True
    return False


_PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
_STILL_ACTIVE = 259
# 2 seconds in FILETIME 100ns units.
_RELAY_FILETIME_TOLERANCE = 20_000_000
_KERNEL32 = None


class _FILETIME(ctypes.Structure):
    _fields_ = [("dwLowDateTime", ctypes.c_uint32), ("dwHighDateTime", ctypes.c_uint32)]


def _kernel32():
    """Private kernel32 binding with complete 64-bit-safe prototypes (HANDLE = c_void_p)."""
    global _KERNEL32
    if _KERNEL32 is None:
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.OpenProcess.argtypes = [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32]
        k32.OpenProcess.restype = ctypes.c_void_p
        k32.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
        k32.GetExitCodeProcess.restype = ctypes.c_int
        k32.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.POINTER(_FILETIME)] * 4
        k32.GetProcessTimes.restype = ctypes.c_int
        k32.CloseHandle.argtypes = [ctypes.c_void_p]
        k32.CloseHandle.restype = ctypes.c_int
        _KERNEL32 = k32
    return _KERNEL32


def _process_creation_filetime(pid: int) -> int | None:
    """Real process creation time as a UTC FILETIME (100ns since 1601), or None when unavailable."""
    if sys.platform != "win32" or isinstance(pid, bool) or not isinstance(pid, int) or pid <= 0 or pid > 0xFFFFFFFF:
        return None
    try:
        k32 = _kernel32()
        handle = k32.OpenProcess(_PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
        if not handle:
            return None
        try:
            created, exited, kernel_t, user_t = _FILETIME(), _FILETIME(), _FILETIME(), _FILETIME()
            if not k32.GetProcessTimes(handle, ctypes.byref(created), ctypes.byref(exited),
                                       ctypes.byref(kernel_t), ctypes.byref(user_t)):
                return None
            value = (int(created.dwHighDateTime) << 32) | int(created.dwLowDateTime)
            return value if value > 0 else None
        finally:
            k32.CloseHandle(handle)
    except (OSError, AttributeError, ValueError):
        return None


_RELAY_FILETIME_ABSENT = object()


def _relay_pid_start_matches(pid: int, recorded) -> bool:
    """Fail-closed PID-reuse check for relay-live records.

    Absent/null FILETIME keeps the legacy PID-only match; a positive int must agree with the
    live process creation time within 2s; any other value never matches. Non-Windows skips.
    """
    if recorded is _RELAY_FILETIME_ABSENT or recorded is None:
        return True
    if sys.platform != "win32":
        return True
    if isinstance(recorded, bool) or not isinstance(recorded, int) or recorded <= 0:
        return False
    actual = _process_creation_filetime(pid)
    return actual is not None and abs(actual - recorded) <= _RELAY_FILETIME_TOLERANCE


def _resolve_relay_live_context(
    app_dir: Path | str,
    now_sec: int,
    ancestor_pids: set[int] | None = None,
) -> tuple[bool, int | None]:
    """Detect active relay session via PID-scoped `relay-live/relay-*.json` (fallback to legacy env)."""
    relay_dir = Path(app_dir) / "relay-live"
    if relay_dir.exists() and not _is_symlink_or_reparse(relay_dir) and relay_dir.is_dir():
        ancestors = ancestor_pids if ancestor_pids is not None else _current_process_ancestor_pids()
        best_match: tuple[int, int, int | None] | None = None
        try:
            for entry in sorted(relay_dir.iterdir(), key=lambda p: p.name):
                name = entry.name
                if not (name.startswith("relay-") and name.endswith(".json")):
                    continue
                if _is_symlink_or_reparse(entry):
                    continue
                try:
                    with open(entry, "rb") as fh:
                        st = os.fstat(fh.fileno())
                        if not stat.S_ISREG(st.st_mode) or st.st_size <= 0 or st.st_size > 4096:
                            continue
                        raw_bytes = fh.read(4097)
                    if not raw_bytes or len(raw_bytes) > 4096:
                        continue
                    data = json.loads(raw_bytes.decode("utf-8-sig"))
                except Exception:
                    continue
                if not isinstance(data, dict) or data.get("schema") != 1:
                    continue
                raw_ts = data.get("updated_at_sec")
                if isinstance(raw_ts, bool) or not isinstance(raw_ts, (int, float)):
                    continue
                updated_at = int(raw_ts)
                if updated_at > now_sec + 300 or (now_sec - updated_at) > 86400:
                    continue
                raw_rpid = data.get("relay_pid")
                raw_cpid = data.get("child_pid")
                relay_pid = int(raw_rpid) if isinstance(raw_rpid, int) and not isinstance(raw_rpid, bool) and raw_rpid > 0 else None
                child_pid = int(raw_cpid) if isinstance(raw_cpid, int) and not isinstance(raw_cpid, bool) and raw_cpid > 0 else None
                matched_child = child_pid is not None and child_pid in ancestors
                matched_relay = relay_pid is not None and relay_pid in ancestors
                if matched_child and not _relay_pid_start_matches(
                        child_pid, data.get("child_start_filetime", _RELAY_FILETIME_ABSENT)):
                    matched_child = False
                if matched_relay and not _relay_pid_start_matches(
                        relay_pid, data.get("relay_start_filetime", _RELAY_FILETIME_ABSENT)):
                    matched_relay = False
                if not (matched_child or matched_relay):
                    continue
                raw_thresh = data.get("threshold_pct")
                thresh_val: int | None = None
                if isinstance(raw_thresh, int) and not isinstance(raw_thresh, bool):
                    thresh_val = max(1, min(100, raw_thresh))
                score = (1 if matched_child else 0, updated_at)
                if best_match is None or score > (best_match[0], best_match[1]):
                    best_match = (score[0], score[1], thresh_val)
        except OSError:
            pass
        if best_match is not None:
            return True, best_match[2]

    if os.environ.get("CLAUDE_LOCAL_RELAY_ACTIVE") == "1":
        env_thresh = os.environ.get("CLAUDE_LOCAL_RELAY_THRESHOLD")
        thresh_val = None
        if env_thresh is not None and str(env_thresh).strip():
            try:
                thresh_val = max(1, min(100, int(str(env_thresh).strip())))
            except (TypeError, ValueError):
                thresh_val = None
        return True, thresh_val
    return False, None


def handle_statusline() -> None:
    """
    Passive statusLine hook invoked by Claude Code 2.1.x after every turn and at resets_at boundaries.
    Harvests exact server-side rate_limits (from anthropic-ratelimit-unified-* HTTP headers),
    persists them only to the local-edition quota_ledger.json + identities.sqlite, and prints status bar.
    """
    raw_stdin = ""
    try:
        if not sys.stdin.isatty():
            try:
                raw_stdin = sys.stdin.buffer.read().decode("utf-8", errors="replace")
            except AttributeError:
                raw_stdin = sys.stdin.read()
    except Exception:
        pass
    payload = {}
    if raw_stdin.strip():
        try:
            payload = json.loads(raw_stdin)
        except Exception:
            payload = {}

    now_utc = datetime.now(timezone.utc)
    now_sec = int(now_utc.timestamp())
    home = os.path.expandvars(r"%USERPROFILE%")
    app_dir = os.path.expandvars(r"%APPDATA%\ai.local.claude-local")
    default_claude_dir = os.path.normcase(os.path.abspath(os.path.join(home, ".claude")))
    env_claude_dir = os.environ.get("CLAUDE_CONFIG_DIR")
    is_managed_slot, slot_id, slot_symlink_rejected = _classify_claude_config_dir(
        env_claude_dir, app_dir
    )
    if slot_symlink_rejected:
        return
    is_isolated_relay = bool(
        not is_managed_slot
        and env_claude_dir
        and os.path.normcase(os.path.abspath(env_claude_dir)) != default_claude_dir
    )

    model_obj = payload.get("model") or {}
    model_name = model_obj.get("display_name") or model_obj.get("id") or "Claude"
    ctx_obj = payload.get("context_window") or {}
    ctx_pct = ctx_obj.get("used_percentage")
    cost_obj = payload.get("cost") or {}
    sess_cost = cost_obj.get("total_cost_usd")
    rl = payload.get("rate_limits")
    rl = rl if isinstance(rl, dict) else {}
    rl_5h = rl.get("five_hour")
    rl_7d = rl.get("seven_day")
    rl_5h = dict(rl_5h) if isinstance(rl_5h, dict) else {}
    rl_7d = dict(rl_7d) if isinstance(rl_7d, dict) else {}
    rl_5h["used_percentage"] = observed_percentage(rl_5h.get("used_percentage"))
    rl_7d["used_percentage"] = observed_percentage(rl_7d.get("used_percentage"))

    if is_isolated_relay:
        if "--quiet" not in sys.argv:
            parts = [f"🔗 Relay │ {model_name}"]
            if ctx_pct is not None:
                parts.append(f"Ctx {int(round(float(ctx_pct)))}%")
            if sess_cost is not None:
                parts.append(f"${float(sess_cost):.2f}")
            print(" │ ".join(parts))
        return

    live_cj_path = (
        os.path.join(os.path.abspath(env_claude_dir), ".claude.json")
        if is_managed_slot and env_claude_dir
        else os.path.join(home, ".claude.json")
    )
    live_cj = {}
    if os.path.isfile(live_cj_path):
        try:
            with open(live_cj_path, "r", encoding="utf-8") as f:
                live_cj = json.load(f)
        except Exception:
            live_cj = {}

    acc = (live_cj.get("oauthAccount") or {}) if isinstance(live_cj, dict) else {}
    acct_name = acc.get("displayName") or (acc.get("emailAddress") or "Claude").split("@")[0]
    acct_uuid = acc.get("accountUuid")

    has_live_rl = (rl_5h.get("used_percentage") is not None) or (rl_7d.get("used_percentage") is not None)
    server_anchor = None
    vault_dir = os.path.join(app_dir, "identity-vault")
    ledger = load_ledger(app_dir)
    email = (acc.get("emailAddress") or "").strip()
    account_info = {"quota_identity": quota_identity(acc), "account_uuid": acct_uuid,
        "organization_uuid": acc.get("organizationUuid"), "organization": acc.get("organizationName")}
    account_entry = ledger_account(ledger.get("accounts", {}), email, account_info)
    anchor_base_ms = 0
    observed_windows = []
    now_ms = int(now_utc.timestamp() * 1000)

    # Build server_anchor in memory only (NEVER modify ~/.claude.json; persist only to quota_ledger.json)
    if has_live_rl and isinstance(live_cj, dict):
        cu = clean_anchor_percentages(live_cj.get("cachedUsageUtilization"))
        if not isinstance(cu, dict) or (acct_uuid and cu.get("accountUuid") not in (None, "", acct_uuid)):
            cu = {}
        previous_anchor = clean_anchor_percentages(account_entry.get("server_anchor"))
        account_matches = same_quota_account(account_info, account_entry)
        if (account_matches and acct_uuid and isinstance(previous_anchor, dict)
                and previous_anchor.get("accountUuid") == acct_uuid
                and anchor_fetched_at_ms(previous_anchor) > anchor_fetched_at_ms(cu)):
            cu = previous_anchor
        anchor_base_ms = anchor_fetched_at_ms(cu)
        util = dict(cu.get("utilization")) if isinstance(cu.get("utilization"), dict) else {}

        if rl_5h.get("used_percentage") is not None:
            observed_windows.append("five_hour")
            r5_ts = rl_5h.get("resets_at")
            r5_iso = (
                datetime.fromtimestamp(int(r5_ts), tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
                if r5_ts
                else (util.get("five_hour") or {}).get("resets_at")
            )
            util["five_hour"] = {
                **(util.get("five_hour") if isinstance(util.get("five_hour"), dict) else {}),
                "utilization": round(float(rl_5h["used_percentage"]), 1),
                "resets_at": r5_iso,
                "fetchedAtMs": now_ms,
            }
        if rl_7d.get("used_percentage") is not None:
            observed_windows.append("seven_day")
            r7_ts = rl_7d.get("resets_at")
            r7_iso = (
                datetime.fromtimestamp(int(r7_ts), tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
                if r7_ts
                else (util.get("seven_day") or {}).get("resets_at")
            )
            util["seven_day"] = {
                **(util.get("seven_day") if isinstance(util.get("seven_day"), dict) else {}),
                "utilization": round(float(rl_7d["used_percentage"]), 1),
                "resets_at": r7_iso,
                "fetchedAtMs": now_ms,
            }

        server_anchor = {
            "fetchedAtMs": now_ms,
            **({"accountUuid": acct_uuid} if acct_uuid else {}),
            "utilization": util,
        }

    u5_val = rl_5h.get("used_percentage")
    r5_val = rl_5h.get("resets_at")
    u7_val = rl_7d.get("used_percentage")
    r7_val = rl_7d.get("resets_at")

    if u5_val is None or u7_val is None:
        if account_entry and same_quota_account(account_info, account_entry):
            le = account_entry
            if u5_val is None:
                old_used, old_reset, old_source, _ = entry_window_state(le, "5h", "five_hour")
                if old_source != "unknown":
                    u5_val, r5_val = old_used, old_reset
            if u7_val is None:
                old_used, old_reset, old_source, _ = entry_window_state(le, "7d", "seven_day")
                if old_source != "unknown":
                    u7_val, r7_val = old_used, old_reset
        cu_util = (((server_anchor or live_cj.get("cachedUsageUtilization")) or {}).get("utilization") or {})
        if u5_val is None and isinstance(cu_util.get("five_hour"), dict):
            u5_val = cu_util["five_hour"].get("utilization")
            r5_dt = parse_reset_dt(cu_util["five_hour"].get("resets_at"))
            r5_val = int(r5_dt.timestamp()) if r5_dt else None
        if u7_val is None and isinstance(cu_util.get("seven_day"), dict):
            u7_val = cu_util["seven_day"].get("utilization")
            r7_dt = parse_reset_dt(cu_util["seven_day"].get("resets_at"))
            r7_val = int(r7_dt.timestamp()) if r7_dt else None

    u5_val = observed_percentage(u5_val)
    u7_val = observed_percentage(u7_val)
    used5 = int(round(u5_val)) if u5_val is not None else None
    used7 = int(round(u7_val)) if u7_val is not None else None
    r5_int = int(r5_val) if r5_val else None
    r7_int = int(r7_val) if r7_val else None
    if r7_int and now_sec >= r7_int:
        used7, r7_int = None, None
    if r5_int and now_sec >= r5_int:
        used5, r5_int = None, None

    def status_window_provenance(suffix: str, window: str, used, reset):
        if used is None:
            return "unknown", None
        if reset is None:
            if window in observed_windows and used == 100:
                return "server_anchor", window_fetched_at_ms(server_anchor, window) or now_ms
            return "unknown", None
        if window in observed_windows:
            return "server_anchor", window_fetched_at_ms(server_anchor, window) or now_ms
        old = entry_window_state(account_entry, suffix, window) if account_entry else (None, None, "unknown", None)
        if old[0] is not None and old[1] == reset and old[2] != "unknown":
            return old[2], old[3]
        cached = (((server_anchor or live_cj.get("cachedUsageUtilization") or {}).get("utilization") or {}).get(window) or {})
        cached_reset = parse_reset_dt(cached.get("resets_at"))
        cached_used = cached.get("utilization")
        cached_at = window_fetched_at_ms(server_anchor or live_cj.get("cachedUsageUtilization"), window)
        if cached_used is not None and cached_reset and int(cached_reset.timestamp()) == reset and cached_at:
            return "server_anchor", cached_at
        return "unknown", None

    source5, observed5 = status_window_provenance("5h", "five_hour", used5, r5_int)
    source7, observed7 = status_window_provenance("7d", "seven_day", used7, r7_int)
    resolved_status_plan = None

    # Scenario G (fail-closed): never attribute live headers to a record whose stored
    # quota_identity disagrees with the on-disk account, and never write when the
    # identity database exists but cannot be read (locked/unreadable).
    skip_persist_for_mismatch = False
    disk_qi = account_info.get("quota_identity")
    if is_managed_slot:
        if slot_id:
            guard_status, _, slot_guard_qi = _read_identity_guard_state(vault_dir, slot_id)
            if guard_status == "error" or (slot_guard_qi and slot_guard_qi != disk_qi):
                skip_persist_for_mismatch = True
    else:
        guard_status, active_guard_id, active_guard_qi = _read_identity_guard_state(vault_dir)
        if guard_status == "error":
            skip_persist_for_mismatch = True
        elif (
            active_guard_id
            and _SLOT_ID_RE.fullmatch(active_guard_id)
            and active_guard_qi
            and active_guard_qi != disk_qi
        ):
            skip_persist_for_mismatch = True

    if has_live_rl and email and (used5 is not None or used7 is not None):
        live_cred_path = (
            os.path.join(os.path.abspath(env_claude_dir), ".credentials.json")
            if is_managed_slot and env_claude_dir
            else os.path.join(home, ".claude", ".credentials.json")
        )
        live_oa = {}
        try:
            cred_st = os.lstat(live_cred_path)
            if (
                stat.S_ISREG(cred_st.st_mode)
                and not stat.S_ISLNK(cred_st.st_mode)
                and not (getattr(cred_st, "st_file_attributes", 0) & _REPARSE_ATTR)
            ):
                with open(live_cred_path, "r", encoding="utf-8") as cf:
                    cred_doc = json.load(cf)
                if isinstance(cred_doc, dict) and isinstance(cred_doc.get("claudeAiOauth"), dict):
                    live_oa = cred_doc["claudeAiOauth"]
        except Exception:
            live_oa = {}
        resolved_status_plan = resolve_account_plan(
            live_oa,
            acc,
            fallback=(account_entry.get("plan") if same_quota_account(account_info, account_entry) else None),
        )
        ledger_item = {
            "role": "saved" if is_managed_slot else "current",
            "display": acct_name,
            "email": email,
            "organization": acc.get("organizationName"),
            "account_uuid": acct_uuid,
            "organization_uuid": acc.get("organizationUuid"),
            "quota_identity": disk_qi,
            "quota_source": aggregate_quota_source(source5, source7),
            "quota_5h_source": source5,
            "quota_7d_source": source7,
            "quota_5h_observed_at_ms": observed5,
            "quota_7d_observed_at_ms": observed7,
            "plan": resolved_status_plan,
            "auth_status": "valid",
            "used_5h": used5,
            "rem_5h": max(0, 100 - used5) if used5 is not None else None,
            "reset_5h_ts": r5_int,
            "used_7d": used7,
            "rem_7d": max(0, 100 - used7) if used7 is not None else None,
            "reset_7d_ts": r7_int,
            "server_anchor": server_anchor,
            "server_anchor_observed_windows": observed_windows,
            "server_anchor_base_fetched_at_ms": anchor_base_ms,
        }
        if is_managed_slot and slot_id:
            ledger_item["id"] = slot_id
        if not skip_persist_for_mismatch:
            save_ledger_and_sync_sqlite(
                app_dir,
                vault_dir,
                [ledger_item],
                now_utc,
            )

    if "--quiet" in sys.argv:
        return

    effort_val = (
        payload.get("effort")
        or model_obj.get("effort")
        or os.environ.get("CLAUDE_CODE_EFFORT_LEVEL")
        or ""
    )
    if isinstance(effort_val, dict):
        effort_raw = str(effort_val.get("level") or effort_val.get("effort") or effort_val.get("effortLevel") or "")
    else:
        effort_raw = str(effort_val or "")
    if not effort_raw:
        settings_dir = env_claude_dir or default_claude_dir
        settings_path = os.path.join(settings_dir, "settings.json")
        if os.path.isfile(settings_path):
            try:
                with open(settings_path, "r", encoding="utf-8") as sf:
                    s_obj = json.load(sf)
                if isinstance(s_obj, dict):
                    effort_raw = str(s_obj.get("effortLevel") or "")
                    if not effort_raw and isinstance(s_obj.get("modelSettings"), dict):
                        ms = s_obj["modelSettings"]
                        m_id = str(model_obj.get("id") or "").lower()
                        m_disp = str(model_name or "").lower()
                        for k, v in ms.items():
                            if not isinstance(v, dict):
                                continue
                            kl = str(k).lower()
                            if (m_id and (kl in m_id or m_id in kl)) or (
                                "fable" in kl and "fable" in m_disp
                            ) or ("mythos" in kl and "mythos" in m_disp) or (
                                "opus" in kl and "opus" in m_disp
                            ) or (
                                "sonnet" in kl and "sonnet" in m_disp
                            ) or ("haiku" in kl and "haiku" in m_disp):
                                effort_raw = str(v.get("effortLevel") or "")
                                if effort_raw:
                                    break
            except Exception:
                pass
    effort_map = {
        "low": "Low",
        "medium": "Medium",
        "high": "High",
        "xhigh": "xHigh",
        "max": "Max",
    }
    effort_label = effort_map.get(str(effort_raw).strip().lower(), str(effort_raw).strip())

    wm_stores = _load_web_and_manual_stores(vault_dir, now_sec)
    saved_records_by_id = _read_saved_identity_records(vault_dir, now_sec, _stores=wm_stores)
    saved_name_by_id = {
        sid: rec["name"] for sid, rec in saved_records_by_id.items() if rec.get("name")
    }
    saved_rec_by_email = {
        rec["email"]: rec for rec in saved_records_by_id.values() if rec.get("email")
    }
    saved_rec_by_qident = {
        rec["quota_identity"]: rec for rec in saved_records_by_id.values() if rec.get("quota_identity")
    }
    saved_name_by_qident = {
        rec["quota_identity"]: rec["name"]
        for rec in saved_records_by_id.values()
        if rec.get("quota_identity") and rec.get("name")
    }

    def _match_saved_record(qi: str | None, email_lower: str) -> dict:
        if qi and qi in saved_rec_by_qident:
            return saved_rec_by_qident[qi]
        if email_lower:
            email_cand = saved_rec_by_email.get(email_lower)
            if email_cand and (
                not email_cand.get("quota_identity")
                or not qi
                or email_cand.get("quota_identity") == qi
            ):
                return email_cand
        return {}

    curr_saved_rec = _match_saved_record(disk_qi, email.lower())

    if is_managed_slot:
        slot_saved_rec = (
            saved_records_by_id.get(slot_id or "")
            or curr_saved_rec
            or {}
        )
        slot_label = (
            saved_name_by_id.get(slot_id or "")
            or (saved_name_by_qident.get(disk_qi) if disk_qi else None)
            or slot_saved_rec.get("name")
            or acct_name
        )
        m_part = model_name
        if "--no-quota-bar" in sys.argv:
            if effort_label and effort_label.lower() not in m_part.lower():
                m_part += f" · {effort_label}"
            if ctx_pct is not None:
                m_part += f" (Ctx {int(round(float(ctx_pct)))}%)"
            print(f"⚡ Slot·{slot_label} │ {m_part}")
            return
        if ctx_pct is not None:
            m_part += f" (Ctx {int(round(float(ctx_pct)))}%)"
        slot_parts = [f"⚡ Slot·{slot_label}", m_part]
        slot_wm = (
            slot_saved_rec
            if slot_saved_rec
            else _resolve_web_and_manual_for_account(
                wm_stores, disk_qi or "", slot_id or "", None, now_sec
            )
        )
        slot_base_plan = (
            resolved_status_plan
            or slot_saved_rec.get("plan")
            or account_entry.get("plan")
        )
        slot_plan = (
            slot_wm.get("manual_plan")
            or _apply_web_plan_tier(slot_base_plan, slot_wm.get("web_plan_tier"))
            or slot_base_plan
        )
        no_5h_limit = bool(
            not _plan_disallows_no_5h(slot_plan)
            and (
                (isinstance(server_anchor, dict) and server_anchor.get("no_five_hour") is True)
                or account_entry.get("quota_no_5h_limit") is True
            )
        ) and used5 is None
        if used5 is not None or used7 is not None or no_5h_limit:
            q5 = "5h ∞" if no_5h_limit else (f"5h {used5}%" if used5 is not None else "5h --")
            q7 = f"7d {used7}%" if used7 is not None else "7d --"
            slot_parts.append(f"{q5} · {q7}")
        print(" │ ".join(slot_parts))
        return

    m_part = model_name
    if "--no-quota-bar" in sys.argv:
        if effort_label and effort_label.lower() not in m_part.lower():
            m_part += f" · {effort_label}"
        if ctx_pct is not None:
            m_part += f" (Ctx {int(round(float(ctx_pct)))}%)"
        print(m_part)
        return

    if ctx_pct is not None:
        m_part += f" (Ctx {int(round(float(ctx_pct)))}%)"
    relay_active, relay_live_thresh = _resolve_relay_live_context(app_dir, now_sec)

    active_card_name = curr_saved_rec.get("name") or None
    parts = [f"🔗 {active_card_name}", m_part] if (relay_active and active_card_name) else [m_part]

    curr_wm = (
        curr_saved_rec
        if curr_saved_rec
        else _resolve_web_and_manual_for_account(
            wm_stores, disk_qi or "", "", None, now_sec
        )
    )
    curr_base_plan = (
        resolved_status_plan
        or curr_saved_rec.get("plan")
        or account_entry.get("plan")
    )
    curr_plan = (
        curr_wm.get("manual_plan")
        or _apply_web_plan_tier(curr_base_plan, curr_wm.get("web_plan_tier"))
        or curr_base_plan
    )
    curr_no_5h = bool(
        not _plan_disallows_no_5h(curr_plan)
        and (
            (isinstance(server_anchor, dict) and server_anchor.get("no_five_hour") is True)
            or account_entry.get("quota_no_5h_limit") is True
        )
    ) and used5 is None
    curr_rem7 = max(0, 100 - used7) if used7 is not None else None
    curr_rem5 = (
        (0 if curr_rem7 == 0 else 100)
        if curr_no_5h
        else ((0 if curr_rem7 == 0 else max(0, 100 - used5)) if used5 is not None else None)
    )
    if curr_rem5 is not None and curr_rem7 is not None:
        curr_eff = min(curr_rem5, curr_rem7)
    elif curr_rem5 is not None:
        curr_eff = curr_rem5
    elif curr_rem7 is not None:
        curr_eff = curr_rem7
    else:
        curr_eff = None

    relay_filter = _load_smart_relay_filter(app_dir, now_sec)
    cfg_spent_thresh = int(relay_filter.get("spent_threshold_pct") or 98)
    excluded_ids = relay_filter["excluded_ids"]
    cooldown_ids = relay_filter["cooldown_ids"]
    no_return_id = relay_filter.get("no_return_id")
    preferred_id = relay_filter.get("preferred_id")
    return_to_preferred = bool(relay_filter.get("return_to_preferred", True))
    pref_ret_thresh = int(relay_filter.get("preferred_return_threshold_pct") or 90)

    # Show only other (non-active) accounts from quota_ledger.json in a compact format
    peer_parts = []
    best_peer = None
    best_fallback_locked_peer = None
    seen_peer_keys: set[str] = set()
    sorted_ledger_items = sorted(
        ledger.get("accounts", {}).items(),
        key=lambda kv: (int((kv[1] or {}).get("quota_observed_at_ms") or 0), kv[0]),
        reverse=True,
    )
    for k_email, le in sorted_ledger_items:
        if not isinstance(le, dict):
            continue
        k_lower = k_email.strip().lower()
        k_base_email = k_lower.split("#", 1)[0]
        le_anchor = le.get("server_anchor") if isinstance(le.get("server_anchor"), dict) else {}
        le_qi = str(le.get("quota_identity") or "").strip() or None
        if disk_qi and le_qi:
            if le_qi == disk_qi:
                continue
        else:
            if email and k_base_email == email.lower():
                continue
            if acct_uuid and le_anchor.get("accountUuid") == acct_uuid:
                continue

        dedup_key = f"qi:{le_qi}" if le_qi else f"email:{k_base_email}"
        if dedup_key in seen_peer_keys:
            continue

        rec_meta = _match_saved_record(le_qi, k_base_email)
        if saved_records_by_id and not rec_meta:
            continue
        seen_peer_keys.add(dedup_key)

        rec_id = str(rec_meta.get("id") or le.get("id") or "").strip()
        peer_wm = (
            rec_meta
            if rec_meta
            else _resolve_web_and_manual_for_account(wm_stores, le_qi or "", rec_id, None, now_sec)
        )
        p_name = rec_meta.get("name") or le.get("display_name") or k_base_email.split("@")[0]
        p_u5, p_r5, p_s5, _ = entry_window_state(le, "5h", "five_hour")
        p_u7, p_r7, p_s7, _ = entry_window_state(le, "7d", "seven_day")
        p_base_plan = rec_meta.get("plan") or le.get("plan")
        p_plan = (
            peer_wm.get("manual_plan")
            or _apply_web_plan_tier(p_base_plan, peer_wm.get("web_plan_tier"))
            or p_base_plan
        )
        p_no_5h = bool(
            not _plan_disallows_no_5h(p_plan)
            and (le.get("quota_no_5h_limit") is True or le_anchor.get("no_five_hour") is True)
        ) and p_u5 is None
        if p_s7 == "unknown" or p_u7 is None or p_r7 is None or (p_s7 != "reset_inferred" and p_r7 <= now_sec):
            continue
        p_rested_5h = bool(
            not p_no_5h
            and p_s7 != "local_estimate"
            and p_u5 is None
            and p_r5 is None
            and (bool(rec_meta.get("quota_5h_rested")) or bool(le.get("quota_5h_rested")))
        )
        if not p_no_5h and not p_rested_5h and (
            p_s5 == "unknown" or p_u5 is None or p_r5 is None or (p_s5 != "reset_inferred" and p_r5 <= now_sec)
        ):
            continue
        p_u5_i = 0 if (p_no_5h or p_rested_5h) else int(p_u5)
        p_u7_i = int(p_u7)
        p_r5_i = int(p_r7) if (p_no_5h or p_rested_5h) else int(p_r5)
        p_r7_i = int(p_r7)
        p_rem7 = max(0, 100 - p_u7_i)
        p_rem5 = 0 if p_rem7 == 0 else (100 if (p_no_5h or p_rested_5h) else max(0, 100 - p_u5_i))
        p_eff = min(p_rem5, p_rem7)

        resets_rem = (
            int(peer_wm["manual_resets_remaining"])
            if (rec_meta or wm_stores["has_web_meta_file"] or peer_wm.get("manual_resets_remaining"))
            else _active_reset_cards_a1(le, now_sec)
        )
        eff_auth_status = le.get("auth_status") or rec_meta.get("auth_status")
        eff_auth_has_refresh = (
            le.get("auth_has_refresh")
            if le.get("auth_has_refresh") is not None
            else rec_meta.get("auth_has_refresh")
        )
        is_auth_bad = (
            eff_auth_status == "missing"
            or rec_meta.get("auth_status") == "missing"
            or (eff_auth_status == "expired" and eff_auth_has_refresh is not True)
        )
        is_sub_expired = bool(peer_wm.get("subscription_expired"))
        awaiting_manual_reset = (
            not is_auth_bad
            and not is_sub_expired
            and resets_rem > 0
            and p_u7_i >= min(cfg_spent_thresh, 98)
        )
        is_excluded = (rec_id and rec_id in excluded_ids) or (k_base_email in excluded_ids)
        in_cooldown = (rec_id and rec_id in cooldown_ids) or (k_base_email in cooldown_ids)
        is_spent = p_u7_i >= cfg_spent_thresh or (not p_no_5h and not p_rested_5h and p_u5_i >= cfg_spent_thresh)
        is_no_return = bool(no_return_id and rec_id == no_return_id)
        is_pref_recovered = bool(
            return_to_preferred
            and preferred_id
            and rec_id == preferred_id
            and p_s5 != "reset_inferred"
            and p_s7 != "reset_inferred"
            and p_u5_i < pref_ret_thresh
            and p_u7_i < pref_ret_thresh
        )

        if (
            not is_auth_bad
            and not is_sub_expired
            and p_eff > 0
            and not is_excluded
            and not in_cooldown
            and not awaiting_manual_reset
            and not is_spent
        ):
            cand_key = (
                1 if is_pref_recovered else 0,
                1 if (p_rem5 >= 50 and p_r7_i and p_r7_i > now_sec) else 0,
                -(p_r7_i or (now_sec + 30 * 86400)) if p_rem5 >= 50 else 0,
                p_eff,
                p_rem7,
                p_rem5,
                p_name,
            )
            if is_no_return:
                if best_fallback_locked_peer is None or cand_key > best_fallback_locked_peer:
                    best_fallback_locked_peer = cand_key
            elif best_peer is None or cand_key > best_peer:
                best_peer = cand_key
        p_bottleneck_r = p_r7_i if p_rem7 <= p_rem5 else (p_r5_i or p_r7_i)
        if p_bottleneck_r and p_bottleneck_r > now_sec and p_eff < 100:
            p_eta = format_compact_eta(p_bottleneck_r - now_sec)
            peer_parts.append(f"{p_name}:{p_eff}%({p_eta})")
        else:
            peer_parts.append(f"{p_name}:{p_eff}%")
    if best_peer is None and best_fallback_locked_peer is not None:
        best_peer = best_fallback_locked_peer
    if peer_parts:
        parts.append(" · ".join(peer_parts))

    if relay_active:
        affinity_mode = str(relay_filter.get("affinity_mode") or "auto").strip().lower()
        relay_thresh = relay_live_thresh if relay_live_thresh is not None else cfg_spent_thresh
        relay_thresh = max(1, min(100, relay_thresh))
        if affinity_mode == "session":
            relay_thresh = 100 if relay_thresh >= 95 else max(95, relay_thresh)
        curr_sub_expired = bool(curr_wm.get("subscription_expired"))
        curr_resets_rem = int(curr_wm.get("manual_resets_remaining") or 0)
        curr_awaiting_reset = bool(
            not curr_sub_expired
            and curr_resets_rem > 0
            and used7 is not None
            and used7 >= min(cfg_spent_thresh, 98)
        )
        relay_due = affinity_mode != "manual" and (
            (used5 is not None and used5 >= relay_thresh)
            or (used7 is not None and used7 >= relay_thresh)
            or (curr_eff is not None and curr_eff <= 0)
            or curr_awaiting_reset
            or curr_sub_expired
        )
        if relay_due and best_peer is not None:
            bp_name = best_peer[6]
            if relay_filter.get("auto_continue"):
                parts.append(f"🔄 接力就绪→[{bp_name}]")
            else:
                parts.append(f"🔄 /exit 切[{bp_name}]")
    elif curr_eff is not None and curr_eff <= 15 and best_peer is not None and best_peer[3] >= 30:
        bp_eff = best_peer[3]
        bp_name = best_peer[6]
        if curr_eff <= 0:
            parts.append(f"🚨 额度耗尽→切[{bp_name}:{bp_eff}%]后 /resume")
        else:
            parts.append(f"⚠️ 仅余{curr_eff}%→可切[{bp_name}:{bp_eff}%]")

    print(" │ ".join(parts))


def select_best_relay_candidate(valid_accounts: list[dict], now_sec: int, hysteresis_pct: int = 10) -> dict:
    """
    Multi-account quota relay selector combining:
    1. Consume-first 7d reset awareness: among healthy candidates (rem_5h >= 50% and within 15% of max_eff),
       prioritize the account whose 7d weekly quota resets sooner so expiring weekly budget is used first.
    2. Hysteresis (default 10% when current effective_rem > 20%, 0% when <= 20%): avoids noisy ping-pong
       recommendations when accounts have similar remaining quota.
    3. Fastest-reset recovery forecast when all accounts are exhausted.
    """
    curr = next((a for a in valid_accounts if a.get("role") == "current"), None)
    saved_ready = [
        a
        for a in valid_accounts
        if a.get("role") == "saved"
        and a.get("auth_status") != "expired"
        and a.get("quota_7d_source") not in ("unknown", "reset_inferred")
        and (a.get("quota_5h_source") != "unknown" or bool(a.get("quota_no_5h_limit")))
        and int(a.get("effective_rem") or 0) > 0
    ]

    max_saved_eff = max((int(a.get("effective_rem") or 0) for a in saved_ready), default=0)

    def _effective_rem_5h(a: dict) -> int:
        return 100 if a.get("quota_no_5h_limit") else int(a.get("rem_5h") or 0)

    def candidate_sort_key(a: dict) -> tuple:
        eff = int(a.get("effective_rem") or 0)
        rem5 = _effective_rem_5h(a)
        rem7 = int(a.get("rem_7d") or 0)
        r7 = a.get("reset_7d_ts")
        r7_int = int(r7) if r7 and int(r7) > now_sec else None
        in_consume_first_tier = (
            rem5 >= 50 and (max_saved_eff - eff) <= 15 and r7_int is not None
        )
        return (
            1 if in_consume_first_tier else 0,
            -r7_int if in_consume_first_tier and r7_int else 0,
            eff,
            rem7,
            rem5,
        )

    best_saved = max(saved_ready, key=candidate_sort_key) if saved_ready else None
    curr_ready = (
        curr is not None
        and curr.get("auth_status") != "expired"
        and int(curr.get("effective_rem") or 0) > 0
    )
    curr_eff = int(curr.get("effective_rem") or 0) if curr_ready else 0

    if best_saved is not None:
        bs_eff = int(best_saved.get("effective_rem") or 0)
        bs_r7 = best_saved.get("reset_7d_ts")
        curr_r7 = curr.get("reset_7d_ts") if curr else None
        consume_first_urgent = (
            curr_ready
            and _effective_rem_5h(best_saved) >= 60
            and bs_eff >= curr_eff - 5
            and bs_r7
            and curr_r7
            and int(bs_r7) > now_sec
            and (int(curr_r7) - int(bs_r7)) >= 24 * 3600
        )
        threshold = 0 if curr_eff <= 20 else hysteresis_pct
        if not curr_ready or bs_eff >= curr_eff + threshold or consume_first_urgent:
            reason = (
                "consume_first_7d"
                if (consume_first_urgent or (bs_r7 and _effective_rem_5h(best_saved) >= 50 and max_saved_eff - bs_eff <= 15))
                else "higher_headroom"
            )
            return {
                "action": "switch",
                "target": best_saved.get("name"),
                "target_id": best_saved.get("id"),
                "target_effective_rem": bs_eff,
                "current_effective_rem": curr_eff,
                "reason": reason,
            }

    if curr_ready:
        return {
            "action": "stay",
            "target": curr.get("name"),
            "target_effective_rem": curr_eff,
            "current_effective_rem": curr_eff,
            "reason": "current_optimal",
        }

    # All accounts exhausted: find the account whose bottleneck window resets earliest
    fastest_acc = None
    fastest_reset_ts = None
    for a in valid_accounts:
        rem7 = int(a.get("rem_7d") or 0)
        rem5 = int(a.get("rem_5h") or 0)
        r7 = a.get("reset_7d_ts")
        r5 = a.get("reset_5h_ts")
        bottleneck_ts = r7 if rem7 <= rem5 else (r5 or r7)
        if bottleneck_ts and int(bottleneck_ts) > now_sec:
            bts = int(bottleneck_ts)
            if fastest_reset_ts is None or bts < fastest_reset_ts:
                fastest_reset_ts = bts
                fastest_acc = a

    return {
        "action": "wait",
        "target": fastest_acc.get("name") if fastest_acc else None,
        "fastest_reset_ts": fastest_reset_ts,
        "fastest_reset_eta_sec": (fastest_reset_ts - now_sec) if fastest_reset_ts else None,
        "reason": "all_exhausted",
    }


def is_pid_alive(pid: int) -> bool:
    if os.name == "nt":
        if isinstance(pid, bool) or not isinstance(pid, int) or pid <= 0 or pid > 0xFFFFFFFF:
            return False
        try:
            kernel32 = _kernel32()
            handle = kernel32.OpenProcess(_PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
            if not handle:
                return False
            try:
                exit_code = ctypes.c_uint32()
                ok = kernel32.GetExitCodeProcess(handle, ctypes.byref(exit_code))
            finally:
                kernel32.CloseHandle(handle)
            return bool(ok and exit_code.value == _STILL_ACTIVE)
        except (OSError, AttributeError, ValueError):
            return False
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def detect_active_sessions(home: str) -> list[dict]:
    sess_dir = os.path.join(home, ".claude", "sessions")
    if not os.path.isdir(sess_dir):
        return []
    out = []
    for fn in os.listdir(sess_dir):
        if not fn.endswith(".json"):
            continue
        pid_str = fn[:-5]
        if not pid_str.isdigit():
            continue
        pid = int(pid_str)
        if not is_pid_alive(pid):
            continue
        try:
            fp = os.path.join(sess_dir, fn)
            with open(fp, "r", encoding="utf-8", errors="replace") as f:
                meta = json.load(f)
            cwd = meta.get("cwd") or ""
            ws = os.path.basename(cwd.rstrip("\\/")) or cwd
            ep = meta.get("entrypoint") or "cli"
            out.append({"pid": pid, "entrypoint": ep, "workspace": ws})
        except Exception:
            pass
    return out


def main():
    if "--quota-backend" in sys.argv:
        print(quota_backend())
        return
    if "--statusline" in sys.argv:
        handle_statusline()
        return

    as_json = "--json" in sys.argv
    now_utc = datetime.now(timezone.utc)
    home = os.path.expandvars(r"%USERPROFILE%")
    app_dir = os.path.expandvars(r"%APPDATA%\ai.local.claude-local")
    vault = os.path.join(app_dir, "identity-vault")
    ledger = load_ledger(app_dir)
    ledger_accounts = ledger.get("accounts", {})

    live_cj_path = os.path.join(home, ".claude.json")
    live_cred_path = os.path.join(home, ".claude", ".credentials.json")

    live_cj = {}
    live_cred = {}
    if os.path.isfile(live_cj_path):
        with open(live_cj_path, "r", encoding="utf-8") as f:
            live_cj = json.load(f)
    if os.path.isfile(live_cred_path):
        with open(live_cred_path, "r", encoding="utf-8") as f:
            live_cred = json.load(f)

    live_email = (live_cj.get("oauthAccount") or {}).get("emailAddress", "").lower()
    active_sessions = detect_active_sessions(home)
    accounts_out = []

    db_path = os.path.join(vault, "identities.sqlite")
    live_active_since_dt = None
    saved_rows = None
    summary_emails = {}
    summary_qids = {}
    if os.path.isfile(db_path):
        try:
            conn_ro = _connect_sqlite_readonly(db_path, timeout=5.0)
            try:
                try:
                    row_as = conn_ro.execute("SELECT value FROM state WHERE key='active_since'").fetchone()
                    if row_as and row_as[0] and str(row_as[0]).isdigit() and int(row_as[0]) > 0:
                        live_active_since_dt = datetime.fromtimestamp(int(row_as[0]), tz=timezone.utc)
                except Exception:
                    pass
                try:
                    saved_rows = conn_ro.execute(
                        "SELECT id, name, archive, saved_at FROM identities WHERE empty=0"
                    ).fetchall()
                    for sid, sjson in conn_ro.execute("SELECT id, summary FROM identity_summaries").fetchall():
                        sobj = json.loads(sjson)
                        if isinstance(sobj, dict) and sobj.get("email"):
                            summary_emails[sid] = str(sobj["email"]).lower()
                            if sobj.get("quota_identity"):
                                summary_qids[sid] = str(sobj["quota_identity"])
                except Exception:
                    pass
            finally:
                conn_ro.close()
        except Exception:
            pass

    if live_email:
        live_acc = live_cj.get("oauthAccount") or {}
        live_info = {
                "quota_identity": quota_identity(live_acc), "account_uuid": live_acc.get("accountUuid"),
                "organization_uuid": live_acc.get("organizationUuid"), "organization": live_acc.get("organizationName")}
        live_entry = ledger_account(ledger_accounts, live_email, live_info)
        le_anchor = live_entry.get("server_anchor")
        if isinstance(le_anchor, dict) and same_quota_account(live_info, live_entry):
            cj_cu = live_cj.get("cachedUsageUtilization")
            cj_ms = int(cj_cu.get("fetchedAtMs") or 0) if isinstance(cj_cu, dict) else 0
            le_ms = int(le_anchor.get("fetchedAtMs") or 0)
            if le_ms > cj_ms:
                live_cj["cachedUsageUtilization"] = le_anchor
        proj_root = os.path.join(home, ".claude", "projects")
        live_slices, live_latest = collect_session_slices_from_dir(proj_root)
        info = format_account(
            live_cj, live_cred, live_slices, live_latest, now_utc, active_since_dt=live_active_since_dt
        )
        info["role"] = "current"
        info["name"] = info["display"]
        apply_ledger_fallback_to_account(info, ledger_accounts, 0, now_utc)
        accounts_out.append(info)

    key_path = os.path.join(vault, "key.bin")
    if os.path.isfile(db_path) and os.path.isfile(key_path) and saved_rows is not None:
        with open(key_path, "rb") as kf:
            master_key = kf.read()
        rows = saved_rows

        cache_path = os.path.join(app_dir, "quota_cache.json")
        quota_cache = {}
        if os.path.isfile(cache_path):
            try:
                with open(cache_path, "r", encoding="utf-8") as cf:
                    quota_cache = json.load(cf)
            except Exception:
                quota_cache = {}
            if not isinstance(quota_cache, dict):
                quota_cache = {}
        cache_dirty = False
        live_qi = quota_identity(live_cj.get("oauthAccount") or {}) if live_email else None

        for ident_id, name, archive, saved_at in rows:
            # Same e-mail in a different organization is a different quota account.
            if (live_email and summary_emails.get(ident_id) == live_email
                    and live_qi and summary_qids.get(ident_id) == live_qi):
                continue
            try:
                archive_stat = os.stat(os.path.join(vault, archive))
                archive_stamp = {"size": int(archive_stat.st_size), "mtime_ns": int(archive_stat.st_mtime_ns)}
                cached_entry = quota_cache.get(archive) if isinstance(quota_cache, dict) else None
                if (isinstance(cached_entry, dict) and cached_entry.get("v") == QUOTA_CACHE_VERSION
                        and cached_entry.get("size") == archive_stamp["size"]
                        and cached_entry.get("mtime_ns") == archive_stamp["mtime_ns"]):
                    baga_cj = cached_entry["cj"]
                    baga_cred = cached_entry["cred"]
                    baga_slices = [
                        (datetime.fromtimestamp(ts, tz=timezone.utc), float(cost))
                        for ts, cost in cached_entry.get("slices", [])
                    ]
                    baga_latest = (
                        datetime.fromtimestamp(cached_entry["latest_ts"], tz=timezone.utc)
                        if cached_entry.get("latest_ts")
                        else None
                    )
                else:
                    raw_cj, raw_cred, baga_slices, baga_latest = inspect_baga_archive(vault, master_key, archive)
                    oa_raw = raw_cred.get("claudeAiOauth", {}) if isinstance(raw_cred, dict) else {}
                    acc_raw = raw_cj.get("oauthAccount", {}) if isinstance(raw_cj, dict) else {}
                    baga_cj = {
                        "oauthAccount": {
                            "accountUuid": acc_raw.get("accountUuid"),
                            "emailAddress": acc_raw.get("emailAddress"),
                            "displayName": acc_raw.get("displayName"),
                            "organizationName": acc_raw.get("organizationName"),
                            "organizationUuid": acc_raw.get("organizationUuid"),
                            "billingType": acc_raw.get("billingType"),
                        },
                        "cachedUsageUtilization": raw_cj.get("cachedUsageUtilization", {}),
                    }
                    baga_cred = {
                        "claudeAiOauth": {
                            "subscriptionType": oa_raw.get("subscriptionType"),
                            "rateLimitTier": oa_raw.get("rateLimitTier"),
                            "expiresAt": oa_raw.get("expiresAt", 0),
                            "refreshToken": "present" if oa_raw.get("refreshToken") else "",
                            "refreshTokenExpiresAt": oa_raw.get("refreshTokenExpiresAt"),
                        }
                    }
                    quota_cache[archive] = {
                        "v": QUOTA_CACHE_VERSION,
                        **archive_stamp,
                        "cj": baga_cj,
                        "cred": baga_cred,
                        "slices": [[dt.timestamp(), round(c, 6)] for dt, c in baga_slices],
                        "latest_ts": baga_latest.timestamp() if baga_latest else None,
                    }
                    cache_dirty = True

                baga_email = (baga_cj.get("oauthAccount") or {}).get("emailAddress", "").lower()
                if baga_email and baga_email == live_email and quota_identity(baga_cj.get("oauthAccount") or {}) == quota_identity(live_cj.get("oauthAccount") or {}):
                    continue
                # Archived shared sessions cannot prove which account paid for them.
                info = format_account(baga_cj, baga_cred, [], None, now_utc)
                apply_ledger_fallback_to_account(info, ledger_accounts, int(saved_at), now_utc)
                info["role"] = "saved"
                info["id"] = ident_id
                info["name"] = name
                info["saved_str"] = (
                    datetime.fromtimestamp(saved_at / 1000.0, tz=timezone.utc)
                    .astimezone()
                    .strftime("%Y-%m-%d %H:%M:%S")
                )
                accounts_out.append(info)
            except Exception as e:
                accounts_out.append({"role": "error", "name": name, "archive": archive, "error": str(e)})

        if cache_dirty:
            tmp_cache_path = None
            try:
                active_archives = {r[2] for r in rows}
                quota_cache = {k: v for k, v in quota_cache.items() if k in active_archives}
                # Same-directory temp + os.replace under the shared writer lock.
                with ledger_writer_lock(app_dir):
                    with tempfile.NamedTemporaryFile(
                        mode="w", encoding="utf-8", dir=app_dir, prefix=".quota-cache-", suffix=".tmp", delete=False
                    ) as cf:
                        tmp_cache_path = cf.name
                        json.dump(quota_cache, cf, ensure_ascii=False)
                        cf.flush()
                        os.fsync(cf.fileno())
                    os.replace(tmp_cache_path, cache_path)
                    tmp_cache_path = None
            except Exception:
                pass
            finally:
                if tmp_cache_path and os.path.isfile(tmp_cache_path):
                    try:
                        os.unlink(tmp_cache_path)
                    except OSError:
                        pass

    # Persist multi-account ledger and synchronize identities.sqlite summaries
    save_ledger_and_sync_sqlite(app_dir, vault, accounts_out, now_utc)

    valid_accounts = [a for a in accounts_out if a.get("role") in ("current", "saved") and a.get("quota_source") != "unknown"]
    relay_rec = (
        select_best_relay_candidate(valid_accounts, int(now_utc.timestamp()))
        if valid_accounts
        else None
    )

    if as_json:
        print(
            json.dumps(
                {
                    "active_sessions": active_sessions,
                    "accounts": accounts_out,
                    "relay_recommendation": relay_rec,
                },
                ensure_ascii=False,
                indent=2,
            )
        )
        return

    print("=" * 84)
    print(" 🛡️  Claude-Local Claude 多身份实时额度看板 v4 (statusLine 响应头收割 + qHr 自适应引擎)")
    print("=" * 84)

    if active_sessions:
        sess_desc = ", ".join(f"PID {s['pid']} ({s['entrypoint']} · {s['workspace']})" for s in active_sessions)
        print(f" ⚡ 活跃会话 : {sess_desc}")

    for item in accounts_out:
        if item["role"] == "error":
            print(f"\n⏸ [保险库暂存归档] {item['name']} ({item['archive']}): 读取失败 ({item['error']})")
            continue
        is_curr = item["role"] == "current"
        prefix = "▶ [当前激活工作区]" if is_curr else "⏸ [保险库暂存归档]"
        print(f"\n{prefix} {item['name']} <{item['email']}>  [{item['plan'].upper()}]  {item['avail_badge']}")
        print(f"  凭据状态 : {item['auth_str']}")
        rem5_val = item.get("rem_5h")
        rem7_val = item.get("rem_7d")
        if item.get("quota_no_5h_limit"):
            bar5_str, pct5_str = render_bar(100), "无上限"
        elif rem5_val is None:
            bar5_str, pct5_str = render_bar(0), "未知 "
        else:
            bar5_str, pct5_str = render_bar(rem5_val), f"剩余 {rem5_val:>3}%"
        if rem7_val is None:
            bar7_str, pct7_str = render_bar(0), "未知 "
        else:
            bar7_str, pct7_str = render_bar(rem7_val), f"剩余 {rem7_val:>3}%"
        print(f"  5h 滑窗  : [{bar5_str}] {pct5_str}  | {item['note_5h']}")
        print(f"  7d 周限额: [{bar7_str}] {pct7_str}  | {item['note_7d']}")
        if is_curr and item["burn_1h_usd"] > 0:
            tte_note = ""
            if item.get("burn_5h_pct_hr", 0) > 0 and (rem5_val or 0) > 0:
                tte_sec = int(round((rem5_val / item["burn_5h_pct_hr"]) * 3600))
                tte_note = f" · 按当前速率预计可续航 ~{format_compact_eta(tte_sec)}"
            print(f"  近1h速率 : 消耗 ${item['burn_1h_usd']:.2f}/h (约合 5h 滑窗 {item['burn_5h_pct_hr']:.1f}%/h{tte_note})")
        if is_curr:
            print(f"  最近活跃 : {item['last_active_str']}  (服务端锚点: {item['fetched_str']} · statusLine 实时回写)")
        else:
            print(f"  最后活跃 : {item['last_active_str']}  (归档时间: {item['saved_str']})")

    if valid_accounts and relay_rec:
        print("\n" + "-" * 84)
        act = relay_rec["action"]
        if act == "stay":
            print(
                f" 💡 调度建议 : 当前账号 [{relay_rec['target']}] 无需切换 "
                f"(可用 {relay_rec['current_effective_rem']}% · 含10%防抖阈值保护)。"
            )
        elif act == "switch":
            reason_tag = " [周限额优先消纳/Consume-First]" if relay_rec.get("reason") == "consume_first_7d" else ""
            print(
                f" ⭐ 调度建议 : 建议在 Claude-Local 中一键接力切换至暂存账号 [{relay_rec['target']}] "
                f"(可用 {relay_rec['target_effective_rem']}%){reason_tag}，切换后执行 claude --resume 无缝续接会话。"
            )
        else:
            eta_sec = relay_rec.get("fastest_reset_eta_sec")
            if relay_rec.get("target") and eta_sec:
                print(
                    f" ⛔ 调度建议 : 全部账号当前额度均已耗尽，最快恢复账号为 [{relay_rec['target']}] "
                    f"(预计 {format_compact_eta(eta_sec)} 后解封)。"
                )
            else:
                print(" ⛔ 调度建议 : 全部账号当前额度均已耗尽，请等待最快重置窗口解封。")
    print("=" * 84)


if __name__ == "__main__":
    main()
