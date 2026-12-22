<!-- [INPUT]: Verified v0.4.12 full-stack Claude Opus 5.6 (claude-opus-5-6) & Claude Sonnet 5.6 (claude-sonnet-5-6) model synchronization across Smart Relay, Settings, native CLI orchestrator (with seamless 5.5 -> 5.6 upgrade canonicalization), Usage Analytics, Request Logs, passive/local quota pricing, 5h Auto-Wakeup fallback chain, and cleanroom OrgPickMove cache isolation atop v0.4.11. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.12 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.12 and SHA256SUMS.txt. -->

# Claude-Local v0.4.12

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-21` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.12` 同步适配 Anthropic 最新发布的 **Claude Opus 5.6**（`claude-opus-5-6`）与 **Claude Sonnet 5.6**（`claude-sonnet-5-6`），打通 **多账号智能接力、软件设置、无头 CLI 编排器、用量分析、请求日志、被动额度采集与 5h 自动续杯** 全链路模型识别与精确计费：

1. **多账号智能接力、软件设置与原生 CLI 编排器同步升级 `Opus 5.6` / `Sonnet 5.6`（[`src/smart-relay-model.ts`](../src/smart-relay-model.ts) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/settings.tsx`](../src/settings.tsx) / [`src-tauri/src/identities/orchestrator/config.rs`](../src-tauri/src/identities/orchestrator/config.rs)）**
   - **界面默认模型选项升级**：将「多账号智能接力」预设胶囊与「软件设置」默认 CLI 模型下拉框升级为 **`Opus 5.6`**（`claude-opus-5-6`）、**`Fable 5.2`**（`claude-fable-5-2`）、**`Sonnet 5.6`**（`claude-sonnet-5-6`）、**`Haiku 5.5`**（`claude-haiku-5-5`）与 **`OpusPlan`**（`opusplan`），保持 6 枚胶囊与 `108px` 单轴零换行布局。
   - **存量 `5.5 → 5.6` 双端无缝自动迁移**：前端 `sanitizeRelayCliModel` 与原生 Rust `canonicalize_default_cli_model` 同步将别名（`opus` / `opus[1m]` / `best`、`sonnet` / `sonnet[1m]`）以及用户已持久化的 `claude-opus-5-5` / `claude-sonnet-5-5` 自动归一升级为 `claude-opus-5-6` / `claude-sonnet-5-6`，确保无头接力终端 `cr`（`claude-relay.ps1`）与桌面 GUI 从升级首秒起即保持 100% 一致且零下拉失配。

2. **用量分析、请求日志与被动额度四端 1:1 精确计费对齐（[`src/usage-model.ts`](../src/usage-model.ts) / [`src/request-logs-model.ts`](../src/request-logs-model.ts) / [`src-tauri/src/identities/usage_logs.rs`](../src-tauri/src/identities/usage_logs.rs) / [`src-tauri/src/identities/profile/local_usage.rs`](../src-tauri/src/identities/profile/local_usage.rs) / [`scripts/claude_quota.py`](../scripts/claude_quota.py)）**
   - **消除 `5.6` 落入 `5.0` 旧档的计费高估**：在前端 `resolveModelPricing`、Rust 请求日志 `resolve_model_pricing`、Rust 本地会话估算 `local_usage::estimate_turn_cost_usd` 以及 Python 单写者采集器 `claude_quota.py::estimate_turn_cost_usd` 四端同步补齐 **`opus-5-6` / `opus-5.6`**（输入 `$4.00`、输出 `$20.00`、5m 缓存写入 `$5.00`、1h 缓存写入 `$8.00`、缓存读取 `$0.20` / MTok，`fast` `2.0x`）与 **`sonnet-5-6` / `sonnet-5.6`**（输入 `$2.00`、输出 `$10.00`、5m 缓存写入 `$2.50`、1h 缓存写入 `$4.00`、缓存读取 `$0.10` / MTok），同时完整保留 `5.5`、`5.0`、`4.x` 与 `Fable 5.2` / `Haiku 5.5` 历史日志计费兼容。
   - **请求日志模型标签压缩增强**：`compactModelLabel` 在将 `claude-opus-5-6` / `claude-sonnet-5-6` 紧凑展示为 `opus-5-6` / `sonnet-5-6` 的同时，兼容剥离可选云平台区域前缀（如 `us.anthropic.claude-opus-5-6`）。

3. **5h 自动续杯回退链与净室跨号缓存隔离加固（[`scripts/claude_quota_online.py`](../scripts/claude_quota_online.py) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs)）**
   - `WAKEUP_MODELS` 保持最低成本的 `claude-haiku-5-5` 为首选探针，并将末尾 Sonnet 回退模型由 `claude-sonnet-4-6` 升级至全套餐默认可用的 `claude-sonnet-5-6`。
   - `cleaner_identity::maintain_account_caches` 动态清理跨组织 `*OrgPickMove*` 缓存键扩展覆盖 `opus*` 与 `sonnet*`（与既有 `fable*` / `mythos*` 一致，不触碰历史 `.baga` 归档兼容白名单）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 兼容参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.11` 直接升级至 `v0.4.12`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.12_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.12`** adds full-stack support for Anthropic's newly released **Claude Opus 5.6** (`claude-opus-5-6`) and **Claude Sonnet 5.6** (`claude-sonnet-5-6`) across **Smart Relay, App Settings, the headless CLI orchestrator, Usage Analytics, Request Logs, passive quota estimation, and 5h Auto-Wakeup**:

1. **Smart Relay, App Settings & Native CLI Orchestrator Upgrade to `Opus 5.6` / `Sonnet 5.6` ([`src/smart-relay-model.ts`](../src/smart-relay-model.ts) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/settings.tsx`](../src/settings.tsx) / [`src-tauri/src/identities/orchestrator/config.rs`](../src-tauri/src/identities/orchestrator/config.rs))**
   - **Updated Default CLI Model Selector**: Updates Smart Relay preset chips and the Settings default model selector to **`Opus 5.6`** (`claude-opus-5-6`), **`Fable 5.2`** (`claude-fable-5-2`), **`Sonnet 5.6`** (`claude-sonnet-5-6`), **`Haiku 5.5`** (`claude-haiku-5-5`), and **`OpusPlan`** (`opusplan`), preserving the compact 6-chip `108px` single-axis layout.
   - **Seamless `5.5 -> 5.6` Config Canonicalization**: Both frontend `sanitizeRelayCliModel` and native Rust `canonicalize_default_cli_model` automatically upgrade aliases (`opus` / `opus[1m]` / `best`, `sonnet` / `sonnet[1m]`) and persisted `claude-opus-5-5` / `claude-sonnet-5-5` entries in `smart_relay_v1.json` to `claude-opus-5-6` / `claude-sonnet-5-6`, keeping headless `cr` (`claude-relay.ps1`) launches and GUI selectors 100% synchronized immediately after upgrade.

2. **4-Engine 1:1 API Pricing & Request Logs Compaction Parity ([`src/usage-model.ts`](../src/usage-model.ts) / [`src/request-logs-model.ts`](../src/request-logs-model.ts) / [`src-tauri/src/identities/usage_logs.rs`](../src-tauri/src/identities/usage_logs.rs) / [`src-tauri/src/identities/profile/local_usage.rs`](../src-tauri/src/identities/profile/local_usage.rs) / [`scripts/claude_quota.py`](../scripts/claude_quota.py))**
   - **Exact Opus 5.6 & Sonnet 5.6 Costing**: Synchronizes **`opus-5-6` / `opus-5.6`** (`$4.00` input, `$20.00` output, `$5.00` 5m cache write, `$8.00` 1h cache write, `$0.20` cache read / MTok; `2.0x` `fast` mode) and **`sonnet-5-6` / `sonnet-5.6`** (`$2.00` input, `$10.00` output, `$2.50` 5m cache write, `$4.00` 1h cache write, `$0.10` cache read / MTok) across frontend Usage Analytics/posters/exports, native Request Logs, native local `.jsonl` slice estimation, and the Python single-writer quota collector—preventing fallback overcharges into legacy `5.0` tiers while retaining full accuracy for historical `5.5` / `5.0` / `4.x` logs.
   - **Regional Prefix Compaction in Request Logs**: Extends `compactModelLabel` to strip optional regional prefixes (`*.anthropic.claude-`) alongside `claude-` and 8-digit snapshot dates.

3. **5h Auto-Wakeup Fallback & Cleanroom Cache Isolation ([`scripts/claude_quota_online.py`](../scripts/claude_quota_online.py) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs))**
   - Updates `WAKEUP_MODELS` to `("claude-haiku-5-5", "claude-haiku-4-5-20251001", "claude-sonnet-5-6")`, keeping `claude-haiku-5-5` primary while advancing the Sonnet fallback to `claude-sonnet-5-6`.
   - Broadens dynamic foreign-org `*OrgPickMove*` cache pruning in `cleaner_identity::maintain_account_caches` to cover `opus*` and `sonnet*` alongside `fable*` / `mythos*` without altering `.baga` archive allowlists.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.11` to `v0.4.12` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.12_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.12_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
