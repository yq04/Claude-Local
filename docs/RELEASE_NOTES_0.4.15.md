<!-- [INPUT]: Verified v0.4.15 Claude Code CLI v2.1.357 cleanroom cross-account cache isolation & isolated subagent slot execution/permission parity, headless subagent opt-in bypassPermissions & clean_handoff --add-dir checkpoint authorization, updated 2026-12 Claude/KYC/anti-fraud routing catalog & official Anthropic AS399358 IPv4 CIDRs (160.79.104.0/21, 153.61.208.0/20, 153.61.224.0/22; excluding shared GCP 34.8.0.0/16), 30-domain 1:1 NO_PROXY guard parity, and trusted local guard hook risk-audit decoupling atop v0.4.14. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.15 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.15 and SHA256SUMS.txt. -->

# Claude-Local v0.4.15

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-23` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`
>
> **维护提示 / Maintenance Note**：`v0.4.15` 标签与资产保持不可变；后续发布后审计补充加固了槽位 `bypassPermissions` 与 `skipDangerousModePermissionPrompt` 严格解耦、`-ReadOnly` 外部 MCP `--strict-mcp-config` 写隔离、受控本地守卫 Hook 零元字符分词校验、全栈父域/裸 IPv6 `::1` `NO_PROXY` 防绕行及预启动跨号 `--resume` 剥离，推荐直接安装或升级至最新补丁版本 **[`v0.4.16`](RELEASE_NOTES_0.4.16.md)**（Recommended patch release: [`v0.4.16`](RELEASE_NOTES_0.4.16.md)）。

---

## 中文说明

### 核心更新摘要

`v0.4.15` 聚焦 **Claude Code CLI `v2.1.357` 净室跨号防漏与子代理隔离槽位权限/执行环境同步**、**无头子代理与跨号 `clean_handoff` 零阻塞审批加固**，以及 **2026-12 最新 Claude / KYC / 反欺诈全链路分流域名与 Anthropic 官方 `AS399358` IPv4 网段升级**，在保持全部加密归档协议与同出口并发防封守卫 100% 兼容的前提下，大幅提升多账号重度科研与多代理协同推进体验：

1. **P0 Claude Code `v2.1.357` 净室跨号指纹防漏与隔离槽位执行环境同步（[`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src-tauri/src/identities/online.rs`](../src-tauri/src/identities/online.rs) / [`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs)）**
   - **封堵 `v2.1.357` 新增跨号缓存键**：将 `lowerAutoWindowAnsweredBy`（实测在 `.claude.json` 内嵌原始 `accountUuid` 与 64-hex `userID` 指纹）、`lowerAutoWindowTriedOn`、`passesLastSeenRemaining` 与 `stopHoldSecondsByAccount` 纳入净室账号键清理与活跃账号字典裁剪，并在切号/退登时无条件清除 `cachedFeatureFlags` 与 `cachedFeatureFlagsAt`（严格保留 `s13` `cachedExperimentData` 与隔离设备状态不变量）；同步将 11 项高频运行簿记键纳入 `REVISION_IGNORED_CONFIG_KEYS`，消除身份页 5 秒元数据轮询的无效重扫。
   - **子代理隔离槽位良性 `CLAUDE_CODE_*` 白名单与免弹窗预置**：在 `slots.rs::is_sensitive_slot_env_key` 中为 18 项良性本地执行、Windows 副盘/PowerShell 免误报与推理档位参数（`CLAUDE_CODE_USE_POWERSHELL_TOOL`、`CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS`、`CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT`、`CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT`、`CLAUDE_CODE_DISABLE_POWERSHELL_{CMD_RM_DENY,ALIAS_SHADOW_CHECK,LIBRARY_LOAD_GUARD,PARSER_OVERLAP}`、`CLAUDE_CODE_EFFORT_LEVEL`、`CLAUDE_CODE_AUTOCOMPACT_PCT_OVERRIDE` 等）开放白名单透传，同时继续严格剥离 `ANTHROPIC_*`、`apiKeyHelper`、`customHeaders` 及 MCP 敏感凭据环境；同号槽位延续 `cachedFeatureFlags*`，并在槽位设置开启 `bypassPermissions` 或 `skipDangerousModePermissionPrompt` 时自动向槽位 `.claude.json` 写入 `"bypassPermissionsModeAccepted": true`。

2. **P0 无头子代理权限同步、跨号 `clean_handoff` 检查点目录授权与内联子代理对齐（[`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1)）**
   - **无头子代理按槽位配置同步免交互权限**：`claude-subagent.ps1` 新增兼容双大小写代理键（`HTTP_PROXY`/`http_proxy`）的 `Test-SlotBypassPermissionsEnabled`（PS 7 `System.Text.Json.JsonDocument` + PS 5.1 正则安全回退，避免 `ConvertFrom-Json` 重复键异常），在非 `-ReadOnly` 写模式且槽位 `settings.json` 已显式启用 `bypassPermissions` 时自动为无头 `-p` 追加 `--dangerously-skip-permissions`；将 `-ReadOnly` 模式的 `--tools` 扩展至 `Read,Grep,Glob,ToolSearch,ListMcpResourcesTool,ReadMcpResourceTool`；严格维持默认同出口最大并发 `1`、`1800–3400ms` 跨进程错峰与 429 即时冷却隔离。
   - **跨号交接 `--add-dir` 检查点授权与内联定义对齐**：`claude-relay.ps1` 在默认跨号 `clean_handoff`（`Build-CleanHandoffArgs`）中自动于 `--` 分隔符前注入 `--add-dir` 授权 `%TEMP%\ws-ctx-*` 中性检查点目录，消除新会话读取交接摘要与 `subagent-outputs/` 时的跨目录确认提示；内联 `--agents` `local-task-worker` 回退模板与原生 `tooling.rs` 1:1 对齐（`claude-haiku-5-5` / `low` / `PowerShell, Bash, Read, Grep, Glob`）。

3. **P1 2026-12 最新 Claude / KYC 全链路分流目录、Anthropic 官方 `AS399358` 网段与 30 域风控审计升级（[`src/risk-clash-template.ts`](../src/risk-clash-template.ts) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/vps.tsx`](../src/vps.tsx) / [`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs)）**
   - **全端分流模板与四端手机 KYC 桥接规则扩容**：桌面 Mihomo 一键防漏覆写 YAML、`2–12` 端口 `sub-rules:` YAML、四端手机同源 KYC 桥接（Shadowrocket / Clash Mi / Stash / sing-box）及双语 AI 配置提示词统一补齐 Anthropic 一方专属资产与 Cloudflare CNAME 防漏域（`claude-media.com`、`servd-anthropic-website.b-cdn.net`、`anthropic-com.ghost.io`、`anthropic.auth0.com`、`anthropic.com.cdn.cloudflare.net`、`claude.ai.cdn.cloudflare.net`、`claude.com.cdn.cloudflare.net`）、客服与前端埋点域（`intercom-messenger.com`、`us5.datadoghq.com`、`usefathom.com`）、精确推送令牌端点（`DOMAIN,fcmtoken.googleapis.com` 与 `DOMAIN,firebaseinstallations.googleapis.com`，在多端口 `tunFailClosed` 模式下专门豁免 `REJECT-DROP` 以免影响普通浏览器推送），以及经权威 ASN 核实的 Anthropic 官方 `AS399358` IPv4 网段 `160.79.104.0/21`、`153.61.208.0/20`、`153.61.224.0/22`（置于域名规则后并带 `no-resolve`，明确剔除 Google Cloud 共享段 `34.8.0.0/16` 防误伤其他云服务）。
   - **30 域 `NO_PROXY` 1:1 防绕行与受控本地守卫 Hook 审计解耦**：前后端 `NO_PROXY` 绕行检测同步扩充至 30 域，`mihomo.rs` 新增 `us5.datadoghq.com` 日志遥测规则识别；同时在 `risk-model.ts` 与 `risk_check/cli.rs` 中将受控本地无网络守卫脚本（`claude_path_guard.py`、`sentinel_hook.{py,ps1}`）及良性工作流权限偏好与高危 `apiKeyHelper`/`customHeaders`/`dangerouslySkipPermissions: true` 及未知外部 Hook 精准解耦，避免风控页「MCP 与供应链边界」误报黄灯。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.14` 直接升级至 `v0.4.15`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。升级桌面端后建议通过智能接力入口或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力与子代理包装脚本。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.15_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.15`** delivers **Claude Code CLI `v2.1.357` cleanroom cross-account cache isolation & isolated subagent slot execution/permission parity**, **zero-prompt headless subagent & `clean_handoff` checkpoint directory authorization**, and the **2026-12 expanded Claude / KYC / anti-fraud routing catalog with official Anthropic `AS399358` IPv4 CIDRs**, streamlining multi-account research and multi-agent workflows while preserving 100% vault compatibility and anti-ban concurrency safeguards:

1. **P0 Claude Code `v2.1.357` Cleanroom Cross-Account Isolation & Isolated Slot Environment Parity ([`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src-tauri/src/identities/online.rs`](../src-tauri/src/identities/online.rs) / [`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs))**
   - **New `v2.1.357` Cross-Account Residue Keys Purged**: Adds `lowerAutoWindowAnsweredBy` (which embeds raw `accountUuid` and 64-hex `userID` digests in `.claude.json`), `lowerAutoWindowTriedOn`, `passesLastSeenRemaining`, and `stopHoldSecondsByAccount` to `ACCOUNT_KEYS` and `maintain_account_caches_report`, and unconditionally purges `cachedFeatureFlags` / `cachedFeatureFlagsAt` across switches while preserving `s13` `cachedExperimentData` and isolated device-ID invariants; extends `REVISION_IGNORED_CONFIG_KEYS` with 11 runtime bookkeeping keys to prevent redundant 5s UI reloads.
   - **Benign `CLAUDE_CODE_*` Slot Allowlist & Bypass Pre-Acceptance**: Allows 18 benign local execution, Windows mounted-drive/PowerShell false-positive suppression, and effort/compaction keys (`CLAUDE_CODE_USE_POWERSHELL_TOOL`, `CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS`, `CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT`, `CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT`, `CLAUDE_CODE_DISABLE_POWERSHELL_{CMD_RM_DENY,ALIAS_SHADOW_CHECK,LIBRARY_LOAD_GUARD,PARSER_OVERLAP}`, `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_AUTOCOMPACT_PCT_OVERRIDE`, etc.) through `slots.rs::is_sensitive_slot_env_key` while keeping `ANTHROPIC_*`, `apiKeyHelper`, `customHeaders`, and MCP secret stripping strict; preserves `cachedFeatureFlags*` for `same_owner` slot re-acquisitions and stamps `"bypassPermissionsModeAccepted": true` into slot `.claude.json` when the slot's effective settings opt into `bypassPermissions` or `skipDangerousModePermissionPrompt`.

2. **P0 Headless Subagent Permission Parity, `clean_handoff` `--add-dir` Authorization & Inline Worker Alignment ([`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1))**
   - **Dual-Case-Safe Slot Opt-In Headless Permissions**: Adds `Test-SlotBypassPermissionsEnabled` in `claude-subagent.ps1` (PS 7 `System.Text.Json.JsonDocument` + PS 5.1 regex fallback, immune to duplicate-key `HTTP_PROXY`/`http_proxy` errors in `ConvertFrom-Json`), appending `--dangerously-skip-permissions` on headless `-p` write runs strictly when the isolated slot's `settings.json` enables `bypassPermissions`; expands `-ReadOnly` `--tools` to `Read,Grep,Glob,ToolSearch,ListMcpResourcesTool,ReadMcpResourceTool` while retaining default `maxSameExitConcurrency = 1`, `1800–3400ms` cross-process pacing, and immediate 429 cooldown jailing.
   - **Checkpoint Directory Authorization & Inline Agent Parity**: Injects `--add-dir` for the neutral `%TEMP%\ws-ctx-*` checkpoint bundle ahead of `--` in `Build-CleanHandoffArgs` so cross-account `clean_handoff` sessions read `checkpoint.md` and `subagent-outputs/` without outside-workspace prompts, and aligns the inline `--agents` `local-task-worker` fallback 1:1 with `tooling.rs` (`claude-haiku-5-5` / `low` / `PowerShell, Bash, Read, Grep, Glob`).

3. **P1 Expanded 2026-12 Claude / KYC Routing Catalog, Official Anthropic `AS399358` CIDRs & 30-Domain Security Audit Parity ([`src/risk-clash-template.ts`](../src/risk-clash-template.ts) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/vps.tsx`](../src/vps.tsx) / [`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs))**
   - **Desktop, Multi-Port & 4-Client Mobile KYC Routing Updates**: Expands the desktop Mihomo anti-leak override YAML, `2–12` port `sub-rules:` YAML, 4-client mobile KYC bridge profiles (Shadowrocket / Clash Mi / Stash / sing-box), and bilingual AI configuration prompts with dedicated Anthropic assets & Cloudflare CNAME targets (`claude-media.com`, `servd-anthropic-website.b-cdn.net`, `anthropic-com.ghost.io`, `anthropic.auth0.com`, `anthropic.com.cdn.cloudflare.net`, `claude.ai.cdn.cloudflare.net`, `claude.com.cdn.cloudflare.net`), support/telemetry/analytics domains (`intercom-messenger.com`, `us5.datadoghq.com`, `usefathom.com`), exact Web/App push token endpoints (`DOMAIN,fcmtoken.googleapis.com` and `DOMAIN,firebaseinstallations.googleapis.com`, exempted from `REJECT-DROP` under multi-port `tunFailClosed` to avoid disrupting ordinary browser push notifications), and primary-source-verified official Anthropic `AS399358` IPv4 blocks `160.79.104.0/21`, `153.61.208.0/20`, and `153.61.224.0/22` (emitted after domain rules with `no-resolve`, deliberately excluding shared Google Cloud `34.8.0.0/16`).
   - **30-Domain `NO_PROXY` Guard Parity & Trusted Local Guard Hook Decoupling**: Synchronizes 30 protected Anthropic/Datadog/Segment domains 1:1 across `risk-model.ts`, `risk_check/cli.rs`, and `identities/store.rs`; recognizes `us5.datadoghq.com` in `mihomo.rs` telemetry rule audits; and decouples trusted zero-network local guard scripts (`claude_path_guard.py`, `sentinel_hook.{py,ps1}`) and benign permission workflow preferences from `has_custom_hooks_or_helpers` supply-chain warnings while still flagging `apiKeyHelper`, `customHeaders`, `dangerouslySkipPermissions: true`, and untrusted external hooks.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.14` to `v0.4.15` without clearing profiles or interrupting active `claude.exe` sessions. Refresh `~/.local/bin` CLI wrappers via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.4.15_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.15_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
