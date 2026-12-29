#!/usr/bin/env python3
# [INPUT]: src/locales/zh.yaml and src/locales/en.yaml (flat key -> localized string catalogs).
# [OUTPUT]: Deterministic src/locales/generated-keys.d.ts exporting I18nKey, I18nParams, I18nKeyWithParams, and I18nKeyNoParams with --check verification.
# [POS]: L3 pure-stdlib bilingual type generator (zero PyYAML requirement; validates 1:1 keys, zero duplicate keys, zero CJK in en.yaml values, and 1:1 placeholder sets).
# [PROTOCOL]: Update this header and scripts/CLAUDE.md when locale format or placeholder syntax changes.
"""Generate compile-time TypeScript i18n key & parameter declarations from zh.yaml / en.yaml."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ZH_YAML = ROOT / "src/locales/zh.yaml"
EN_YAML = ROOT / "src/locales/en.yaml"
OUT_PATH = ROOT / "src/locales/generated-keys.d.ts"

SLOT_RE = re.compile(r"\{(\w+)\}")
CJK_RE = re.compile(r"[\u3400-\u9fff]")


def unescape_yaml_double_quoted(raw: str) -> str:
    """Decode a YAML double-quoted scalar using pure stdlib."""
    # YAML double-quoted escapes are a superset of JSON string escapes (plus \0, \xNN, etc.).
    # Fast-path via json.loads when valid JSON escapes.
    try:
        val = json.loads(raw)
        if isinstance(val, str):
            return val
    except json.JSONDecodeError:
        pass
    # Fallback manual decoder for YAML-specific escapes inside "..."
    body = raw[1:-1]
    out: list[str] = []
    i = 0
    n = len(body)
    simple = {
        '"': '"',
        "\\": "\\",
        "/": "/",
        "n": "\n",
        "r": "\r",
        "t": "\t",
        "b": "\b",
        "f": "\f",
        "0": "\x00",
    }
    while i < n:
        ch = body[i]
        if ch == "\\" and i + 1 < n:
            nxt = body[i + 1]
            if nxt in simple:
                out.append(simple[nxt])
                i += 2
                continue
            if nxt == "u" and i + 5 < n:
                out.append(chr(int(body[i + 2 : i + 6], 16)))
                i += 6
                continue
            if nxt == "x" and i + 3 < n:
                out.append(chr(int(body[i + 2 : i + 4], 16)))
                i += 4
                continue
            out.append(nxt)
            i += 2
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def parse_flat_yaml_catalog(path: Path) -> dict[str, str]:
    """Parse flat top-level `key: value` YAML file using pure Python stdlib."""
    raw_bytes = path.read_bytes()
    if raw_bytes.startswith(b"\xef\xbb\xbf") or b"\r\n" in raw_bytes:
        raise ValueError(f"Locale catalog must be UTF-8 no-BOM + pure LF: {path}")
    text = raw_bytes.decode("utf-8")
    catalog: dict[str, str] = {}
    dupes: list[str] = []

    for line_no, line in enumerate(text.split("\n"), start=1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        # Parse key (either double-quoted, single-quoted, or bare)
        if stripped.startswith('"'):
            i = 1
            while i < len(stripped):
                if stripped[i] == "\\" and i + 1 < len(stripped):
                    i += 2
                    continue
                if stripped[i] == '"':
                    break
                i += 1
            if i >= len(stripped) or i + 1 >= len(stripped) or stripped[i + 1] != ":":
                raise ValueError(f"Malformed quoted key at {path}:{line_no}: {line[:80]}")
            key = unescape_yaml_double_quoted(stripped[: i + 1])
            val_raw = stripped[i + 2 :].strip()
        elif stripped.startswith("'"):
            i = 1
            while i < len(stripped):
                if stripped[i] == "'":
                    if i + 1 < len(stripped) and stripped[i + 1] == "'":
                        i += 2
                        continue
                    break
                i += 1
            if i >= len(stripped) or i + 1 >= len(stripped) or stripped[i + 1] != ":":
                raise ValueError(f"Malformed single-quoted key at {path}:{line_no}: {line[:80]}")
            key = stripped[1:i].replace("''", "'")
            val_raw = stripped[i + 2 :].strip()
        else:
            colon = stripped.find(":")
            if colon <= 0:
                raise ValueError(f"Malformed YAML entry at {path}:{line_no}: {line[:80]}")
            key = stripped[:colon].strip()
            val_raw = stripped[colon + 1 :].strip()

        if val_raw.startswith('"') and val_raw.endswith('"') and len(val_raw) >= 2:
            val = unescape_yaml_double_quoted(val_raw)
        elif val_raw.startswith("'") and val_raw.endswith("'") and len(val_raw) >= 2:
            val = val_raw[1:-1].replace("''", "'")
        else:
            val = val_raw

        if key in catalog:
            dupes.append(key)
        catalog[key] = val

    if dupes:
        raise ValueError(f"Duplicate keys in {path.name}: {dupes[:10]}")
    return catalog


def extract_slots(value: str) -> list[str]:
    return sorted(set(SLOT_RE.findall(value)))


def validate_and_collect() -> tuple[list[str], dict[str, list[str]], str]:
    zh = parse_flat_yaml_catalog(ZH_YAML)
    en = parse_flat_yaml_catalog(EN_YAML)

    zh_keys = set(zh.keys())
    en_keys = set(en.keys())
    if zh_keys != en_keys:
        missing_en = sorted(zh_keys - en_keys)[:10]
        missing_zh = sorted(en_keys - zh_keys)[:10]
        raise ValueError(
            f"Locale key mismatch: missing_in_en={missing_en}, missing_in_zh={missing_zh}"
        )

    slot_map: dict[str, list[str]] = {}
    ordered_keys = sorted(zh.keys())
    for key in ordered_keys:
        zh_val = zh[key]
        en_val = en[key]
        if not en_val:
            raise ValueError(f"Empty en.yaml value for key: {key!r}")
        if CJK_RE.search(en_val.replace("Claude-Local Browser.app", "")):
            raise ValueError(f"CJK character found in en.yaml value for key {key!r}: {en_val!r}")
        zh_slots = extract_slots(zh_val)
        en_slots = extract_slots(en_val)
        if zh_slots != en_slots:
            raise ValueError(
                f"Placeholder mismatch for key {key!r}: zh={zh_slots} vs en={en_slots}"
            )
        slot_map[key] = zh_slots

    hasher = hashlib.sha256()
    hasher.update(ZH_YAML.read_bytes())
    hasher.update(b"\x00")
    hasher.update(EN_YAML.read_bytes())
    return ordered_keys, slot_map, hasher.hexdigest()


def render_dts(keys: list[str], slot_map: dict[str, list[str]], digest: str) -> str:
    with_params = [k for k in keys if slot_map[k]]
    no_params = [k for k in keys if not slot_map[k]]

    lines: list[str] = [
        "// AUTO-GENERATED FROM src/locales/zh.yaml & en.yaml — DO NOT EDIT",
        f"// LOCALES_SHA256: {digest}",
        "// Regenerate with: python scripts/gen_i18n_types.py",
        "/**",
        " * [INPUT]: src/locales/zh.yaml and src/locales/en.yaml (strict 1:1 keys & {slot} placeholders).",
        " * [OUTPUT]: Compile-time I18nKey, I18nParams, I18nKeyWithParams, and I18nKeyNoParams declarations.",
        " * [POS]: L3 generated localization type surface for compile-time safe t() calls.",
        " * [PROTOCOL]: Run `python scripts/gen_i18n_types.py` after editing zh.yaml / en.yaml.",
        " */",
        "",
        "export type I18nParamValue = string | number;",
        "",
        "export interface I18nParams {",
    ]
    for key in keys:
        slots = slot_map[key]
        k_lit = json.dumps(key, ensure_ascii=False)
        if not slots:
            lines.append(f"  {k_lit}: Record<string, never>;")
        else:
            fields = "; ".join(f"{s}: I18nParamValue" for s in slots)
            lines.append(f"  {k_lit}: {{ {fields} }};")
    lines.append("}")
    lines.append("")
    lines.append("export type I18nKey = keyof I18nParams;")
    lines.append("")
    lines.append("export type I18nKeyWithParams =")
    for idx, key in enumerate(with_params):
        k_lit = json.dumps(key, ensure_ascii=False)
        suffix = ";" if idx == len(with_params) - 1 else ""
        lines.append(f"  | {k_lit}{suffix}")
    lines.append("")
    lines.append("export type I18nKeyNoParams = Exclude<I18nKey, I18nKeyWithParams>;")
    lines.append("")
    lines.append(f"export declare const I18N_KEY_COUNT: {len(keys)};")
    lines.append(f"export declare const I18N_KEY_WITH_PARAMS_COUNT: {len(with_params)};")
    lines.append(f"export declare const I18N_KEY_NO_PARAMS_COUNT: {len(no_params)};")
    lines.append("")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="Generate or verify src/locales/generated-keys.d.ts from zh.yaml & en.yaml."
    )
    parser.add_argument("--check", action="store_true", help="Verify generated declaration is up-to-date without writing.")
    args = parser.parse_args(argv)

    keys, slot_map, digest = validate_and_collect()
    rendered = render_dts(keys, slot_map, digest)
    expected = rendered.encode("utf-8")

    with_params_count = sum(1 for k in keys if slot_map[k])
    no_params_count = len(keys) - with_params_count

    if args.check:
        if not OUT_PATH.is_file() or OUT_PATH.read_bytes() != expected:
            print(f"[gen_i18n_types] DRIFT DETECTED: {OUT_PATH.relative_to(ROOT).as_posix()}")
            print("[gen_i18n_types] Run `python scripts/gen_i18n_types.py` to synchronize.")
            return 1
        print(
            f"[gen_i18n_types] CHECK OK: keys={len(keys)} (with_params={with_params_count}, "
            f"no_params={no_params_count}), sha256={digest[:12]}"
        )
        return 0

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_bytes(expected)
    print(
        f"[gen_i18n_types] GENERATED: keys={len(keys)} (with_params={with_params_count}, "
        f"no_params={no_params_count}), out={OUT_PATH.relative_to(ROOT).as_posix()}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
