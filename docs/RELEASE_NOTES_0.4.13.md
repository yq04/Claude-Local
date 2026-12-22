<!-- [INPUT]: Verified v0.4.13 cleanroom cross-account cache isolation hardening for Claude Code 2.1.354 (.claude.json privacy/passes/window/slot-org caches & cachedGrowthBookFeaturesAt) and 1:1 native/frontend SmartRelay default CLI model alias canonicalization atop v0.4.12. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.13 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.13 and SHA256SUMS.txt. -->

# Claude-Local v0.4.13

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-21` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.13` 聚焦 **Claude Code `2.1.354` 净室跨号隔离防漏加固** 与 **SmartRelay 原生/前端模型别名 1:1 归一对齐**，在不改变任何持久化格式与 `s13` 设备连续性不变量的前提下彻底消除新版 CLI 写入 `~/.claude.json` 的他号 UUID 残留：

1. **P0 净室切号跨号缓存与异组织 UUID 彻底裁剪（[`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src-tauri/src/identities/online.rs`](../src-tauri/src/identities/online.rs)）**
   - **补齐 9 项 Claude Code `2.1.354` 账号/组织缓存键**：将 `passesLastSeenByOrg`、`privacyCheckupCache`、`privacyCheckupShown`、`autoCompactOffer`、`lowerAutoWindowAskedOf`、`groveChoiceSeenAt`、`autoDefaultNoticeOnAccount`、`savedModelSuccessorShown`、`apiCreditLinkStatusCache` 纳入 `ACCOUNT_KEYS` 与净室维护管线（有活跃账号时仅保留匹配当前账号/组织的条目并核验内层 `orgUuid`/`org`/`accountUuid`，空身份或退出登录时全量移除），同时严守 `s13` 设备与实验状态不变量（保留 `cachedExperimentData`、`userID` 等设备态）。
   - **修复 `clientDataCacheSlots` 逐槽组织隔离与 `cachedGrowthBookFeaturesAt` 清理**：`clientDataCacheSlots` 新增对 `bi1-*` 嵌套槽位逐项核查 `"org"` / `"organizationUuid"` / `"accountUuid"` 裁剪异组织记录；无条件清扫新版时间戳键 `cachedGrowthBookFeaturesAt`（与 `cachedGrowthBookFeatures` 同步）；兼容新版数组形态的 `modelAccessCache` / `additionalModelOptionsCache` 异号过滤。
   - **避免冗余额度重扫**：在 `online.rs` `REVISION_IGNORED_CONFIG_KEYS` 增补 `passesLastSeenByOrg`、`privacyCheckupCache`、`privacyCheckupShown`、`lowerAutoWindowAskedOf`、`groveChoiceSeenAt`，防止 CLI 弹窗缓存写入触发无效重读。

2. **P1 SmartRelay 原生 Rust 与前端模型别名 1:1 归一对齐（[`src-tauri/src/identities/orchestrator/config.rs`](../src-tauri/src/identities/orchestrator/config.rs)）**
   - `canonicalize_default_cli_model` 与前端 `sanitizeRelayCliModel` 达成严格 1:1 一致：在严格校验与宽容加载两条路径上同步将短别名与长上下文别名（`opus` / `opus[1m]` / `best` / `opus-5.6` / `claude-opus-5-5` → `claude-opus-5-6`；`sonnet` / `sonnet[1m]` / `claude-sonnet-5-5` → `claude-sonnet-5-6`；`fable` / `fable[1m]` → `claude-fable-5-2`；`haiku` → `claude-haiku-5-5`）统一归一为规范模型 ID，消除手工编辑 `smart_relay_v1.json` 时的前后端口径差异。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.12` 直接升级至 `v0.4.13`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.13_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.13`** hardens **cleanroom cross-account cache isolation for Claude Code `2.1.354`** and aligns **native Rust & frontend SmartRelay CLI model alias canonicalization 1:1**, eliminating foreign-account/org UUID leftovers in `~/.claude.json` while preserving all `s13` device-continuity invariants and archive formats:

1. **P0 Cleanroom Isolation Hardening for Claude Code `2.1.354` ([`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src-tauri/src/identities/online.rs`](../src-tauri/src/identities/online.rs))**
   - **9 New Account/Org Cache Keys Covered**: Adds `passesLastSeenByOrg`, `privacyCheckupCache`, `privacyCheckupShown`, `autoCompactOffer`, `lowerAutoWindowAskedOf`, `groveChoiceSeenAt`, `autoDefaultNoticeOnAccount`, `savedModelSuccessorShown`, and `apiCreditLinkStatusCache` to `ACCOUNT_KEYS` and `maintain_account_caches_report` (retaining only active-account/active-org entries with inner `orgUuid`/`org`/`accountUuid` checks when signed in, and purging completely on empty/signed-out switches) while strictly preserving `s13` device and client-experiment invariants (`cachedExperimentData`, `userID`, etc.).
   - **Per-Slot `clientDataCacheSlots` Org Pruning & `cachedGrowthBookFeaturesAt` Purge**: Fixes `clientDataCacheSlots` cleanup to inspect nested `bi1-*` slot entries by inner `org`/`organizationUuid`/`accountUuid`, unconditionally removes `cachedGrowthBookFeaturesAt` alongside `cachedGrowthBookFeatures`, and filters foreign-owner array items in `modelAccessCache` / `additionalModelOptionsCache`.
   - **Zero Spurious Quota Rescans**: Adds `passesLastSeenByOrg`, `privacyCheckupCache`, `privacyCheckupShown`, `lowerAutoWindowAskedOf`, and `groveChoiceSeenAt` to `REVISION_IGNORED_CONFIG_KEYS` in `online.rs`.

2. **P1 1:1 Native & Frontend SmartRelay Model Alias Canonicalization ([`src-tauri/src/identities/orchestrator/config.rs`](../src-tauri/src/identities/orchestrator/config.rs))**
   - Aligns Rust `canonicalize_default_cli_model` 1:1 with frontend `sanitizeRelayCliModel` across both strict validation and lenient config loading (`opus`/`opus[1m]`/`best`/`opus-5.6`/`claude-opus-5-5` → `claude-opus-5-6`, `sonnet`/`sonnet[1m]`/`claude-sonnet-5-5` → `claude-sonnet-5-6`, `fable`/`fable[1m]` → `claude-fable-5-2`, `haiku` → `claude-haiku-5-5`).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.12` to `v0.4.13` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.13_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.13_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
