<!-- [INPUT]: Verified v0.4.8 versioned MV3 Service Worker (`background.v2.js`), `profile.rs` `CACHE` fix, `deploy-local.ps1` backup isolation & cleanup, content-hashed `quota_bridge_revision`, zero-write `/bridge-diagnostic` fast-fail, 5s optional sync timeouts, strict zero-extension OAuth isolation + official manual callback allowlist, and legacy `native_graphics: false` one-click restore atop v0.4.7. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.8 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.8 and SHA256SUMS.txt. -->

# Claude-Local v0.4.8

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-02` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.8` 彻底根治了既有老资料在 Chromium 148 下因 MV3 Service Worker `ScriptCache` 冻结导致的「网页同步额度与重置」45 秒超时，同时修复缓存清理自毁与部署目录污染，并进一步强化 OAuth 登录隔离与旧槽位指纹提醒：

1. **根治老资料网页额度与重置同步 45 秒超时（[`browser-runtime/quota-bridge/manifest.json`](../browser-runtime/quota-bridge/manifest.json) / [`browser-runtime/quota-bridge/background.v2.js`](../browser-runtime/quota-bridge/background.v2.js) / [`src-tauri/src/browser/profile.rs`](../src-tauri/src/browser/profile.rs)）**
   - **版本化 Service Worker 文件名**：Chromium 148 对 `--load-extension` 加载的 MV3 扩展不会随 `manifest.version` 变化刷新既有的 `Default/Service Worker/ScriptCache`。本版将 Service Worker 重命名为 **`background.v2.js`** 并升版 `"version": "2.0.0"`（原样保留 `"key"` 锁定固定扩展 ID），老资料无需清除 Cookie 或重建配置，首次启动即自动激活新版 Service Worker，同步恢复 5h/7d 额度、可用重置次数、订阅续费/到期日与 KYC 状态回传。
   - **修复「一键清理缓存（保留登录）」自毁扩展缓存**：从 `profile.rs` 的 `CACHE` 清单移除 `"Default/Service Worker/ScriptCache"`（保留 `SITE_DATA` 整体清理 `"Default/Service Worker"`），杜绝单删 `ScriptCache` 破坏 `Database` 索引导致下次启动 `DidStartWorkerFail`。
   - **内容摘要漂移守卫与部署目录净化**：在 `LaunchRuntimeSnapshot` 新增基于磁盘扩展文件内容短 SHA-256 的 `quota_bridge_revision`（严格防越界路径与符号链接），确保旧浏览器窗口下次同步自动受控重开；[`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 将回滚备份移出扩展目录并自动清扫退役的旧 `background.js` 与残留 `.backup-*` 文件。

2. **同步韧性与秒级快失败诊断（[`browser-runtime/quota-bridge/content.js`](../browser-runtime/quota-bridge/content.js) / [`src-tauri/src/browser/quota_existing.rs`](../src-tauri/src/browser/quota_existing.rs) / [`src/identity-online-quota.ts`](../src/identity-online-quota.ts)）**
   - **协议版本握手与零写权快失败**：`background.v2.js` 在配对返回 `protocolVersion: 2`；若 `content.js` 检测到版本失配，不再跳转 `claude.ai`，经独立窄口 `POST /{token}/bridge-diagnostic`（仅校验精确回环同源 + 一次性 `token` + 匹配 `nonce`，**零额度/账号写入能力**，`/quota-sync` 保持严格 `chrome-extension://` 校验）秒级返回 `quotaOnline.bridgeVersionMismatch`；合法源 `/quota-sync` JSON 解析失败亦改为立即返回 `quotaOnline.invalidResponse` 而非干等 45 秒。
   - **适配晚高峰双跳代理与全阶段 CF 质询**：将 `/subscription_details`、`/kyc_status`、`/usage?cedar_ember=1&skip_spend=1` 与 `account_profile` 可选接口超时由 `3000ms` 放宽至 `5000ms`（总预算保持 `25s`）；补齐 v2 `/api/account?parts=identity` 回退及 `usage` 阶段遇到 `cf-mitigated: challenge` 响应头时的有界非烧票复核。

3. **Claude 风控安全与登录体验加固（[`src-tauri/src/browser/windows.rs`](../src-tauri/src/browser/windows.rs) / [`src-tauri/src/browser/oauth_route.rs`](../src-tauri/src/browser/oauth_route.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/help.tsx`](../src/help.tsx)）**
   - **OAuth 严格零扩展隔离与官方手动码回调白名单**：覆盖养号分流与默认外部链接全入口，`LaunchPurpose::OAuth` 绝不复用已挂载 MV3 扩展或无启动快照的窗口（普通浏览继续保留非对称防乒乓）；`validate_claude_oauth_url` 在精确白名单下新增放行官方手动码回调 `https://platform.claude.com/oauth/code/callback`。
   - **旧槽位 `native_graphics: false` 自检一键切回与横幅说明**：在「浏览环境」对持久化仍为 `native_graphics: false` 的旧槽位展示风险提示并提供一键切回真实设备图形（仅修改持久化图形开关，绝不夹带或丢失其他未保存草稿）；在「浏览环境」与「使用说明」清晰说明 `--host-resolver-rules` 黄色提示条为防 DNS 泄露的正常表现（严禁加回 `--test-type`）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json` 以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.7` 直接升级至 `v0.4.8`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.8_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.8`** resolves the Chromium 148 MV3 `ScriptCache` freeze that caused 45-second web quota sync timeouts on existing user profiles, eliminates cache-cleanup self-damage and extension-folder backup clutter, and hardens OAuth zero-extension isolation and legacy slot login compatibility:

1. **Root-Cause Fix for Existing-Profile 45s Web Quota Sync Timeouts ([`browser-runtime/quota-bridge/manifest.json`](../browser-runtime/quota-bridge/manifest.json) / [`browser-runtime/quota-bridge/background.v2.js`](../browser-runtime/quota-bridge/background.v2.js) / [`src-tauri/src/browser/profile.rs`](../src-tauri/src/browser/profile.rs))**
   - **Versioned MV3 Service Worker Filename**: Chromium 148 does not refresh cached `--load-extension` Service Workers in `Default/Service Worker/ScriptCache` when `manifest.version` changes under the same script URL. Renaming the worker to **`background.v2.js`** with `"version": "2.0.0"` (while preserving `"key"` and the fixed extension ID byte-for-byte) forces immediate activation on first boot for existing profiles with zero profile or cookie deletion, restoring 5h/7d quotas, reset cards, renewal/expiry dates, and KYC status sync.
   - **Cache-Cleanup Self-Damage Fix**: Removes `"Default/Service Worker/ScriptCache"` from `profile.rs` `CACHE` (retaining full `"Default/Service Worker"` cleanup exclusively in `SITE_DATA`), eliminating `DidStartWorkerFail` after one-click cache clears.
   - **Content-Hashed Drift Guard & Clean Local Deploys**: Adds fail-closed short SHA-256 `LaunchRuntimeSnapshot.quota_bridge_revision` (rejecting path escapes and symlinks) to trigger controlled relaunches on outdated windows; updates [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) to move rollback backups outside `quota-bridge/` and purge retired `background.js` / legacy `.backup-*` files.

2. **Sync Resilience & Fast-Fail Diagnostics ([`browser-runtime/quota-bridge/content.js`](../browser-runtime/quota-bridge/content.js) / [`src-tauri/src/browser/quota_existing.rs`](../src-tauri/src/browser/quota_existing.rs) / [`src/identity-online-quota.ts`](../src/identity-online-quota.ts))**
   - **Protocol Handshake & Zero-Write Fast-Fail**: `background.v2.js` returns `protocolVersion: 2` on pairing; if `content.js` detects a mismatch on `browser.html`, it halts before navigating to `claude.ai` and reports `quotaOnline.bridgeVersionMismatch` via a dedicated zero-write loopback endpoint `POST /{token}/bridge-diagnostic` (exact loopback Origin + ephemeral token + matching nonce, never weakening `/quota-sync`'s `chrome-extension://` guard). Malformed valid-origin `/quota-sync` JSON also fails fast with `quotaOnline.invalidResponse`.
   - **Dual-Hop Timeouts & Full-Stage CF Recheck**: Extends optional endpoint timeouts (`/subscription_details`, `/kyc_status`, `/usage?cedar_ember=1&skip_spend=1`, `account_profile`) from `3000ms` to `5000ms` within the `25s` total budget, and preserves `cf-mitigated: challenge` bounded non-burning rechecks across v2 `/api/account?parts=identity` and `usage` stages.

3. **Anti-Ban Security & Login Compatibility Hardening ([`src-tauri/src/browser/windows.rs`](../src-tauri/src/browser/windows.rs) / [`src-tauri/src/browser/oauth_route.rs`](../src-tauri/src/browser/oauth_route.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/help.tsx`](../src/help.tsx))**
   - **Strict Zero-Extension OAuth & Official Manual Code Callback**: Enforces zero-extension isolation for `LaunchPurpose::OAuth` across both warming and ordinary external launch paths (keeping asymmetric anti-ping-pong for normal browsing), and strictly allowlists official `https://platform.claude.com/oauth/code/callback` alongside loopback callbacks.
   - **Legacy `native_graphics: false` Restore & Infobar Guidance**: Surfaces a clear risk warning with one-click restore to real hardware graphics in `BrowserPanel` for slots persisted with `native_graphics: false` (saving strictly from persisted state without polluting or discarding unsaved form drafts), and clarifies that Chromium's `--host-resolver-rules` yellow infobar is normal DNS-leak protection (never re-adding `--test-type`).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.7` to `v0.4.8` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.8_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.8_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
