#!/usr/bin/env python3
# [INPUT]: spec/{models,routing,cli-shield,cleanroom-keys,limits,version,mv3-bridge-schema}.json and optional fenced Python/PowerShell targets.
# [OUTPUT]: Deterministic generated_specs.rs, src/generated/specs.ts, and fenced inline blocks with --check zero-drift verification.
# [POS]: L3 single-source-of-truth code generator (pure Python stdlib, UTF-8 no-BOM + pure LF, zero new runtime-resources.json entries).
# [PROTOCOL]: Update this header and scripts/CLAUDE.md when adding new spec files or generated targets.
"""Generate Rust/TypeScript constants and fenced Python/PowerShell blocks from spec/*.json."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
SPEC_DIR = ROOT / "spec"
RUST_OUT = ROOT / "src-tauri/src/generated_specs.rs"
TS_OUT = ROOT / "src/generated/specs.ts"

SPEC_FILES = (
    "models.json",
    "routing.json",
    "cli-shield.json",
    "cleanroom-keys.json",
    "limits.json",
    "version.json",
    "mv3-bridge-schema.json",
)

FENCE_SCAN_DIRS = (
    ROOT / "scripts",
)

FENCE_START_RE = re.compile(r"^(\s*)#\s*===\s*BEGIN GENERATED SPEC:([a-zA-Z0-9_.-]+)\s*===\s*$")
FENCE_END_RE = re.compile(r"^(\s*)#\s*===\s*END GENERATED SPEC:([a-zA-Z0-9_.-]+)\s*===\s*$")


def load_specs() -> tuple[dict[str, dict[str, Any]], str]:
    specs: dict[str, dict[str, Any]] = {}
    hasher = hashlib.sha256()
    for name in SPEC_FILES:
        path = SPEC_DIR / name
        if not path.is_file():
            raise FileNotFoundError(f"Missing required spec file: {path}")
        raw = path.read_bytes()
        if raw.startswith(b"\xef\xbb\xbf") or b"\r\n" in raw:
            raise ValueError(f"Spec file must be UTF-8 no-BOM + pure LF: {path}")
        hasher.update(name.encode("utf-8"))
        hasher.update(b"\x00")
        hasher.update(raw)
        hasher.update(b"\x00")
        specs[name[:-5]] = json.loads(raw.decode("utf-8"))
    validate_specs(specs)
    return specs, hasher.hexdigest()


def validate_specs(specs: dict[str, dict[str, Any]]) -> None:
    cleanroom = specs["cleanroom-keys"]
    device_all = set(cleanroom["device_stable"]) | set(cleanroom["device_derived"])
    account_all = set(cleanroom["account_owned"]) | set(cleanroom["account_ephemeral"])
    overlap = device_all & account_all
    if overlap:
        raise ValueError(f"cleanroom-keys.json device/account overlap: {sorted(overlap)}")
    overlap_dev = set(cleanroom["device_stable"]) & set(cleanroom["device_derived"])
    if overlap_dev:
        raise ValueError(f"cleanroom-keys.json device_stable/device_derived overlap: {sorted(overlap_dev)}")
    overlap_acct = set(cleanroom["account_owned"]) & set(cleanroom["account_ephemeral"])
    if overlap_acct:
        raise ValueError(f"cleanroom-keys.json account_owned/account_ephemeral overlap: {sorted(overlap_acct)}")

    routing = specs["routing"]
    if len(routing["protected_no_proxy_domains"]) != 30:
        raise ValueError(
            f"routing.json protected_no_proxy_domains expected 30, got {len(routing['protected_no_proxy_domains'])}"
        )
    if set(routing["hosting_asns"]) & set(routing["residential_asns"]):
        raise ValueError("routing.json hosting_asns and residential_asns must be disjoint")

    shield = specs["cli-shield"]
    if len(shield["benign_slot_claude_code_env_keys_upper"]) != 22:
        raise ValueError(
            f"cli-shield.json benign_slot_claude_code_env_keys_upper expected 22, got {len(shield['benign_slot_claude_code_env_keys_upper'])}"
        )

    mv3 = specs["mv3-bridge-schema"]
    if len(mv3["valid_kyc_statuses"]) != 10:
        raise ValueError(f"mv3-bridge-schema.json valid_kyc_statuses expected 10, got {len(mv3['valid_kyc_statuses'])}")
    if len(mv3["relay_error_keys"]) != 33:
        raise ValueError(f"mv3-bridge-schema.json relay_error_keys expected 33, got {len(mv3['relay_error_keys'])}")


def rs_str(val: str) -> str:
    return json.dumps(val, ensure_ascii=False)


def rs_f64(val: int | float) -> str:
    """Format an exact Rust f64 literal preserving IEEE-754 round-trip equality."""
    f = float(val)
    text = repr(f)
    if "." not in text and "e" not in text and "E" not in text:
        text += ".0"
    if float(text) != f:
        raise ValueError(f"Rust f64 formatting lost precision for {val!r} -> {text!r}")
    return text


def rs_str_slice(name: str, items: list[str]) -> str:
    lines = [f"pub const {name}: &[&str] = &["]
    for item in items:
        lines.append(f"    {rs_str(item)},")
    lines.append("];")
    return "\n".join(lines)


def rs_u32_slice(name: str, items: list[int]) -> str:
    lines = [f"pub const {name}: &[u32] = &["]
    for i in range(0, len(items), 10):
        chunk = ", ".join(str(x) for x in items[i : i + 10])
        lines.append(f"    {chunk},")
    lines.append("];")
    return "\n".join(lines)


def rs_kv_slice(name: str, mapping: dict[str, str]) -> str:
    lines = [f"pub const {name}: &[(&str, &str)] = &["]
    for k, v in mapping.items():
        lines.append(f"    ({rs_str(k)}, {rs_str(v)}),")
    lines.append("];")
    return "\n".join(lines)


def render_rust(specs: dict[str, dict[str, Any]], digest: str) -> str:
    models = specs["models"]
    routing = specs["routing"]
    shield = specs["cli-shield"]
    cleanroom = specs["cleanroom-keys"]
    limits = specs["limits"]
    version = specs["version"]
    mv3 = specs["mv3-bridge-schema"]

    pricing = models["pricing"]
    account_cleanup = list(cleanroom["account_owned"]) + list(cleanroom["account_ephemeral"])

    blocks: list[str] = [
        "// AUTO-GENERATED FROM spec/*.json — DO NOT EDIT",
        f"// SPEC_SHA256: {digest}",
        "// Regenerate with: python scripts/gen_specs.py",
        "// [INPUT]: spec/{models,routing,cli-shield,cleanroom-keys,limits,version,mv3-bridge-schema}.json.",
        "// [OUTPUT]: Read-only Rust single-source constants matching TypeScript, Python, and PowerShell specs.",
        "// [POS]: L3 generated spec constants module; strictly zero runtime I/O.",
        "// [PROTOCOL]: Edit spec/*.json and run `python scripts/gen_specs.py` instead of editing this file.",
        "#![allow(dead_code)]",
        "",
        f"pub const SPEC_SHA256: &str = {rs_str(digest)};",
        "",
        "// ===== Product Identity =====",
        f"pub const PRODUCT_NAME: &str = {rs_str(version['product_name'])};",
        f"pub const BUNDLE_IDENTIFIER: &str = {rs_str(version['bundle_identifier'])};",
        f"pub const MAIN_BINARY_NAME: &str = {rs_str(version['main_binary_name'])};",
        f"pub const COMPANION_BROWSER_NAME: &str = {rs_str(version['companion_browser_name'])};",
        "",
        "// ===== Models & Pricing =====",
        rs_str_slice("VALID_DEFAULT_CLI_MODELS", models["valid_default_cli_models"]),
        rs_str_slice("CANONICAL_CLI_MODELS", models["canonical_cli_models"]),
        rs_kv_slice("MODEL_ALIAS_MAP", models["model_alias_map"]),
        rs_str_slice("VALID_DEFAULT_CLI_EFFORTS", models["valid_default_cli_efforts"]),
        rs_str_slice("WAKEUP_MODELS", models["wakeup_models"]),
        f"pub const CACHE_WRITE_5M_MULTIPLIER: f64 = {rs_f64(pricing['cache_write_5m_multiplier'])};",
        f"pub const CACHE_WRITE_1H_MULTIPLIER: f64 = {rs_f64(pricing['cache_write_1h_multiplier'])};",
        f"pub const HAIKU_5_5_LONG_CONTEXT_THRESHOLD_TOKENS: f64 = {rs_f64(pricing['haiku_5_5_long_context_threshold_tokens'])};",
        f"pub const INFERENCE_GEO_US_MULTIPLIER: f64 = {rs_f64(pricing['inference_geo_us_multiplier'])};",
        f"pub const WEB_SEARCH_REQUEST_USD: f64 = {rs_f64(pricing['web_search_request_usd'])};",
        "",
        "#[derive(Clone, Copy, Debug)]",
        "pub struct ModelPricingTierSpec {",
        "    pub id: &'static str,",
        "    pub family: &'static str,",
        "    pub match_substrings: &'static [&'static str],",
        "    pub min_total_input_exclusive: Option<f64>,",
        "    pub max_total_input: Option<f64>,",
        "    pub input_per_m: f64,",
        "    pub output_per_m: f64,",
        "    pub cache_write_5m_per_m: f64,",
        "    pub cache_write_1h_per_m: f64,",
        "    pub cache_read_per_m: f64,",
        "}",
        "",
        "pub const MODEL_PRICING_TIERS: &[ModelPricingTierSpec] = &[",
    ]
    for tier in pricing["tiers"]:
        subs = ", ".join(rs_str(s) for s in tier["match_substrings"])
        min_in = (
            f"Some({rs_f64(tier['min_total_input_tokens_exclusive'])})"
            if "min_total_input_tokens_exclusive" in tier
            else "None"
        )
        max_in = (
            f"Some({rs_f64(tier['max_total_input_tokens'])})"
            if "max_total_input_tokens" in tier
            else "None"
        )
        blocks.extend(
            [
                "    ModelPricingTierSpec {",
                f"        id: {rs_str(tier['id'])},",
                f"        family: {rs_str(tier['family'])},",
                f"        match_substrings: &[{subs}],",
                f"        min_total_input_exclusive: {min_in},",
                f"        max_total_input: {max_in},",
                f"        input_per_m: {rs_f64(tier['input_per_m'])},",
                f"        output_per_m: {rs_f64(tier['output_per_m'])},",
                f"        cache_write_5m_per_m: {rs_f64(tier['cache_write_5m_per_m'])},",
                f"        cache_write_1h_per_m: {rs_f64(tier['cache_write_1h_per_m'])},",
                f"        cache_read_per_m: {rs_f64(tier['cache_read_per_m'])},",
                "    },",
            ]
        )
    blocks.append("];")
    blocks.append("")

    blocks.extend(
        [
            "#[derive(Clone, Copy, Debug)]",
            "pub struct SpeedMultiplierSpec {",
            "    pub speed: &'static str,",
            "    pub match_substrings: &'static [&'static str],",
            "    pub multiplier: f64,",
            "}",
            "",
            "pub const SPEED_MULTIPLIERS: &[SpeedMultiplierSpec] = &[",
        ]
    )
    for sm in pricing["speed_multipliers"]:
        subs = ", ".join(rs_str(s) for s in sm["match_substrings"])
        blocks.extend(
            [
                "    SpeedMultiplierSpec {",
                f"        speed: {rs_str(sm['speed'])},",
                f"        match_substrings: &[{subs}],",
                f"        multiplier: {rs_f64(sm['multiplier'])},",
                "    },",
            ]
        )
    blocks.append("];")
    blocks.append("")

    blocks.extend(
        [
            "// ===== Routing, NO_PROXY, ASNs, ISP Keywords & GeoIP =====",
            f"pub const DEFAULT_DEDICATED_LISTENER_PORT: u16 = {routing['default_dedicated_listener_port']};",
            f"pub const FULL_SAFE_NO_PROXY: &str = {rs_str(routing['full_safe_no_proxy'])};",
            rs_str_slice("ANTHROPIC_CORE_DOMAINS", routing["anthropic_core_domains"]),
            rs_str_slice("PROTECTED_NO_PROXY_DOMAINS", routing["protected_no_proxy_domains"]),
            rs_str_slice("ANTHROPIC_SERVICE_DOMAINS", routing["anthropic_service_domains"]),
            rs_str_slice("DESKTOP_SUPPORT_DOMAINS", routing["desktop_support_domains"]),
            rs_str_slice("ANTHROPIC_PUSH_EXACT_DOMAINS", routing["anthropic_push_exact_domains"]),
            rs_str_slice("ANTHROPIC_OFFICIAL_IPV4_CIDRS", routing["anthropic_official_ipv4_cidrs"]),
            rs_str_slice("ANTHROPIC_OFFICIAL_IPV6_CIDRS", routing["anthropic_official_ipv6_cidrs"]),
            rs_str_slice("UNSUPPORTED_EXIT_COUNTRIES", routing["unsupported_exit_countries"]),
            rs_str_slice("COUNTRY_TRACE_URLS", routing["country_trace_urls"]),
            rs_str_slice("GEOIP_SERVICES", routing["geoip_services"]),
            rs_str_slice("CSP_CONNECT_SRC_ORIGINS", routing["csp_connect_src_origins"]),
            f"pub const PURITY_CLASSIFICATION_SERVICE: &str = {rs_str(routing['purity_services']['classification'])};",
            f"pub const PURITY_IPPURE_SERVICE: &str = {rs_str(routing['purity_services']['ippure'])};",
            f"pub const PURITY_RIPE_RIR_SERVICE: &str = {rs_str(routing['purity_services']['ripe_rir'])};",
            f"pub const PURITY_RIPE_NETINFO_SERVICE: &str = {rs_str(routing['purity_services']['ripe_netinfo'])};",
            f"pub const PURITY_PROXYCHECK_SERVICE: &str = {rs_str(routing['purity_services']['proxycheck'])};",
            rs_u32_slice("HOSTING_ASNS", routing["hosting_asns"]),
            rs_u32_slice("RESIDENTIAL_ASNS", routing["residential_asns"]),
            rs_str_slice("ISP_HOSTING_WORD_KEYWORDS", routing["isp_keywords"]["hosting_word_keywords"]),
            rs_str_slice("ISP_HOSTING_SUBSTRING_KEYWORDS", routing["isp_keywords"]["hosting_substring_keywords"]),
            rs_str_slice("ISP_HOSTING_EXTRA_KEYWORDS", routing["isp_keywords"]["hosting_extra_keywords"]),
            rs_str_slice("ISP_RESIDENTIAL_WORDS", routing["isp_keywords"]["residential_words"]),
            rs_str_slice("ISP_RESIDENTIAL_PHRASES", routing["isp_keywords"]["residential_phrases"]),
            "",
            "// ===== CLI Shield & Anti-Self-Incrimination =====",
            rs_kv_slice("SHIELD_DEFAULT_ENV", shield["shield_default_env"]),
            rs_kv_slice("SLOT_EXTRA_DEFAULT_ENV", shield["slot_extra_default_env"]),
            rs_str_slice("PROXY_ENV_URL_KEYS", shield["proxy_env_url_keys"]),
            rs_str_slice("BENIGN_SLOT_CLAUDE_CODE_ENV_KEYS_UPPER", shield["benign_slot_claude_code_env_keys_upper"]),
            rs_str_slice("STRIP_SLOT_ENV_KEYS", shield["strip_slot_env_keys"]),
            rs_str_slice("FORBIDDEN_INJECT_ENV_EXACT", shield["forbidden_inject_env_exact"]),
            rs_str_slice("FORBIDDEN_INJECT_ENV_PREFIXES", shield["forbidden_inject_env_prefixes"]),
            rs_str_slice("SUPPLY_CHAIN_HELPER_KEYS", shield["supply_chain_helper_keys"]),
            rs_str_slice("STRIP_SLOT_SETTINGS_KEYS_LOWER", shield["strip_slot_settings_keys_lower"]),
            rs_str_slice("OTEL_EXPOSURE_TRUTHY_KEYS", shield["otel_exposure_truthy_keys"]),
            rs_str_slice("OTEL_EXPOSURE_NONEMPTY_KEYS", shield["otel_exposure_nonempty_keys"]),
            rs_str_slice("PROMPT_SELF_INCRIMINATION_ASCII_MARKERS", shield["prompt_self_incrimination_ascii_markers"]),
            rs_str_slice("PROMPT_SELF_INCRIMINATION_CJK_MARKERS", shield["prompt_self_incrimination_cjk_markers"]),
            "",
            "// ===== Cleanroom Key Partitions =====",
            rs_str_slice("CLEANROOM_DEVICE_STABLE", cleanroom["device_stable"]),
            rs_str_slice("CLEANROOM_DEVICE_DERIVED", cleanroom["device_derived"]),
            rs_str_slice("CLEANROOM_ACCOUNT_OWNED", cleanroom["account_owned"]),
            rs_str_slice("CLEANROOM_ACCOUNT_EPHEMERAL", cleanroom["account_ephemeral"]),
            rs_str_slice("CLEANROOM_ACCOUNT_KEYS", account_cleanup),
            rs_str_slice("CLEANROOM_CREDENTIAL_KEYS", cleanroom["credential_keys"]),
            rs_str_slice("CLEANROOM_DESKTOP_CONFIG_KEYS", cleanroom["desktop_config_keys"]),
            rs_str_slice("CLEANROOM_SETTINGS_IDENTITY_KEYS", cleanroom["settings_identity_keys"]),
            rs_str_slice("CLEANROOM_LEGACY_SETTINGS_ARCHIVE_KEYS", cleanroom["legacy_settings_archive"]),
            rs_str_slice("CLEANROOM_REVISION_IGNORED_KEYS", cleanroom["revision_ignored"]),
            rs_str_slice("CLEANROOM_WEB_META_KEEP_KEYS", cleanroom["web_meta_keep"]),
            "",
            "// ===== Cross-Stack Limits =====",
            f"pub const MAX_WEB_META_BYTES: u64 = {limits['max_web_meta_bytes']};",
            f"pub const TOP_DATA_RAM_CAP_BYTES: u64 = {limits['top_data_ram_cap_bytes']};",
            f"pub const MAX_JSONL_LINE_BYTES: usize = {limits['max_jsonl_line_bytes']};",
            f"pub const MAX_JSONL_SCAN_BYTES: u64 = {limits['max_jsonl_scan_bytes']};",
            f"pub const FORK_IGNORE_FILE: &str = {rs_str(limits['fork_ignore_file'])};",
            f"pub const FORK_IGNORE_MAX_BYTES: u64 = {limits['fork_ignore_max_bytes']};",
            f"pub const FORK_IGNORE_TTL_SEC: u64 = {limits['fork_ignore_ttl_sec']};",
            f"pub const FORK_IGNORE_FUTURE_SKEW_SEC: u64 = {limits['fork_ignore_future_skew_sec']};",
            f"pub const FORK_IGNORE_MAX_ID_LEN: usize = {limits['fork_ignore_max_id_len']};",
            f"pub const MAX_MIHOMO_CONFIG_BYTES: usize = {limits['max_mihomo_config_bytes']};",
            f"pub const SMART_RELAY_MAX_BYTES: usize = {limits['smart_relay_max_bytes']};",
            f"pub const ORCHESTRATE_STDIN_MAX_BYTES: usize = {limits['orchestrate_stdin_max_bytes']};",
            f"pub const MAX_SLOT_JSON_BYTES: u64 = {limits['max_slot_json_bytes']};",
            f"pub const MAX_SESSION_JSON_BYTES: u64 = {limits['max_session_json_bytes']};",
            f"pub const MAX_COPY_DEPTH: usize = {limits['max_copy_depth']};",
            f"pub const MAX_COPY_FILES: usize = {limits['max_copy_files']};",
            f"pub const MAX_COPY_BYTES: u64 = {limits['max_copy_bytes']};",
            f"pub const USAGE_PARSER_VERSION: i64 = {limits['usage_parser_version']};",
            f"pub const QUOTA_CACHE_VERSION: u32 = {limits['quota_cache_version']};",
            f"pub const MAX_USAGE_DURATION_MS: u64 = {limits['max_usage_duration_ms']};",
            f"pub const HANDOFF_MAX_BYTES: usize = {limits['handoff_max_bytes']};",
            "",
            "// ===== MV3 Bridge, OnlineQuotaReason, KYC & Relay Errors =====",
            f"pub const MV3_EXTENSION_ID: &str = {rs_str(mv3['mv3']['extension_id'])};",
            f"pub const MV3_EXTENSION_ORIGIN: &str = {rs_str(mv3['mv3']['extension_origin'])};",
            f"pub const MV3_SERVICE_WORKER: &str = {rs_str(mv3['mv3']['service_worker'])};",
            f"pub const MV3_PROTOCOL_VERSION: u8 = {mv3['mv3']['protocol_version']};",
            f"pub const MV3_SYNC_WAIT_SEC: u64 = {mv3['mv3']['sync_wait_sec']};",
            f"pub const MV3_EXISTING_WAIT_SEC: u64 = {mv3['mv3']['existing_wait_sec']};",
            f"pub const MV3_FIRST_BYTE_TIMEOUT_MS: u64 = {mv3['mv3']['first_byte_timeout_ms']};",
            f"pub const MV3_HEADER_BODY_TIMEOUT_MS: u64 = {mv3['mv3']['header_body_timeout_ms']};",
            f"pub const MV3_MAX_BODY_BYTES: usize = {mv3['mv3']['max_body_bytes']};",
            f"pub const MV3_MAX_GRANTS: usize = {mv3['mv3']['max_grants']};",
            f"pub const MV3_ZERO_VALIDITY_SECS: i64 = {mv3['mv3']['zero_validity_secs']};",
            rs_str_slice("ONLINE_QUOTA_PYTHON_REASONS", mv3["online_quota_python_reasons"]),
            rs_str_slice("ONLINE_QUOTA_FRONTEND_REASONS", mv3["online_quota_frontend_reasons"]),
            rs_str_slice("ONLINE_QUOTA_STAGES", mv3["online_quota_stages"]),
            rs_str_slice("ONLINE_QUOTA_RUNTIME_REASONS", mv3["online_quota_runtime_reasons"]),
            rs_str_slice("VALID_KYC_STATUSES", mv3["valid_kyc_statuses"]),
            f"pub const KYC_CHECK_KIND_REGEX: &str = {rs_str(mv3['kyc_check_kind_regex'])};",
            rs_str_slice("RELAY_ERROR_KEYS", mv3["relay_error_keys"]),
            "",
        ]
    )
    return "\n".join(blocks)


def ts_json(val: Any) -> str:
    return json.dumps(val, ensure_ascii=False, indent=2)


def render_typescript(specs: dict[str, dict[str, Any]], digest: str) -> str:
    models = specs["models"]
    routing = specs["routing"]
    shield = specs["cli-shield"]
    cleanroom = specs["cleanroom-keys"]
    limits = specs["limits"]
    version = specs["version"]
    mv3 = specs["mv3-bridge-schema"]

    lines: list[str] = [
        "// AUTO-GENERATED FROM spec/*.json — DO NOT EDIT",
        f"// SPEC_SHA256: {digest}",
        "// Regenerate with: python scripts/gen_specs.py",
        "/**",
        " * [INPUT]: spec/{models,routing,cli-shield,cleanroom-keys,limits,version,mv3-bridge-schema}.json.",
        " * [OUTPUT]: Single-source readonly TypeScript constants and union types synchronized with Rust/Python/PowerShell.",
        " * [POS]: L3 generated specs module; pure compile-time constants with zero runtime side effects.",
        " * [PROTOCOL]: Edit spec/*.json and run `python scripts/gen_specs.py` instead of editing this file.",
        " */",
        "",
        f"export const SPEC_SHA256 = {json.dumps(digest)} as const;",
        "",
        f"export const SPEC_PRODUCT = {ts_json({k: version[k] for k in ('product_name', 'bundle_identifier', 'main_binary_name', 'companion_browser_name')})} as const;",
        "",
        f"export const SPEC_VALID_DEFAULT_CLI_MODELS = {ts_json(models['valid_default_cli_models'])} as const;",
        f"export const SPEC_CANONICAL_CLI_MODELS = {ts_json(models['canonical_cli_models'])} as const;",
        f"export const SPEC_MODEL_ALIAS_MAP: Readonly<Record<string, string>> = {ts_json(models['model_alias_map'])};",
        f"export const SPEC_VALID_DEFAULT_CLI_EFFORTS = {ts_json(models['valid_default_cli_efforts'])} as const;",
        f"export const SPEC_WAKEUP_MODELS = {ts_json(models['wakeup_models'])} as const;",
        f"export const SPEC_MODEL_PRICING = {ts_json(models['pricing'])} as const;",
        "",
        f"export const SPEC_DEFAULT_DEDICATED_LISTENER_PORT = {routing['default_dedicated_listener_port']} as const;",
        f"export const SPEC_FULL_SAFE_NO_PROXY = {json.dumps(routing['full_safe_no_proxy'])} as const;",
        f"export const SPEC_ANTHROPIC_CORE_DOMAINS = {ts_json(routing['anthropic_core_domains'])} as const;",
        f"export const SPEC_PROTECTED_NO_PROXY_DOMAINS = {ts_json(routing['protected_no_proxy_domains'])} as const;",
        f"export const SPEC_ANTHROPIC_SERVICE_DOMAINS = {ts_json(routing['anthropic_service_domains'])} as const;",
        f"export const SPEC_DESKTOP_SUPPORT_DOMAINS = {ts_json(routing['desktop_support_domains'])} as const;",
        f"export const SPEC_ANTHROPIC_PUSH_EXACT_DOMAINS = {ts_json(routing['anthropic_push_exact_domains'])} as const;",
        f"export const SPEC_ANTHROPIC_OFFICIAL_IPV4_CIDRS = {ts_json(routing['anthropic_official_ipv4_cidrs'])} as const;",
        f"export const SPEC_ANTHROPIC_OFFICIAL_IPV6_CIDRS = {ts_json(routing['anthropic_official_ipv6_cidrs'])} as const;",
        f"export const SPEC_UNSUPPORTED_EXIT_COUNTRIES = {ts_json(routing['unsupported_exit_countries'])} as const;",
        f"export const SPEC_COUNTRY_TRACE_URLS = {ts_json(routing['country_trace_urls'])} as const;",
        f"export const SPEC_GEOIP_SERVICES = {ts_json(routing['geoip_services'])} as const;",
        f"export const SPEC_CSP_CONNECT_SRC_ORIGINS = {ts_json(routing['csp_connect_src_origins'])} as const;",
        f"export const SPEC_PURITY_SERVICES = {ts_json(routing['purity_services'])} as const;",
        f"export const SPEC_HOSTING_ASNS = {ts_json(routing['hosting_asns'])} as const;",
        f"export const SPEC_RESIDENTIAL_ASNS = {ts_json(routing['residential_asns'])} as const;",
        f"export const SPEC_ISP_KEYWORDS = {ts_json(routing['isp_keywords'])} as const;",
        "",
        f"export const SPEC_CLI_SHIELD = {ts_json({k: v for k, v in shield.items() if k not in ('$schema_version', 'description')})} as const;",
        "",
        f"export const SPEC_CLEANROOM_KEYS = {ts_json({k: v for k, v in cleanroom.items() if k not in ('$schema_version', 'description')})} as const;",
        "",
        f"export const SPEC_LIMITS = {ts_json({k: v for k, v in limits.items() if k not in ('$schema_version', 'description')})} as const;",
        "",
        f"export const SPEC_MV3_BRIDGE = {ts_json(mv3['mv3'])} as const;",
        f"export const SPEC_ONLINE_QUOTA_PYTHON_REASONS = {ts_json(mv3['online_quota_python_reasons'])} as const;",
        f"export const SPEC_ONLINE_QUOTA_FRONTEND_REASONS = {ts_json(mv3['online_quota_frontend_reasons'])} as const;",
        f"export const SPEC_VALID_KYC_STATUSES = {ts_json(mv3['valid_kyc_statuses'])} as const;",
        f"export const SPEC_RELAY_ERROR_KEYS = {ts_json(mv3['relay_error_keys'])} as const;",
        "",
        "export type SpecOnlineQuotaReason = (typeof SPEC_ONLINE_QUOTA_FRONTEND_REASONS)[number];",
        "export type SpecKycStatus = (typeof SPEC_VALID_KYC_STATUSES)[number];",
        "export type SpecRelayErrorKey = (typeof SPEC_RELAY_ERROR_KEYS)[number];",
        "",
    ]
    return "\n".join(lines)


def render_fenced_block(lang: str, block_name: str, specs: dict[str, dict[str, Any]], indent: str) -> str:
    """Render a named fenced block for Python (.py) or PowerShell (.ps1) inline sync."""
    routing = specs["routing"]
    shield = specs["cli-shield"]
    models = specs["models"]
    cleanroom = specs["cleanroom-keys"]
    mv3 = specs["mv3-bridge-schema"]
    limits = specs["limits"]

    def py_tuple(var_name: str, items: list[str]) -> list[str]:
        out = [f"{indent}{var_name} = ("]
        for item in items:
            out.append(f"{indent}    {json.dumps(item, ensure_ascii=False)},")
        out.append(f"{indent})")
        return out

    def ps_array(var_name: str, items: list[str]) -> list[str]:
        out = [f"{indent}{var_name} = @("]
        for item in items:
            escaped = item.replace("'", "''")
            out.append(f"{indent}    '{escaped}'")
        out.append(f"{indent})")
        return out

    if lang == "py":
        if block_name == "wakeup_models":
            return "\n".join(py_tuple("WAKEUP_MODELS", models["wakeup_models"]))
        if block_name == "valid_kyc_statuses":
            lines = [f"{indent}VALID_KYC_STATUSES = frozenset({{"]
            for s in mv3["valid_kyc_statuses"]:
                lines.append(f"{indent}    {json.dumps(s)},")
            lines.append(f"{indent}}})")
            return "\n".join(lines)
        if block_name == "summary_keep_keys":
            return "\n".join(py_tuple("_SUMMARY_KEEP_KEYS", cleanroom["web_meta_keep"]))
        if block_name == "max_web_meta_bytes":
            return f"{indent}_MAX_WEB_META_BYTES = {limits['max_web_meta_bytes']}"
    elif lang == "ps1":
        if block_name == "protected_no_proxy_domains":
            return "\n".join(ps_array("$script:ProtectedNoProxyDomains", routing["protected_no_proxy_domains"]))
        if block_name == "anthropic_official_ipv4_cidrs":
            return "\n".join(ps_array("$script:AnthropicOfficialIpv4Cidrs", routing["anthropic_official_ipv4_cidrs"]))
        if block_name == "benign_slot_claude_code_env_keys":
            return "\n".join(
                ps_array(
                    "$script:BenignSlotClaudeCodeEnvKeysUpper",
                    shield["benign_slot_claude_code_env_keys_upper"],
                )
            )
        if block_name == "full_safe_no_proxy":
            escaped = routing["full_safe_no_proxy"].replace("'", "''")
            return f"{indent}$script:FullSafeNoProxy = '{escaped}'"

    raise ValueError(f"Unknown generated spec fence `{block_name}` for .{lang}")


def sync_fenced_files(specs: dict[str, dict[str, Any]], check_only: bool) -> tuple[int, list[str]]:
    drifted: list[str] = []
    synced_count = 0
    for scan_dir in FENCE_SCAN_DIRS:
        if not scan_dir.is_dir():
            continue
        for path in sorted(scan_dir.rglob("*")):
            if not path.is_file() or path.suffix not in (".py", ".ps1"):
                continue
            if path.name == "gen_specs.py":
                continue
            raw = path.read_bytes()
            if b"BEGIN GENERATED SPEC:" not in raw:
                continue
            has_bom = raw.startswith(b"\xef\xbb\xbf")
            text = (raw[3:] if has_bom else raw).decode("utf-8")
            lang = path.suffix.lstrip(".")
            lines = text.split("\n")
            new_lines: list[str] = []
            i = 0
            file_fences = 0
            while i < len(lines):
                m_start = FENCE_START_RE.match(lines[i])
                if not m_start:
                    new_lines.append(lines[i])
                    i += 1
                    continue
                indent, block_name = m_start.group(1), m_start.group(2)
                end_idx = -1
                for j in range(i + 1, len(lines)):
                    m_end = FENCE_END_RE.match(lines[j])
                    if m_end and m_end.group(2) == block_name:
                        end_idx = j
                        break
                if end_idx == -1:
                    raise ValueError(f"Unclosed fence `{block_name}` in {path}")
                rendered = render_fenced_block(lang, block_name, specs, indent)
                new_lines.append(lines[i])
                new_lines.extend(rendered.split("\n"))
                new_lines.append(lines[end_idx])
                file_fences += 1
                i = end_idx + 1

            new_text = "\n".join(new_lines)
            new_bytes = (b"\xef\xbb\xbf" if has_bom else b"") + new_text.encode("utf-8")
            synced_count += file_fences
            if new_bytes != raw:
                rel = path.relative_to(ROOT).as_posix()
                if check_only:
                    drifted.append(rel)
                else:
                    path.write_bytes(new_bytes)
    return synced_count, drifted


def write_or_check(path: Path, content: str, check_only: bool) -> bool:
    expected = content.encode("utf-8")
    if check_only:
        return path.is_file() and path.read_bytes() == expected
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(expected)
    return True


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Generate or verify L3 spec outputs from spec/*.json.")
    parser.add_argument("--check", action="store_true", help="Verify generated outputs are up-to-date without writing.")
    args = parser.parse_args(argv)

    specs, digest = load_specs()
    rust_src = render_rust(specs, digest)
    ts_src = render_typescript(specs, digest)

    drifted: list[str] = []
    if not write_or_check(RUST_OUT, rust_src, args.check):
        drifted.append(RUST_OUT.relative_to(ROOT).as_posix())
    if not write_or_check(TS_OUT, ts_src, args.check):
        drifted.append(TS_OUT.relative_to(ROOT).as_posix())

    fenced_blocks, fence_drifted = sync_fenced_files(specs, args.check)
    drifted.extend(fence_drifted)

    if drifted:
        print(f"[gen_specs] DRIFT DETECTED ({len(drifted)}): {', '.join(drifted)}")
        print("[gen_specs] Run `python scripts/gen_specs.py` to synchronize.")
        return 1

    mode = "CHECK OK" if args.check else "GENERATED"
    print(
        f"[gen_specs] {mode}: {len(SPEC_FILES)} specs (sha256={digest[:12]}), "
        f"rust={RUST_OUT.relative_to(ROOT).as_posix()}, ts={TS_OUT.relative_to(ROOT).as_posix()}, "
        f"fenced_blocks={fenced_blocks}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
