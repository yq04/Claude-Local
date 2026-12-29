#!/usr/bin/env python3
# [INPUT]: Git-tracked and live workspace files, version manifests, spec/*.json + generators, Rust/TS/PS/Python source trees, and root/scripts docs.
# [OUTPUT]: Deterministic L2 static guardrails (BOM/LF, 6-file version parity, 3-generator zero-drift --check, anti-ban/arch/IPC/DB invariants, privacy path check, Prose-Rot & budget gates) with exit code 0/1.
# [POS]: Offline CI & pre-flight static guardrail script; pure Python stdlib, read-only, zero system mutations.
# [PROTOCOL]: Update this header and scripts/CLAUDE.md when adding or tightening rules.
"""L2 static engineering guardrails for Claude-Local (The Poteto Pyramid)."""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Strict UTF-8 BOM allowlist for tracked text files:
# Only PowerShell scripts containing non-ASCII/CJK strings that are executed directly
# from disk by Windows PowerShell 5.1 (which otherwise parses no-BOM .ps1 as system ANSI/CP936).
UTF8_BOM_ALLOWLIST: frozenset[str] = frozenset(
    {
        "scripts/claude-relay.ps1",
        "scripts/claude-subagent.ps1",
        # Contains Chinese throw strings & comments and is invoked directly via
        # `& scripts/windows-region.ps1` under PS 5.1 in scripts/test-windows.py:274;
        # src-tauri/src/windows.rs:854 explicitly strips leading '\u{feff}'.
        "scripts/windows-region.ps1",
    }
)

BINARY_EXTENSIONS: frozenset[str] = frozenset(
    {
        ".avif",
        ".baga",
        ".bin",
        ".db",
        ".dll",
        ".exe",
        ".gif",
        ".icns",
        ".ico",
        ".jpeg",
        ".jpg",
        ".msi",
        ".otf",
        ".pak",
        ".png",
        ".sqlite",
        ".ttf",
        ".webp",
        ".woff",
        ".woff2",
        ".zip",
        ".7z",
    }
)

HANDOFF_MAX_BYTES = 28 * 1024  # 28 KiB hard ceiling (target <= 18 KiB)

SYNTHETIC_USERNAMES: frozenset[str] = frozenset(
    {
        "admin",
        "alice",
        "bob",
        "charlie",
        "demo",
        "example",
        "faketester",
        "fixture",
        "me",
        "name",
        "placeholder",
        "test",
        "tester",
        "user",
        "username",
        "yourname",
    }
)

DOC_LINK_ROOT_PREFIXES = (
    ".github/",
    "assets/",
    "browser-runtime/",
    "docs/",
    "scripts/",
    "skills/",
    "spec/",
    "src-tauri/",
    "src/",
    "tests/",
    "vendor/",
)

GENERATOR_SCRIPTS: tuple[str, ...] = (
    "scripts/gen_specs.py",
    "scripts/gen_ipc_bindings.py",
    "scripts/gen_i18n_types.py",
)

SOURCE_SCAN_ROOTS: tuple[str, ...] = ("src", "src-tauri/src", "scripts")
SOURCE_SCAN_EXTS: frozenset[str] = frozenset(
    {".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".ps1", ".sh"}
)
SKIP_DIR_NAMES: frozenset[str] = frozenset(
    {".git", ".local", "node_modules", "target", "__pycache__", "dist"}
)

SILENT_CATCH_BODY_RE = re.compile(
    r"^(?:"
    r"(?:\(\s*(?:[A-Za-z_$][\w$]*(?:\s*:\s*[^,)]+)?)?\s*\)|[A-Za-z_$][\w$]*)\s*=>\s*"
    r"(?:null|undefined|void\s+0|\{\s*(?:return(?:\s+(?:null|undefined|void\s+0))?\s*;?\s*)?\})"
    r"|"
    r"function\s*\(\s*(?:[A-Za-z_$][\w$]*(?:\s*:\s*[^,)]+)?)?\s*\)\s*"
    r"\{\s*(?:return(?:\s+(?:null|undefined|void\s+0))?\s*;?\s*)?\}"
    r")$"
)

# Runtime / ignored / build output paths that are legitimately documented in prose
# but do not exist as tracked source files on a clean checkout.
IGNORED_DOC_PATH_PREFIXES = (
    ".local/",
    "browser-runtime/Browser.app",
    "browser-runtime/LinuxBrowser",
    "browser-runtime/WindowsBrowser",
    "dist/",
    "node_modules/",
    "src-tauri/target/",
)


def run_git(args: list[str]) -> bytes:
    proc = subprocess.run(
        ["git", *args],
        cwd=ROOT,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        err = proc.stderr.decode("utf-8", errors="replace").strip()
        raise RuntimeError(f"git {' '.join(args)} failed (rc={proc.returncode}): {err}")
    return proc.stdout


def git_tracked_files() -> list[str]:
    raw = run_git(["ls-files", "-z"])
    return [entry.decode("utf-8") for entry in raw.split(b"\x00") if entry]


def collect_live_source_files(tracked: list[str]) -> list[str]:
    """Return sorted repo-relative live files on disk (tracked existing union untracked sources)."""
    seen: set[str] = set()
    for rel in tracked:
        if (ROOT / rel).is_file():
            seen.add(rel)
    for root_rel in SOURCE_SCAN_ROOTS:
        base = ROOT / root_rel
        if not base.is_dir():
            continue
        for path in base.rglob("*"):
            if any(part in SKIP_DIR_NAMES for part in path.parts):
                continue
            if path.is_file() and path.suffix.lower() in SOURCE_SCAN_EXTS:
                seen.add(path.relative_to(ROOT).as_posix())
    return sorted(seen)


def collect_extra_repo_text_files() -> list[str]:
    """Discover newly created repo guardrail/spec/skill/formal files even before git add."""
    found: list[str] = []
    for rel in (
        "feature-map.json",
        "scripts/ci_guard.py",
        "scripts/gen_specs.py",
        "scripts/gen_ipc_bindings.py",
        "scripts/gen_i18n_types.py",
        "docs/archive/HANDOFF_v0.1_v0.4.19.md",
    ):
        if (ROOT / rel).is_file():
            found.append(rel)
    spec_dir = ROOT / "spec"
    if spec_dir.is_dir():
        for path in sorted(spec_dir.glob("*.json")):
            if path.is_file():
                found.append(path.relative_to(ROOT).as_posix())
    skills_dir = ROOT / "skills"
    if skills_dir.is_dir():
        for path in sorted(skills_dir.rglob("SKILL.md")):
            if any(part in SKIP_DIR_NAMES for part in path.parts):
                continue
            if path.is_file():
                found.append(path.relative_to(ROOT).as_posix())
    formal_dir = ROOT / "docs/formal"
    if formal_dir.is_dir():
        for path in sorted(formal_dir.iterdir()):
            if path.is_file() and path.suffix.lower() in (".tla", ".cfg", ".md"):
                found.append(path.relative_to(ROOT).as_posix())
    return found


def find_silent_invoke_catches(cleaned: str) -> list[int]:
    """Find line numbers of `invokeCommand(...).catch(() => null | undefined | {})` in comment-stripped TS/JS."""
    hits: list[int] = []
    n = len(cleaned)
    i = 0

    def skip_string(pos: int) -> int:
        quote = cleaned[pos]
        pos += 1
        while pos < n:
            ch = cleaned[pos]
            if ch == "\\" and pos + 1 < n:
                pos += 2
                continue
            if ch == quote:
                return pos + 1
            pos += 1
        return pos

    def skip_balanced(pos: int, open_ch: str, close_ch: str, ignore_arrow: bool = False) -> int:
        depth = 0
        while pos < n:
            ch = cleaned[pos]
            if ch in ('"', "'", "`"):
                pos = skip_string(pos)
                continue
            if ignore_arrow and ch == "=" and pos + 1 < n and cleaned[pos + 1] == ">":
                pos += 2
                continue
            if ch == open_ch:
                depth += 1
            elif ch == close_ch:
                depth -= 1
                if depth == 0:
                    return pos
            pos += 1
        return -1

    while i < n:
        ch = cleaned[i]
        if ch in ('"', "'", "`"):
            i = skip_string(i)
            continue
        if cleaned.startswith("invokeCommand", i):
            prev_ch = cleaned[i - 1] if i > 0 else ""
            next_idx = i + len("invokeCommand")
            next_ch = cleaned[next_idx] if next_idx < n else ""
            is_word = not (prev_ch.isalnum() or prev_ch in ("_", "$")) and not (
                next_ch.isalnum() or next_ch in ("_", "$")
            )
            if is_word:
                pos = next_idx
                while pos < n and cleaned[pos].isspace():
                    pos += 1
                if pos < n and cleaned[pos] == "<":
                    gt = skip_balanced(pos, "<", ">", ignore_arrow=True)
                    if gt != -1:
                        pos = gt + 1
                        while pos < n and cleaned[pos].isspace():
                            pos += 1
                if pos < n and cleaned[pos] == "(":
                    call_end = skip_balanced(pos, "(", ")")
                    if call_end != -1:
                        after = call_end + 1
                        while after < n and cleaned[after].isspace():
                            after += 1
                        m_catch = re.match(r"\.\s*catch\s*\(", cleaned[after:])
                        if m_catch:
                            catch_open = after + m_catch.end() - 1
                            catch_close = skip_balanced(catch_open, "(", ")")
                            if catch_close != -1:
                                inner = cleaned[catch_open + 1 : catch_close].strip()
                                if inner.endswith(","):
                                    inner = inner[:-1].strip()
                                if SILENT_CATCH_BODY_RE.match(inner):
                                    hits.append(cleaned.count("\n", 0, i) + 1)
                i = next_idx
                continue
        i += 1
    return hits


def is_binary_path(rel_path: str) -> bool:
    return Path(rel_path).suffix.lower() in BINARY_EXTENSIONS


def is_test_source_path(rel_path: str) -> bool:
    p = rel_path.replace("\\", "/")
    name = Path(p).name
    if p.startswith(("tests/", "scripts/e2e/")):
        return True
    if name.startswith("test-") or name.endswith(
        (".test.ts", ".test.tsx", "_tests.rs", "tests.rs", "-checks.mjs")
    ):
        return True
    if name in {"quota-native-chain-fixture.py", "ci_guard.py"}:
        return True
    return False


def strip_rust_comments_and_cfg_test(src: str) -> str:
    """Strip Rust // and /* */ comments and #[cfg(test)] blocks while preserving line numbers."""
    # First mask comments while keeping newlines so line numbers stay accurate.
    out: list[str] = []
    i = 0
    n = len(src)
    in_line_comment = False
    block_depth = 0
    in_string = False
    raw_hashes: int | None = None

    while i < n:
        ch = src[i]
        nxt = src[i + 1] if i + 1 < n else ""

        if in_line_comment:
            if ch == "\n":
                in_line_comment = False
                out.append("\n")
            else:
                out.append(" ")
            i += 1
            continue

        if block_depth > 0:
            if ch == "/" and nxt == "*":
                block_depth += 1
                out.append("  ")
                i += 2
            elif ch == "*" and nxt == "/":
                block_depth -= 1
                out.append("  ")
                i += 2
            elif ch == "\n":
                out.append("\n")
                i += 1
            else:
                out.append(" ")
                i += 1
            continue

        if raw_hashes is not None:
            out.append(ch)
            if ch == '"':
                matched = 0
                while matched < raw_hashes and i + 1 + matched < n and src[i + 1 + matched] == "#":
                    matched += 1
                if matched == raw_hashes:
                    out.append("#" * raw_hashes)
                    i += 1 + raw_hashes
                    raw_hashes = None
                    continue
            i += 1
            continue

        if in_string:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(src[i + 1])
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue

        # Raw string detection: r"...", r#"..."#, br#"..."#, cr#"..."#
        prev = src[i - 1] if i > 0 else ""
        if not (prev.isalnum() or prev == "_") and (
            ch == "r" or (ch in ("b", "c") and nxt == "r")
        ):
            p = i + 1 if ch == "r" else i + 2
            hashes = 0
            while p < n and src[p] == "#":
                hashes += 1
                p += 1
            if p < n and src[p] == '"':
                out.append(src[i : p + 1])
                i = p + 1
                raw_hashes = hashes
                continue

        if ch == '"':
            in_string = True
            out.append(ch)
            i += 1
            continue

        if ch == "/" and nxt == "/":
            in_line_comment = True
            out.append("  ")
            i += 2
            continue

        if ch == "/" and nxt == "*":
            block_depth = 1
            out.append("  ")
            i += 2
            continue

        out.append(ch)
        i += 1

    cleaned = "".join(out)

    # Mask `#[cfg(test)]` modules/items (brace-delimited or semicolon-terminated).
    result = list(cleaned)
    for m in re.finditer(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]", cleaned):
        pos = m.end()
        # Skip whitespace and stacked attributes
        while pos < n:
            ws = re.match(r"\s+", cleaned[pos:])
            if ws:
                pos += ws.end()
                continue
            if cleaned.startswith("#[", pos):
                depth_sq = 0
                while pos < n:
                    if cleaned[pos] == "[":
                        depth_sq += 1
                    elif cleaned[pos] == "]":
                        depth_sq -= 1
                        if depth_sq == 0:
                            pos += 1
                            break
                    pos += 1
                continue
            break

        # Find either `{ ... }` or `;` terminating the gated item.
        brace_idx = -1
        semi_idx = -1
        scan = pos
        while scan < n:
            c = cleaned[scan]
            if c == "{":
                brace_idx = scan
                break
            if c == ";":
                semi_idx = scan
                break
            scan += 1

        end_idx = -1
        if brace_idx != -1:
            depth = 0
            scan = brace_idx
            while scan < n:
                if cleaned[scan] == "{":
                    depth += 1
                elif cleaned[scan] == "}":
                    depth -= 1
                    if depth == 0:
                        end_idx = scan + 1
                        break
                scan += 1
        elif semi_idx != -1:
            end_idx = semi_idx + 1

        if end_idx != -1:
            for k in range(m.start(), end_idx):
                if result[k] != "\n":
                    result[k] = " "

    return "".join(result)


def strip_c_style_comments(src: str) -> str:
    """Strip // and /* */ comments in JS/TS while preserving line numbers."""
    out: list[str] = []
    i = 0
    n = len(src)
    in_line = False
    in_block = False
    quote: str | None = None
    while i < n:
        ch = src[i]
        nxt = src[i + 1] if i + 1 < n else ""
        if in_line:
            if ch == "\n":
                in_line = False
                out.append("\n")
            else:
                out.append(" ")
            i += 1
            continue
        if in_block:
            if ch == "*" and nxt == "/":
                in_block = False
                out.append("  ")
                i += 2
            elif ch == "\n":
                out.append("\n")
                i += 1
            else:
                out.append(" ")
                i += 1
            continue
        if quote is not None:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(src[i + 1])
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if ch in ('"', "'", "`"):
            quote = ch
            out.append(ch)
            i += 1
            continue
        if ch == "/" and nxt == "/":
            in_line = True
            out.append("  ")
            i += 2
            continue
        if ch == "/" and nxt == "*":
            in_block = True
            out.append("  ")
            i += 2
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def check_encoding_and_eol(tracked: list[str], eol_mode: str) -> list[str]:
    errors: list[str] = []

    # Check staged forbidden files
    staged_raw = run_git(["diff", "--cached", "--name-only", "-z"])
    staged = [entry.decode("utf-8") for entry in staged_raw.split(b"\x00") if entry]
    for s in staged:
        if s == "AGENTS.md" or s.startswith(".local/"):
            errors.append(f"[staging] Forbidden file staged for commit: {s}")

    # Check Git index EOL for all tracked text files
    eol_lines = run_git(["ls-files", "--eol"]).decode("utf-8", errors="replace").splitlines()
    for line in eol_lines:
        parts = line.split("\t", 1)
        if len(parts) != 2:
            continue
        meta, path = parts
        if is_binary_path(path):
            continue
        if meta.startswith("i/crlf "):
            errors.append(f"[eol-index] Git index contains CRLF: {path}")

    # Also scan untracked guardrail/spec/skill files before git add without mutating `tracked`
    candidates = list(tracked)
    tracked_set = set(tracked)
    for rel in collect_extra_repo_text_files():
        if rel not in tracked_set:
            candidates.append(rel)
            tracked_set.add(rel)

    # Check disk bytes for BOM & CRLF
    disk_crlf_files: list[str] = []
    for rel in candidates:
        if is_binary_path(rel):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        data = full.read_bytes()
        has_bom = data.startswith(b"\xef\xbb\xbf")
        if rel in UTF8_BOM_ALLOWLIST:
            if not has_bom:
                errors.append(
                    f"[bom] Required UTF-8 BOM missing on PS 5.1 script: {rel}"
                )
        elif has_bom:
            errors.append(
                f"[bom] Unexpected UTF-8 BOM (not in strict allowlist): {rel}"
            )

        if b"\r\n" in data:
            disk_crlf_files.append(rel)

    if eol_mode == "strict" and disk_crlf_files:
        preview = ", ".join(disk_crlf_files[:10])
        suffix = f" ... (+{len(disk_crlf_files) - 10} more)" if len(disk_crlf_files) > 10 else ""
        errors.append(
            f"[eol-disk] {len(disk_crlf_files)} tracked text file(s) contain CRLF on disk: {preview}{suffix}"
        )

    return errors


def check_version_parity() -> list[str]:
    errors: list[str] = []
    versions: dict[str, str] = {}

    # 1. package.json
    pkg = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    versions["package.json"] = str(pkg.get("version", ""))

    # 2. src-tauri/Cargo.toml ([package] version)
    cargo_toml = (ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8")
    in_pkg = False
    cargo_ver = ""
    for line in cargo_toml.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_pkg = stripped == "[package]"
            continue
        if in_pkg:
            m = re.match(r'^version\s*=\s*"(\d+\.\d+\.\d+)"', stripped)
            if m:
                cargo_ver = m.group(1)
                break
    versions["src-tauri/Cargo.toml"] = cargo_ver

    # 3. src-tauri/tauri.conf.json
    tauri_conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    versions["src-tauri/tauri.conf.json"] = str(tauri_conf.get("version", ""))

    # 4. src-tauri/Cargo.lock (strictly [[package]] name = "claude-local")
    cargo_lock = (ROOT / "src-tauri/Cargo.lock").read_text(encoding="utf-8")
    m_lock = re.search(
        r'\[\[package\]\]\s*\nname\s*=\s*"claude-local"\s*\nversion\s*=\s*"(\d+\.\d+\.\d+)"',
        cargo_lock,
    )
    versions["src-tauri/Cargo.lock(claude-local)"] = m_lock.group(1) if m_lock else ""

    # 5. docs/RELEASE_POLICY.md
    policy = (ROOT / "docs/RELEASE_POLICY.md").read_text(encoding="utf-8")
    m_pol = re.search(r"当前最新发行标签为\s*`v(\d+\.\d+\.\d+)`", policy)
    versions["docs/RELEASE_POLICY.md"] = m_pol.group(1) if m_pol else ""

    # 6. .github/ISSUE_TEMPLATE/bug_report.yml
    bug_yml = (ROOT / ".github/ISSUE_TEMPLATE/bug_report.yml").read_text(encoding="utf-8")
    m_bug = re.search(r'^\s*-\s*"(\d+\.\d+\.\d+)\s*\(', bug_yml, flags=re.MULTILINE)
    versions[".github/ISSUE_TEMPLATE/bug_report.yml"] = m_bug.group(1) if m_bug else ""

    unique = set(versions.values())
    if "" in unique or len(unique) != 1:
        detail = "; ".join(f"{k}={v or '<MISSING>'}" for k, v in versions.items())
        errors.append(f"[version] 6-file version mismatch: {detail}")

    return errors


def check_generators() -> list[str]:
    """Verify zero drift across all 3 spec/IPC/i18n codegen pipelines."""
    errors: list[str] = []
    env = os.environ.copy()
    env["PYTHONUTF8"] = "1"
    for rel in GENERATOR_SCRIPTS:
        script_path = ROOT / rel
        if not script_path.is_file():
            errors.append(f"[gen-drift] Missing generator script: {rel}")
            continue
        proc = subprocess.run(
            [sys.executable, str(script_path), "--check"],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        if proc.returncode != 0:
            combined = "\n".join(
                part.strip() for part in (proc.stdout, proc.stderr) if part and part.strip()
            )
            preview = " | ".join(line.strip() for line in combined.splitlines()[:4])
            errors.append(
                f"[gen-drift] `{rel} --check` failed (rc={proc.returncode}): {preview or '<no output>'}"
            )
    return errors


def check_arch_invariants(tracked: list[str]) -> list[str]:
    errors: list[str] = []
    live_sources = collect_live_source_files(tracked)

    # 3a. Banned cancelled / upstream features in production source
    banned_prod_re = re.compile(
        r"\bCLPACK01\b|\.bagapack\b|\bTaskHandoff\b|\btauri_plugin_updater\b|\btauri_plugin_process\b"
    )
    for rel in live_sources:
        if is_test_source_path(rel):
            continue
        if not (
            rel.startswith(("src/", "src-tauri/src/", "scripts/"))
            and rel.endswith((".rs", ".ts", ".tsx", ".py", ".ps1", ".sh", ".mjs", ".js"))
        ):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        raw = full.read_text(encoding="utf-8-sig", errors="replace")
        if rel.endswith(".rs"):
            cleaned = strip_rust_comments_and_cfg_test(raw)
        elif rel.endswith((".ts", ".tsx", ".js", ".mjs")):
            cleaned = strip_c_style_comments(raw)
        else:
            cleaned = "\n".join(
                "" if line.lstrip().startswith("#") else line for line in raw.splitlines()
            )
        for idx, line in enumerate(cleaned.splitlines(), start=1):
            m = banned_prod_re.search(line)
            if m:
                errors.append(
                    f"[arch-banned] Forbidden symbol `{m.group(0)}` in production source {rel}:{idx}"
                )

    # 3b. Zero PROCESS_VM_READ / ReadProcessMemory in any production Rust source
    vm_read_re = re.compile(r"\b(?:PROCESS_VM_READ|ReadProcessMemory)\b")
    for rel in live_sources:
        if is_test_source_path(rel) or not (rel.startswith("src-tauri/src/") and rel.endswith(".rs")):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        raw = full.read_text(encoding="utf-8", errors="replace")
        cleaned = strip_rust_comments_and_cfg_test(raw)
        for idx, line in enumerate(cleaned.splitlines(), start=1):
            m = vm_read_re.search(line)
            if m:
                errors.append(
                    f"[arch-vm-read] Forbidden `{m.group(0)}` in production Rust {rel}:{idx}"
                )

    # 3c. Zero injection of CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC or CLAUDE_LOCAL_RELAY_*
    rust_inject_re = re.compile(
        r"""(?:\.env\s*\(\s*"(?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)"|"""
        r"""\(\s*"(?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)"\s*,|"""
        r"""\.insert\s*\([^;\n]*"(?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)")"""
    )
    ts_inject_re = re.compile(
        r"""(?:["']?CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC["']?\s*:\s*["']?1|"""
        r"""["']?CLAUDE_LOCAL_RELAY_[A-Z0-9_]*["']?\s*:)"""
    )
    ps_inject_re = re.compile(
        r"""(?:\$(?:env|envMap|psi\.Environment|childEnv)\b[^\n=]*['"](?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)['"]\s*=|"""
        r"""\$env:(?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)\s*=)""",
        flags=re.IGNORECASE,
    )
    py_inject_re = re.compile(
        r"""os\.environ\s*\[\s*['"](?:CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC|CLAUDE_LOCAL_RELAY_[A-Z0-9_]*)['"]\s*\]\s*="""
    )

    for rel in live_sources:
        if is_test_source_path(rel):
            continue
        if not rel.startswith(("src/", "src-tauri/src/", "scripts/")):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        if rel.endswith(".rs"):
            cleaned = strip_rust_comments_and_cfg_test(full.read_text(encoding="utf-8", errors="replace"))
            pat = rust_inject_re
        elif rel.endswith((".ts", ".tsx", ".js", ".mjs")):
            cleaned = strip_c_style_comments(full.read_text(encoding="utf-8", errors="replace"))
            pat = ts_inject_re
        elif rel.endswith(".ps1"):
            lines = full.read_text(encoding="utf-8-sig", errors="replace").splitlines()
            cleaned = "\n".join("" if l.lstrip().startswith("#") else l for l in lines)
            pat = ps_inject_re
        elif rel.endswith(".py"):
            lines = full.read_text(encoding="utf-8", errors="replace").splitlines()
            cleaned = "\n".join("" if l.lstrip().startswith("#") else l for l in lines)
            pat = py_inject_re
        else:
            continue

        for idx, line in enumerate(cleaned.splitlines(), start=1):
            if pat.search(line):
                errors.append(
                    f"[arch-env-inject] Forbidden env injection in {rel}:{idx}: {line.strip()[:120]}"
                )

    # 3d. Browser Chromium 148 & MV3 hard invariants
    config_rs_path = ROOT / "src-tauri/src/browser/config.rs"
    if config_rs_path.is_file():
        cfg_clean = strip_rust_comments_and_cfg_test(config_rs_path.read_text(encoding="utf-8"))
        for idx, line in enumerate(cfg_clean.splitlines(), start=1):
            if "HappyEyeballsV3" in line:
                errors.append(
                    f"[arch-browser] HappyEyeballsV3 must never be disabled in src-tauri/src/browser/config.rs:{idx}"
                )
            if "--test-type" in line:
                errors.append(
                    f"[arch-browser] --test-type must never appear in src-tauri/src/browser/config.rs:{idx}"
                )
            if "ech_enabled" in line and "false" in line:
                errors.append(
                    f"[arch-browser] ssl.ech_enabled must never be set false in src-tauri/src/browser/config.rs:{idx}"
                )

    # Also ensure no browser/**/*.rs file sets ssl.ech_enabled = false
    ech_set_false_re = re.compile(r'ech_enabled["\']\s*\]\s*=\s*json!\s*\(\s*false\s*\)|"ech_enabled"\s*:\s*false')
    for rel in live_sources:
        if not rel.startswith("src-tauri/src/browser/") or not rel.endswith(".rs") or is_test_source_path(rel):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        cleaned = strip_rust_comments_and_cfg_test(full.read_text(encoding="utf-8", errors="replace"))
        for idx, line in enumerate(cleaned.splitlines(), start=1):
            if ech_set_false_re.search(line):
                errors.append(f"[arch-browser] ssl.ech_enabled=false forbidden in {rel}:{idx}")

    profile_rs_path = ROOT / "src-tauri/src/browser/profile.rs"
    if profile_rs_path.is_file():
        prof_clean = strip_rust_comments_and_cfg_test(profile_rs_path.read_text(encoding="utf-8"))
        m_cache = re.search(r"pub\s+const\s+CACHE\s*:\s*&\[&str\]\s*=\s*&\[(.*?)\];", prof_clean, flags=re.DOTALL)
        if not m_cache:
            errors.append("[arch-browser] Could not locate `pub const CACHE` in src-tauri/src/browser/profile.rs")
        elif "ScriptCache" in m_cache.group(1):
            errors.append(
                "[arch-browser] `Default/Service Worker/ScriptCache` must never be in profile.rs::CACHE"
            )

    mv3_manifest_path = ROOT / "browser-runtime/quota-bridge/manifest.json"
    if mv3_manifest_path.is_file():
        mv3_manifest = json.loads(mv3_manifest_path.read_text(encoding="utf-8"))
        for idx, cs in enumerate(mv3_manifest.get("content_scripts", [])):
            if cs.get("run_at") == "document_idle":
                errors.append(
                    f"[arch-mv3] browser-runtime/quota-bridge/manifest.json content_scripts[{idx}].run_at must not be document_idle"
                )

    mv3_content_path = ROOT / "browser-runtime/quota-bridge/content.js"
    if mv3_content_path.is_file():
        mv3_clean = strip_c_style_comments(mv3_content_path.read_text(encoding="utf-8"))
        for idx, line in enumerate(mv3_clean.splitlines(), start=1):
            if "/cdn-cgi/challenge-platform/" in line:
                errors.append(
                    f"[arch-mv3] Passive /cdn-cgi/challenge-platform/ selector forbidden in browser-runtime/quota-bridge/content.js:{idx}"
                )

    # 3e. Anchored workstation privacy path check (exclude docs/archive/)
    privacy_targets = sorted(set(live_sources) | set(collect_extra_repo_text_files()))
    user_path_re = re.compile(r"[A-Za-z]:[/\\]Users[/\\]([A-Za-z0-9._-]+)", flags=re.IGNORECASE)
    for rel in privacy_targets:
        if is_binary_path(rel) or rel.startswith("docs/archive/") or rel == "scripts/ci_guard.py":
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        text = full.read_text(encoding="utf-8-sig", errors="replace")
        for idx, line in enumerate(text.splitlines(), start=1):
            for m in user_path_re.finditer(line):
                uname = m.group(1).lower()
                if uname not in SYNTHETIC_USERNAMES:
                    errors.append(
                        f"[privacy] Non-placeholder Windows user path `{m.group(0)}` in {rel}:{idx}"
                    )

    # 3f. Forbid bare `.transaction()` in SQLite vault modules (must use TransactionBehavior::Immediate / write_tx())
    bare_tx_re = re.compile(r"\.\s*transaction\s*\(")
    for rel in (
        "src-tauri/src/identities/database.rs",
        "src-tauri/src/identities/browser_link.rs",
    ):
        full = ROOT / rel
        if not full.is_file():
            continue
        cleaned = strip_rust_comments_and_cfg_test(full.read_text(encoding="utf-8", errors="replace"))
        for idx, line in enumerate(cleaned.splitlines(), start=1):
            if bare_tx_re.search(line):
                errors.append(
                    f"[arch-db-tx] Bare `.transaction()` forbidden in {rel}:{idx}; use `write_tx()` / `TransactionBehavior::Immediate`"
                )

    # 3g. Frontend single-IPC-gateway boundary: only src/ipc/client.ts may import @tauri-apps/api/*
    tauri_api_import_re = re.compile(
        r"""(?:\bfrom\s*|\bimport\s*\(\s*|\brequire\s*\(\s*|(?<![\w.$])import\s+)['"]@tauri-apps/api(?:/[^'"]*)?['"]"""
    )
    for rel in live_sources:
        if (
            not rel.startswith("src/")
            or not rel.endswith((".ts", ".tsx", ".js", ".mjs"))
            or rel.endswith(".d.ts")
            or is_test_source_path(rel)
            or rel == "src/ipc/client.ts"
        ):
            continue
        full = ROOT / rel
        if not full.is_file():
            continue
        cleaned = strip_c_style_comments(full.read_text(encoding="utf-8", errors="replace"))
        for m in tauri_api_import_re.finditer(cleaned):
            line_no = cleaned.count("\n", 0, m.start()) + 1
            errors.append(
                f"[arch-ipc-boundary] Direct `@tauri-apps/api/*` import forbidden in {rel}:{line_no}; route through `src/ipc/client.ts`"
            )

        # 3h. Forbid direct silent `.catch(() => null | undefined | {})` on `invokeCommand(...)`
        for line_no in find_silent_invoke_catches(cleaned):
            errors.append(
                f"[arch-ipc-swallow] Silent `.catch(...)` directly on `invokeCommand(...)` forbidden in {rel}:{line_no}; use explicit `safeIgnoreIpc(...)`"
            )

    return errors


def extract_doc_repo_paths(doc_rel: str, text: str) -> list[tuple[int, str]]:
    """Extract repository-relative file/dir paths from Markdown links, backticks, and CLAUDE directory maps."""
    found: list[tuple[int, str]] = []
    doc_dir = Path(doc_rel).parent

    def normalize_candidate(raw: str) -> str | None:
        # Strip surrounding punctuation only; never strip leading `.` (preserves `.github/`, `.local/`).
        p = raw.strip().lstrip("`\"'([<,;:")
        p = p.rstrip("`\"')]>,;:.")
        if not p or "://" in p or p.startswith(("mailto:", "#", "~/", "%", "$")):
            return None
        p = p.split("#", 1)[0].split("?", 1)[0]
        if not p or any(ch in p for ch in ("*", "{", "}", "<", ">", " ", "\\")):
            return None
        if any(p.startswith(ign) for ign in IGNORED_DOC_PATH_PREFIXES):
            return None
        return p

    # 1. Markdown links: [text](target)
    md_link_re = re.compile(r"\[[^\]]+\]\(([^)]+)\)")
    # 2. Backticked explicit repo paths starting with known root prefixes
    bt_path_re = re.compile(
        r"`((?:\.github|assets|browser-runtime|docs|scripts|skills|spec|src-tauri|src|tests|vendor)/[A-Za-z0-9_.\-/]+)`"
    )
    # 3. CLAUDE.md `<directory>` map lines: `dir/a.ts / b.ts / c.tsx - ...`
    in_directory_block = False
    for idx, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped == "<directory>":
            in_directory_block = True
            continue
        if stripped == "</directory>":
            in_directory_block = False
            continue

        for m in md_link_re.finditer(line):
            cand = normalize_candidate(m.group(1))
            if not cand:
                continue
            resolved = (doc_dir / cand).as_posix() if not cand.startswith(DOC_LINK_ROOT_PREFIXES) and cand not in ("HANDOFF.md", "CLAUDE.md", "AGENTS.md", "LICENSE", "NOTICE.md", "README.md", "README_EN.md", "package.json") else cand
            # Normalize `../` segments
            resolved = Path(resolved).as_posix()
            if resolved.startswith("../"):
                resolved = str((ROOT / doc_dir / cand).resolve().relative_to(ROOT)).replace("\\", "/")
            found.append((idx, resolved))

        # Avoid double-counting backticked paths already inside markdown link labels `[`path`](path)`
        line_without_md_links = md_link_re.sub(" ", line)
        for m in bt_path_re.finditer(line_without_md_links):
            cand = normalize_candidate(m.group(1))
            if cand:
                found.append((idx, cand))

        if in_directory_block and " - " in stripped:
            lhs = stripped.split(" - ", 1)[0].strip()
            parts = [p.strip() for p in lhs.split(" / ") if p.strip()]
            current_dir: Path | None = None
            for part in parts:
                cand = normalize_candidate(part)
                if not cand:
                    continue
                if "/" in cand:
                    found.append((idx, cand))
                    current_dir = Path(cand).parent
                elif current_dir is not None and "." in cand:
                    found.append((idx, (current_dir / cand).as_posix()))
                elif cand.endswith((".md", ".json")):
                    found.append((idx, cand))

    return found


def parse_main_rs_registered_commands() -> list[str]:
    """Extract ordered command names registered in src-tauri/src/main.rs generate_handler![...]."""
    main_rs = ROOT / "src-tauri/src/main.rs"
    if not main_rs.is_file():
        return []
    src = main_rs.read_text(encoding="utf-8", errors="replace")
    m = re.search(r"generate_handler!\s*\[([\s\S]*?)\]", src)
    if not m:
        return []
    commands: list[str] = []
    for raw in m.group(1).split(","):
        cleaned = re.sub(r"//[^\n]*", "", raw).strip()
        if cleaned:
            commands.append(cleaned.split("::")[-1])
    return commands


def check_feature_map() -> list[str]:
    """Verify feature-map.json covers 100% of main.rs #[tauri::command] entries with valid paths."""
    errors: list[str] = []
    fm_path = ROOT / "feature-map.json"
    if not fm_path.is_file():
        return ["[feature-map] Missing root feature-map.json"]

    try:
        data = json.loads(fm_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"[feature-map] Failed to parse feature-map.json: {exc}"]

    features = data.get("features")
    if not isinstance(features, list) or not features:
        return ["[feature-map] `features` must be a non-empty list"]

    registered = parse_main_rs_registered_commands()
    if not registered:
        return ["[feature-map] Could not locate generate_handler![...] in src-tauri/src/main.rs"]
    registered_set = set(registered)

    seen_ids: set[str] = set()
    seen_commands: dict[str, str] = {}
    seen_routes: set[str] = set()
    legacy_node_ok = False

    for idx, feat in enumerate(features):
        if not isinstance(feat, dict):
            errors.append(f"[feature-map] features[{idx}] must be an object")
            continue
        fid = feat.get("id")
        if not isinstance(fid, str) or not fid.strip():
            errors.append(f"[feature-map] features[{idx}] missing non-empty `id`")
            continue
        if fid in seen_ids:
            errors.append(f"[feature-map] Duplicate feature id `{fid}`")
        seen_ids.add(fid)

        for req_key in ("uiRoute", "ownerFiles", "ipcCommands", "specRefs", "invariants", "verifyCmds"):
            if req_key not in feat:
                errors.append(f"[feature-map] Feature `{fid}` missing required key `{req_key}`")

        route = feat.get("uiRoute")
        if isinstance(route, str) and route:
            seen_routes.add(route)
        if fid == "FM-LEGACY-COMPAT" and feat.get("deprecated") is True:
            legacy_node_ok = True

        for field_name in ("ownerFiles", "specRefs"):
            entries = feat.get(field_name)
            if not isinstance(entries, list):
                errors.append(f"[feature-map] Feature `{fid}`.`{field_name}` must be a list")
                continue
            for rel in entries:
                if not isinstance(rel, str) or not rel.strip():
                    errors.append(f"[feature-map] Feature `{fid}`.`{field_name}` contains invalid entry")
                    continue
                if not (ROOT / rel.rstrip("/")).exists():
                    errors.append(f"[feature-map] Missing `{field_name}` path `{rel}` in feature `{fid}`")

        cmds = feat.get("ipcCommands")
        if not isinstance(cmds, list):
            errors.append(f"[feature-map] Feature `{fid}`.`ipcCommands` must be a list")
            continue
        for cmd in cmds:
            if not isinstance(cmd, str) or not cmd.strip():
                errors.append(f"[feature-map] Feature `{fid}`.`ipcCommands` contains invalid command")
                continue
            if cmd in seen_commands:
                errors.append(
                    f"[feature-map] Duplicate command `{cmd}` mapped in both `{seen_commands[cmd]}` and `{fid}`"
                )
            else:
                seen_commands[cmd] = fid
            if cmd not in registered_set:
                errors.append(
                    f"[feature-map] Ghost command `{cmd}` in feature `{fid}` is not registered in src-tauri/src/main.rs"
                )

    missing_cmds = [cmd for cmd in registered if cmd not in seen_commands]
    for cmd in missing_cmds:
        errors.append(f"[feature-map] Unmapped main.rs command `{cmd}` missing from feature-map.json")

    expected_routes = {
        "quick",
        "browser",
        "system",
        "vps",
        "risk",
        "cleaner",
        "usage",
        "logs",
        "help",
        "settings",
        "monitor",
    }
    missing_routes = sorted(expected_routes - seen_routes)
    if missing_routes:
        errors.append(
            f"[feature-map] Missing UI/HUD route domain(s): {', '.join(missing_routes)}"
        )

    if not legacy_node_ok:
        errors.append(
            "[feature-map] Required `FM-LEGACY-COMPAT` node with `deprecated: true` is missing"
        )

    declared_count = data.get("commandCount")
    if isinstance(declared_count, int) and declared_count != len(registered):
        errors.append(
            f"[feature-map] `commandCount` ({declared_count}) does not match main.rs ({len(registered)})"
        )

    return errors


def check_prose_rot_and_budget() -> list[str]:
    errors: list[str] = []

    # 4a. HANDOFF.md size budget
    handoff_path = ROOT / "HANDOFF.md"
    if not handoff_path.is_file():
        errors.append("[prose] Missing HANDOFF.md")
        return errors

    handoff_bytes = handoff_path.stat().st_size
    if handoff_bytes > HANDOFF_MAX_BYTES:
        errors.append(
            f"[prose-budget] HANDOFF.md is {handoff_bytes} bytes (> {HANDOFF_MAX_BYTES} bytes limit)"
        )

    handoff_text = handoff_path.read_text(encoding="utf-8")

    # 4b. Verify HANDOFF.md no longer has the inverted s13 prose redline
    if re.search(
        r"ACCOUNT_KEYS[^\n]*严禁包含[^\n]*(?:cachedGrowthBookFeatures|metricsStatusCacheByPrincipal|groveConfigCache)",
        handoff_text,
    ):
        errors.append(
            "[prose-rot] HANDOFF.md still contains inverted s13 prose claiming ACCOUNT_KEYS forbids cachedGrowthBookFeatures/metricsStatusCacheByPrincipal/groveConfigCache"
        )

    # 4c. Verify CLAUDE.md has no ghost task-handoff.tsx reference
    claude_md_text = (ROOT / "CLAUDE.md").read_text(encoding="utf-8")
    if "task-handoff.tsx" in claude_md_text:
        errors.append("[prose-rot] CLAUDE.md still references deleted `task-handoff.tsx`")

    # 4d. Verify scripts/CLAUDE.md has no stale 180x286 or active CLAUDE_LOCAL_RELAY_ACTIVE=1 export
    scripts_claude_text = (ROOT / "scripts/CLAUDE.md").read_text(encoding="utf-8")
    if re.search(r"180[×x]286", scripts_claude_text):
        errors.append("[prose-rot] scripts/CLAUDE.md still contains legacy `180×286` card dimension")
    if "CLAUDE_LOCAL_RELAY_ACTIVE=1" in scripts_claude_text:
        errors.append(
            "[prose-rot] scripts/CLAUDE.md still documents removed active `CLAUDE_LOCAL_RELAY_ACTIVE=1` env export"
        )
    if "`CLAUDE_LOCAL_RELAY_ACTIVE`/`CLAUDE_LOCAL_RELAY_THRESHOLD` env export" in scripts_claude_text:
        errors.append(
            "[prose-rot] scripts/CLAUDE.md still documents removed `CLAUDE_LOCAL_RELAY_*` env export in claude-relay.ps1"
        )

    # 4e. Relative path link existence audit on HANDOFF.md, CLAUDE.md, scripts/CLAUDE.md
    for doc_rel in ("HANDOFF.md", "CLAUDE.md", "scripts/CLAUDE.md"):
        doc_path = ROOT / doc_rel
        doc_text = doc_path.read_text(encoding="utf-8")
        for line_no, target in extract_doc_repo_paths(doc_rel, doc_text):
            target_clean = target.rstrip("/")
            if not target_clean:
                continue
            if any(target_clean.startswith(ign.rstrip("/")) for ign in IGNORED_DOC_PATH_PREFIXES):
                continue
            if not (ROOT / target_clean).exists():
                errors.append(
                    f"[prose-link] Broken repo path `{target}` referenced in {doc_rel}:{line_no}"
                )

    return errors


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="Claude-Local L2 static engineering guardrails (BOM/LF, version parity, spec/IPC/i18n zero-drift, arch invariants, prose rot)."
    )
    parser.add_argument(
        "--skip-rust-arch",
        action="store_true",
        help="Skip Section 3 static architecture & privacy source checks.",
    )
    parser.add_argument(
        "--skip-gen-check",
        action="store_true",
        help="Skip generator zero-drift checks (gen_specs, gen_ipc_bindings, gen_i18n_types); temporary local debug only.",
    )
    parser.add_argument(
        "--eol-mode",
        choices=("strict", "index"),
        default="strict",
        help="Check CRLF on both Git index and disk (`strict`, default) or Git index only (`index`).",
    )
    args = parser.parse_args(argv)

    tracked = git_tracked_files()
    all_errors: list[str] = []

    checks: list[tuple[str, list[str]]] = [
        ("encoding-and-eol", check_encoding_and_eol(tracked, args.eol_mode)),
        ("version-parity", check_version_parity()),
    ]
    if not args.skip_gen_check:
        checks.append(("spec-codegen-drift", check_generators()))
    if not args.skip_rust_arch:
        checks.append(("arch-invariants", check_arch_invariants(tracked)))
    checks.append(("feature-map", check_feature_map()))
    checks.append(("prose-rot-and-budget", check_prose_rot_and_budget()))

    for name, errs in checks:
        status = "PASS" if not errs else f"FAIL ({len(errs)})"
        print(f"[ci_guard] {name}: {status}")
        for err in errs:
            print(f"  - {err}")
        all_errors.extend(errs)

    if all_errors:
        print(f"[ci_guard] FAILED with {len(all_errors)} violation(s).")
        return 1

    handoff_size = (ROOT / "HANDOFF.md").stat().st_size
    print(
        f"[ci_guard] ALL CHECKS PASSED (tracked={len(tracked)}, bom_allowlist={len(UTF8_BOM_ALLOWLIST)}, HANDOFF.md={handoff_size} bytes)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
