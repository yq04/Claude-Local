#!/usr/bin/env python3
# [INPUT]: src-tauri/src/main.rs generate_handler![] registry, all #[tauri::command] Rust definitions, and src/**/*.{ts,tsx} invoke() usages.
# [OUTPUT]: Deterministic src/ipc/generated/bindings.ts (TauriCommandName, TauriCommandArgs, ORPHAN_DEPRECATED_COMMANDS, IPC_BINDINGS_SHA256) with --check verification.
# [POS]: L3 zero-dependency Tauri IPC contract generator (pure Python stdlib, UTF-8 no-BOM + pure LF).
# [PROTOCOL]: Update this header and scripts/CLAUDE.md when Tauri command signature conventions change.
"""Generate strict TypeScript IPC command argument bindings from src-tauri/src/."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN_RS = ROOT / "src-tauri/src/main.rs"
RUST_SRC = ROOT / "src-tauri/src"
TS_SRC = ROOT / "src"
OUT_PATH = ROOT / "src/ipc/generated/bindings.ts"

TAURI_INJECTED_TYPES = (
    "AppHandle",
    "State",
    "Window",
    "Webview",
    "WebviewWindow",
    "Runtime",
    "Manager",
)


@dataclass
class CommandParam:
    rust_name: str
    js_name: str
    ts_type: str
    optional: bool


@dataclass
class CommandSpec:
    name: str
    qualified: str
    source_rel: str
    params: list[CommandParam]
    rename_all: str


def snake_to_camel(name: str) -> str:
    clean = name.lstrip("_")
    parts = clean.split("_")
    if not parts:
        return clean
    return parts[0] + "".join(p[:1].upper() + p[1:] for p in parts[1:] if p)


def split_top_level(text: str, sep: str = ",") -> list[str]:
    parts: list[str] = []
    cur: list[str] = []
    depth_angle = 0
    depth_paren = 0
    depth_bracket = 0
    depth_brace = 0
    in_str = False
    i = 0
    while i < len(text):
        ch = text[i]
        if in_str:
            cur.append(ch)
            if ch == "\\" and i + 1 < len(text):
                cur.append(text[i + 1])
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            cur.append(ch)
        elif ch == "<":
            depth_angle += 1
            cur.append(ch)
        elif ch == ">":
            depth_angle = max(0, depth_angle - 1)
            cur.append(ch)
        elif ch == "(":
            depth_paren += 1
            cur.append(ch)
        elif ch == ")":
            depth_paren = max(0, depth_paren - 1)
            cur.append(ch)
        elif ch == "[":
            depth_bracket += 1
            cur.append(ch)
        elif ch == "]":
            depth_bracket = max(0, depth_bracket - 1)
            cur.append(ch)
        elif ch == "{":
            depth_brace += 1
            cur.append(ch)
        elif ch == "}":
            depth_brace = max(0, depth_brace - 1)
            cur.append(ch)
        elif (
            ch == sep
            and depth_angle == 0
            and depth_paren == 0
            and depth_bracket == 0
            and depth_brace == 0
        ):
            parts.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
        i += 1
    tail = "".join(cur).strip()
    if tail:
        parts.append(tail)
    return parts


def strip_generic_wrapper(rust_ty: str, wrapper: str) -> str | None:
    ty = rust_ty.strip()
    # Handle std::option::Option<T>, tauri::ipc::Channel<T>, etc.
    m = re.match(rf"^(?:[A-Za-z0-9_]+::)*{wrapper}\s*<([\s\S]+)>$", ty)
    if not m:
        return None
    return m.group(1).strip()


def is_injected_param(rust_ty: str) -> bool:
    ty = rust_ty.strip()
    if ty.startswith("&"):
        ty = ty.lstrip("&").strip()
        ty = re.sub(r"^'[A-Za-z0-9_]+\s+", "", ty)
        if ty.startswith("mut "):
            ty = ty[4:].strip()
    base = ty.split("<", 1)[0].strip()
    short = base.split("::")[-1]
    return short in TAURI_INJECTED_TYPES


def rust_type_to_ts(rust_ty: str) -> tuple[str, bool]:
    """Map a Rust parameter type to `(ts_type, is_optional)`."""
    ty = " ".join(rust_ty.split()).strip()
    if ty.startswith("&"):
        ty = ty.lstrip("&").strip()
        ty = re.sub(r"^'[A-Za-z0-9_]+\s+", "", ty)
        if ty.startswith("mut "):
            ty = ty[4:].strip()

    inner_opt = strip_generic_wrapper(ty, "Option")
    if inner_opt is not None:
        inner_ts, _ = rust_type_to_ts(inner_opt)
        if " | null" in inner_ts or inner_ts == "unknown":
            return inner_ts, True
        return f"{inner_ts} | null", True

    inner_vec = strip_generic_wrapper(ty, "Vec")
    if inner_vec is not None:
        inner_ts, _ = rust_type_to_ts(inner_vec)
        if "|" in inner_ts:
            return f"({inner_ts})[]", False
        return f"{inner_ts}[]", False

    inner_chan = strip_generic_wrapper(ty, "Channel")
    if inner_chan is not None:
        return "unknown", False

    for map_name in ("HashMap", "BTreeMap"):
        inner_map = strip_generic_wrapper(ty, map_name)
        if inner_map is not None:
            kv = split_top_level(inner_map, ",")
            if len(kv) == 2:
                k_ts, _ = rust_type_to_ts(kv[0])
                v_ts, _ = rust_type_to_ts(kv[1])
                key_t = "string" if k_ts == "string" else "string"
                return f"Record<{key_t}, {v_ts}>", False
            return "Record<string, unknown>", False

    short = ty.split("::")[-1]
    if short in ("String", "str", "PathBuf", "Path"):
        return "string", False
    if short == "bool":
        return "boolean", False
    if short in ("u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize", "f32", "f64"):
        return "number", False
    if short == "Value":
        return "unknown", False
    # Structured serde structs (e.g. Policy, Config, SmartRelayConfig, WakeupConfig, etc.)
    return "Record<string, unknown>", False


def parse_registered_commands() -> list[str]:
    src = MAIN_RS.read_text(encoding="utf-8")
    m = re.search(r"generate_handler!\s*\[([\s\S]*?)\]", src)
    if not m:
        raise RuntimeError("Could not locate tauri::generate_handler![...] in src-tauri/src/main.rs")
    entries: list[str] = []
    for raw in m.group(1).split(","):
        line = re.sub(r"//[^\n]*", "", raw).strip()
        if line:
            entries.append(line)
    return entries


def parse_command_definitions() -> dict[str, tuple[str, str, str]]:
    """Return map `fn_name -> (source_rel, command_attr_args, params_src)`."""
    found: dict[str, tuple[str, str, str]] = {}
    attr_fn_re = re.compile(
        r"#\[\s*tauri::command(?:\(([^)]*)\))?\s*\]"
        r"(?:\s*#\[[^\]]*\])*"
        r"\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)\s*\(",
        re.MULTILINE,
    )
    for rs_path in sorted(RUST_SRC.rglob("*.rs")):
        txt = rs_path.read_text(encoding="utf-8")
        rel = rs_path.relative_to(ROOT).as_posix()
        for m in attr_fn_re.finditer(txt):
            cmd_attr = (m.group(1) or "").strip()
            fn_name = m.group(2)
            # Balance parentheses from m.end() - 1
            open_idx = m.end() - 1
            depth = 0
            close_idx = -1
            for i in range(open_idx, len(txt)):
                if txt[i] == "(":
                    depth += 1
                elif txt[i] == ")":
                    depth -= 1
                    if depth == 0:
                        close_idx = i
                        break
            if close_idx == -1:
                raise RuntimeError(f"Unbalanced parameter list for #[tauri::command] fn {fn_name} in {rel}")
            params_src = txt[open_idx + 1 : close_idx]
            found[fn_name] = (rel, cmd_attr, params_src)
    return found


def build_command_specs() -> list[CommandSpec]:
    registered = parse_registered_commands()
    defs = parse_command_definitions()
    specs: list[CommandSpec] = []

    for qualified in registered:
        fn_name = qualified.split("::")[-1]
        if fn_name not in defs:
            raise RuntimeError(f"Registered command `{qualified}` has no matching #[tauri::command] fn `{fn_name}`")
        source_rel, cmd_attr, params_src = defs[fn_name]
        rename_all = "camelCase"
        m_rename = re.search(r'rename_all\s*=\s*"([^"]+)"', cmd_attr)
        if m_rename:
            rename_all = m_rename.group(1)

        params: list[CommandParam] = []
        # Strip comments inside parameter list
        cleaned_params = re.sub(r"//[^\n]*", "", params_src)
        for raw_param in split_top_level(cleaned_params, ","):
            if not raw_param:
                continue
            # Strip parameter attributes like `#[allow(...)]`
            param_no_attr = re.sub(r"^\s*(?:#\[[^\]]*\]\s*)*", "", raw_param)
            if ":" not in param_no_attr:
                continue
            lhs, rhs = param_no_attr.split(":", 1)
            rust_name = lhs.strip().removeprefix("mut ").strip()
            rust_ty = rhs.strip()
            if is_injected_param(rust_ty):
                continue
            ts_type, optional = rust_type_to_ts(rust_ty)
            if rename_all == "snake_case":
                js_name = rust_name.lstrip("_")
            else:
                js_name = snake_to_camel(rust_name)
            params.append(
                CommandParam(
                    rust_name=rust_name,
                    js_name=js_name,
                    ts_type=ts_type,
                    optional=optional,
                )
            )
        specs.append(
            CommandSpec(
                name=fn_name,
                qualified=qualified,
                source_rel=source_rel,
                params=params,
                rename_all=rename_all,
            )
        )
    return specs


def find_frontend_invoked_commands(registered_names: set[str]) -> set[str]:
    invoked: set[str] = set()
    # Match any exact string literal matching a registered command name in production src/ files
    # (handles direct invoke('cmd'), helper wrappers run('cmd', ...), and command maps).
    cmd_literal_re = re.compile(r"""['"]([a-z][a-z0-9_]{2,})['"]""")
    for ts_file in sorted(TS_SRC.rglob("*")):
        if not ts_file.is_file() or ts_file.suffix not in (".ts", ".tsx"):
            continue
        if ".test." in ts_file.name or ts_file.as_posix().endswith("ipc/generated/bindings.ts"):
            continue
        text = ts_file.read_text(encoding="utf-8")
        # Strip comments so doc comments never mask an orphan command
        text = re.sub(r"/\*[\s\S]*?\*/", " ", text)
        text = re.sub(r"//[^\n]*", " ", text)
        for m in cmd_literal_re.finditer(text):
            lit = m.group(1)
            if lit in registered_names:
                invoked.add(lit)
    return invoked


def render_bindings(specs: list[CommandSpec], invoked: set[str]) -> str:
    all_names = [s.name for s in specs]
    orphans = [name for name in all_names if name not in invoked]

    # Compute deterministic contract hash from command names and typed params
    hash_payload = [
        {
            "name": s.name,
            "source": s.source_rel,
            "rename_all": s.rename_all,
            "params": [
                {"js": p.js_name, "ts": p.ts_type, "opt": p.optional} for p in s.params
            ],
        }
        for s in specs
    ]
    digest = hashlib.sha256(
        json.dumps(hash_payload, sort_keys=True, separators=(",", ":")).encode("utf-8")
    ).hexdigest()

    lines: list[str] = [
        "// AUTO-GENERATED FROM src-tauri/src/main.rs & #[tauri::command] — DO NOT EDIT",
        f"// IPC_BINDINGS_SHA256: {digest}",
        "// Regenerate with: python scripts/gen_ipc_bindings.py",
        "/**",
        " * [INPUT]: src-tauri/src/main.rs generate_handler![] (112 commands) and Rust #[tauri::command] signatures.",
        " * [OUTPUT]: Compile-time TauriCommandName union, TauriCommandArgs parameter map, ORPHAN_DEPRECATED_COMMANDS list, and IPC_BINDINGS_SHA256.",
        " * [POS]: L3 generated IPC contract consumed by src/ipc/client.ts AppTransport.",
        " * [PROTOCOL]: Run `python scripts/gen_ipc_bindings.py` after adding or changing any #[tauri::command].",
        " */",
        "",
        f"export const IPC_BINDINGS_SHA256 = {json.dumps(digest)} as const;",
        f"export const TAURI_COMMAND_COUNT = {len(specs)} as const;",
        "",
        "export const TAURI_COMMANDS = [",
    ]
    for name in all_names:
        lines.append(f"  {json.dumps(name)},")
    lines.append("] as const;")
    lines.append("")
    lines.append("export type TauriCommandName = (typeof TAURI_COMMANDS)[number];")
    lines.append("")
    lines.append("export interface TauriCommandArgs {")
    for spec in specs:
        if not spec.params:
            lines.append(f"  {spec.name}: Record<string, never>;")
        else:
            fields = "; ".join(
                f"{p.js_name}{'?' if p.optional else ''}: {p.ts_type}" for p in spec.params
            )
            lines.append(f"  {spec.name}: {{ {fields} }};")
    lines.append("}")
    lines.append("")
    lines.append("export type TauriCommandArgsInput<C extends TauriCommandName> =")
    lines.append("  keyof TauriCommandArgs[C] extends never")
    lines.append("    ? [args?: Record<string, never>]")
    lines.append("    : {} extends TauriCommandArgs[C]")
    lines.append("      ? [args?: TauriCommandArgs[C]]")
    lines.append("      : [args: TauriCommandArgs[C]];")
    lines.append("")
    lines.append("/**")
    lines.append(" * Commands registered in main.rs with zero static production invoke() sites under src/.")
    lines.append(" * Retained for backwards compatibility, test harnesses, or explicit deprecation tracking.")
    lines.append(" */")
    lines.append("export const ORPHAN_DEPRECATED_COMMANDS = [")
    for name in orphans:
        lines.append(f"  {json.dumps(name)},")
    lines.append("] as const;")
    lines.append("")
    lines.append("export type OrphanDeprecatedCommand = (typeof ORPHAN_DEPRECATED_COMMANDS)[number];")
    lines.append("")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Generate or verify src/ipc/generated/bindings.ts from Rust commands.")
    parser.add_argument("--check", action="store_true", help="Check bindings are up-to-date without writing.")
    args = parser.parse_args(argv)

    specs = build_command_specs()
    invoked = find_frontend_invoked_commands({s.name for s in specs})
    rendered = render_bindings(specs, invoked)
    expected = rendered.encode("utf-8")

    if args.check:
        if not OUT_PATH.is_file() or OUT_PATH.read_bytes() != expected:
            print(f"[gen_ipc_bindings] DRIFT DETECTED: {OUT_PATH.relative_to(ROOT).as_posix()}")
            print("[gen_ipc_bindings] Run `python scripts/gen_ipc_bindings.py` to synchronize.")
            return 1
        orphans = [s.name for s in specs if s.name not in invoked]
        print(
            f"[gen_ipc_bindings] CHECK OK: commands={len(specs)}, orphans={len(orphans)}, "
            f"out={OUT_PATH.relative_to(ROOT).as_posix()}"
        )
        return 0

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_bytes(expected)
    orphans = [s.name for s in specs if s.name not in invoked]
    print(
        f"[gen_ipc_bindings] GENERATED: commands={len(specs)}, orphans={len(orphans)}, "
        f"out={OUT_PATH.relative_to(ROOT).as_posix()}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
