<!-- [INPUT]: Verified v0.4.19 anti-self-incrimination and anti-fingerprinting hardening atop v0.4.18: elimination of CLAUDE_LOCAL_RELAY_* env injection in claude.exe via PID-scoped relay-live state files + Win32 Toolhelp32 ancestor chain matching in claude_quota.py + default feedback suppression env injection across relay and subagent slots, Clash default port 7890 fingerprint warning & mobile Clash Mi port 17890 migration, read-only Claude Desktop / umber-finch.bin existence risk advisory, and global/project OTel telemetry exposure audit. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.19 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.19 and SHA256SUMS.txt. -->

# Claude-Local v0.4.19

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-28` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.19` 是紧随 `v0.4.18` 的**定向防自曝与防指纹补强版本**，针对 2026 年底社区实证的 Claude Desktop 硬件探针指纹（含默认 `7890` 端口检测）、CLI 子进程环境变量自曝风险以及 OTel 意外遥测外泄通道，补齐三大纵深防线：

1. **彻底消除 `claude.exe` 进程环境中的产品名自曝变量 + PID 级 `relay-live` 状态通信 + 反馈屏蔽（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude_quota.py`](../scripts/claude_quota.py) / [`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs)）**
   - **进程环境零产品名残留**：`claude-relay.ps1` `Invoke-ClaudeRelayChild` 停止向 `claude.exe` 注入 `CLAUDE_LOCAL_RELAY_ACTIVE` 与 `CLAUDE_LOCAL_RELAY_THRESHOLD`，并显式剥离父 Shell 继承的任意 `CLAUDE_LOCAL_RELAY_*` 变量（`slots.rs` 同步在子代理隔离槽位剥离 `CLAUDE_LOCAL_RELAY_*`），彻底阻断 CLI 子工具执行 `env` 时将产品名或接力字样带入 API 对话上下文。
   - **PID 级隔离 `relay-live` 状态文件通信**：改为在启动 `claude.exe` 前于 `%APPDATA%\ai.local.claude-local\relay-live\relay-<relayPid>.json` 原子写入活动接力状态（含 `schema`、`relay_pid`、`child_pid`、`threshold_pct`、`updated_at_sec`），拿到子进程 `$childPid` 后原子补写 `child_pid`，退出时于 `finally` 自动清除并顺手清扫超过 `24h` 的僵死文件。
   - **无子进程 Win32 祖先链匹配与向下兼容**：`scripts/claude_quota.py` 新增 `_current_process_ancestor_pids`（Windows 下通过 `ctypes` `CreateToolhelp32Snapshot` 原生遍历父进程链，零子进程开销）与 `_resolve_relay_live_context`，仅采信 24h 内且 `child_pid`/`relay_pid` 位于自身祖先链的 `relay-live/relay-*.json` 阈值，严格隔离无关并发终端 PID；未匹配到时平滑向下兼容既有 `CLAUDE_LOCAL_RELAY_*` 环境变量。
   - **补齐反馈调查与 `/feedback` 屏蔽**：`claude-relay.ps1`（进程环境与临时 `--settings`）及 `slots.rs`（隔离槽位 `settings.json`）默认补齐 `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY=1` 与 `DISABLE_FEEDBACK_COMMAND=1`（槽位同时尊重显式 `"0"` 覆写）。

2. **Clash 默认 `7890` 端口指纹体检与手机 Clash Mi 迁移 + Claude Desktop（`umber-finch.bin`）只读风险提醒（[`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx)）**
   - **规避默认 `7890` 端口指纹**：手机 Clash Mi 桥接模板由 `mixed-port: 7890` 迁移至非常规端口 `mixed-port: 17890`；`risk_check/mihomo.rs` 在 `MihomoAudit` 新增 `default_clash_port_7890`（覆盖 `mixed-port`、根 `port`/`socks-port` 及专属 `listeners` 命中 `7890`），在「风控验证」页给出温和迁移提醒（建议改用 `7900` / `17890` 等非常规端口）。
   - **Claude Desktop 与 `umber-finch.bin` 纯存在性只读提醒**：`risk_check/cli.rs` 新增 `claude_desktop_installed` 与 `claude_desktop_umber_finch_present`（通过 `inspect_claude_desktop_roots` 仅对 `%LOCALAPPDATA%\AnthropicClaude`、`%LOCALAPPDATA%\Programs\Claude` 等常规安装位做拒绝符号链接的目录/文件存在性检查，**绝不打开、读取或修改任何第三方二进制文件**）；若检出安装或存在 `resources/umber-finch.bin` 模块，风控页清晰提示多账号场景优先使用 CLI + 隔离伴生浏览器，避免同机多号硬件指纹关联。

3. **OTel 意外遥测外泄审计（[`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/claude-residue-panel.tsx`](../src/claude-residue-panel.tsx)）**
   - `CliSecurityAudit` 新增 `otel_telemetry_exposed`，在全局与项目级 `.claude/settings(.local).json` 中只读检测意外开启的 `CLAUDE_CODE_ENABLE_TELEMETRY=1`、`OTEL_LOG_USER_PROMPTS=1`、`OTEL_LOG_TOOL_CONTENT=1` 或非空 `OTEL_EXPORTER_OTLP_ENDPOINT`（支持全局 `settings.local.json` 覆写清零，零 URL/正文落盘），在风控页与残留面板同步标警，防止底层 `MachineGuid`/工具正文外泄及子进程环境污染（双语词条 **`2,715` 键** 1:1 完全对齐，英文零 CJK）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`banned_identities.json` 侧车及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.18` 直接升级至 `v0.4.19`，无需清除老浏览器资料或重新登录，绝不中断正在运行的 `claude.exe` 会话。升级后可通过智能接力弹窗或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力包装脚本与 `claude_quota.py`。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.19_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.19`** is a focused **anti-self-incrimination and anti-fingerprinting hardening release** building on `v0.4.18`:

1. **Zero Product-Name Env Vars in `claude.exe` + PID-Scoped `relay-live` State IPC + Feedback Suppression ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude_quota.py`](../scripts/claude_quota.py) / [`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs))**
   - **Zero `CLAUDE_LOCAL_RELAY_*` Exposure**: `claude-relay.ps1` no longer injects `CLAUDE_LOCAL_RELAY_ACTIVE` or `CLAUDE_LOCAL_RELAY_THRESHOLD` into `claude.exe` and explicitly scrubs any inherited `CLAUDE_LOCAL_RELAY_*` keys (matched in `slots.rs` for isolated subagent slots), preventing child Bash/PowerShell `env` inspection from leaking product/relay strings into API context.
   - **PID-Scoped `relay-live` File IPC**: Atomically writes `%APPDATA%\ai.local.claude-local\relay-live\relay-<relayPid>.json` (`schema`, `relay_pid`, `child_pid`, `threshold_pct`, `updated_at_sec`) before spawning `claude.exe`, updates `child_pid` immediately after spawn, sweeps stale `>24h` files, and removes the active file in `finally`.
   - **Subprocess-Free Win32 Ancestor Matching & Legacy Fallback**: `claude_quota.py` walks the parent process chain via Win32 `ctypes` `CreateToolhelp32Snapshot` (`_current_process_ancestor_pids`) and only accepts `<24h` `relay-live` entries whose `child_pid` or `relay_pid` belongs to the current ancestor chain (isolating concurrent terminals while keeping legacy `CLAUDE_LOCAL_RELAY_*` env fallback when no live file matches).
   - **Feedback Suppression Defaults**: Injects `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY=1` and `DISABLE_FEEDBACK_COMMAND=1` by default across `claude-relay.ps1` (process env + ephemeral `--settings`) and isolated subagent slots in `slots.rs` (preserving explicit `"0"` overrides in slots).

2. **Clash Default Port `7890` Fingerprint Advisory, Mobile Clash Mi Port `17890` & Read-Only Claude Desktop (`umber-finch.bin`) Detection ([`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx))**
   - **Non-Default Proxy Port Hygiene**: Updates the mobile Clash Mi bridge template from `mixed-port: 7890` to `mixed-port: 17890` and adds `MihomoAudit.default_clash_port_7890` (flagging `7890` on `mixed-port`, root `port`/`socks-port`, or dedicated `listeners`) with a migration advisory in Risk Verification.
   - **Strictly Read-Only Claude Desktop / `umber-finch.bin` Presence Check**: Adds `CliSecurityAudit.claude_desktop_installed` and `claude_desktop_umber_finch_present` using symlink-safe metadata-only path checks (never opening, reading, or modifying any third-party binary), advising multi-account users to prefer CLI + isolated Companion Browser over the official Desktop client.

3. **Accidental OTel Telemetry Exposure Audit ([`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/claude-residue-panel.tsx`](../src/claude-residue-panel.tsx))**
   - Adds `CliSecurityAudit.otel_telemetry_exposed` to flag enabled `CLAUDE_CODE_ENABLE_TELEMETRY=1`, `OTEL_LOG_USER_PROMPTS=1`, `OTEL_LOG_TOOL_CONTENT=1`, or non-empty `OTEL_EXPORTER_OTLP_ENDPOINT` across global and project `.claude/settings(.local).json` (honoring `settings.local.json` clearing overrides with zero URL/value leakage) in both Risk Verification and Residue Cleanup (`2,715` 1:1 bilingual keys, `0` CJK in `en.yaml`).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), `banned_identities.json` sidecar, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.18` to `v0.4.19` without clearing profiles or interrupting active `claude.exe` sessions. Refresh `~/.local/bin` CLI wrappers via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.4.19_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.19_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
