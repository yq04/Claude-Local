<!-- [INPUT]: Verified v0.4.16 post-release adversarial security & correctness hardening atop v0.4.15: strict permissions.defaultMode == "bypassPermissions" decoupling from skipDangerousModePermissionPrompt across slots.rs & claude-subagent.ps1 (with PS 5.1 JavaScriptSerializer dictionary parsing), -ReadOnly --strict-mcp-config external MCP write isolation, deep permissions/hooks slot merging & 18-key CLAUDE_CODE_* value validation + child env scrubbing, zero-metacharacter argv tokenizer for trusted local guard hooks & awsCredentialExport/gcpAuthRefresh audit/stripping, full-stack 30-domain + parent-domain + unbracketed IPv6 ::1 NO_PROXY guard parity (including claude-relay.ps1 & case-insensitive store.rs normalization), pre-launch cross-account --resume/--fork-session stripping & cmd.exe-safe inline --agents prompt, composite acct: key cleanroom isolation & cachedFeatureFlags* ACCOUNT_KEYS parity, and 4-client mobile KYC DNS/domain/STUN/UDP-5349 parity. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.16 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.16 and SHA256SUMS.txt. -->

# Claude-Local v0.4.16

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-23` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.16` 是针对 `v0.4.15` 发布后经双引擎深度对抗审计发现的边界权限、风控校验、跨号参数清理与多端分流一致性问题推出的**推荐安全与正确性加固补丁版本**（遵循不可变标签策略，完整包含 `v0.4.15` 全部 Claude Code CLI `v2.1.357` 适配与 2026-12 分流升级，并彻底闭环以下核心边界缺陷）：

1. **P0 子代理槽位权限严格解耦、`-ReadOnly` 外部 MCP 写隔离与深层 `permissions` / `hooks` 合并加固（[`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1)）**
   - **`bypassPermissions` 与历史提示确认键严格解耦**：Claude Code 在首次确认免权限警告后会持久保留 `skipDangerousModePermissionPrompt: true`（即便用户后续将 `permissions.defaultMode` 切回 `"plan"` 或 `"default"`）。`slots.rs` 与 `claude-subagent.ps1` 现严格仅当有效 `permissions.defaultMode` 显式为 `"bypassPermissions"` 时才向槽位写入 `"bypassPermissionsModeAccepted": true` 或为无头 `-p` 追加 `--dangerously-skip-permissions`，杜绝因残留 `skipDangerousModePermissionPrompt` 意外放大权限；同时在 PowerShell 5.1 采用 `.NET JavaScriptSerializer` 字典解析替代正则匹配，彻底消除注释文本或双大小写重复键误判。
   - **`-ReadOnly` 模式外部 MCP 写工具硬隔离与主目录会话防串流**：`claude-subagent.ps1` 在 `-ReadOnly` 模式下收敛 `--tools Read,Grep,Glob` 并显式附加 `--strict-mcp-config`（不挂载外部写权限 MCP 服务），确保只读重试与跨槽故障转移期间零外部写副作用；同时拦截指向主目录 `~/.claude/projects/` 而非隔离槽位的无归属 `-Resume` 会话，防止跨配置目录混读。
   - **槽位 `permissions` / `hooks` 深度合并、18 项白名单值校验与子进程环境清洗**：`slots.rs::build_slot_settings` 对 `settings.json` 与 `settings.local.json` 的 `permissions`（`deny`、`ask`、`allow`、`additionalDirectories` 去重并集，防止局部 `settings.local.json` 覆盖清空全局 `permissions.deny` 高危拒绝规则）与 `hooks`（逐事件去重拼接）改为深度合并；新增 `is_valid_benign_slot_claude_code_env_value` 对 18 项良性 `CLAUDE_CODE_*` 环境变量执行严格类型与本地非 UNC 零元字符路径校验，并将 `awsCredentialExport` / `gcpAuthRefresh`（含下划线变体）纳入槽位递归剥离；双包装脚本启动子进程前显式清空继承自父 Shell 的 `ANTHROPIC_*`、`AWS_*`、`OTEL_*`、`CLAUDE_CONFIG_DIR`、`CLAUDECODE` 及非白名单 `CLAUDE_CODE_*` 键。

2. **P0 受控本地守卫 Hook 零元字符词法解析与全栈 30 域 + 父域 + IPv6 `::1` `NO_PROXY` 防绕行闭环（[`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1)）**
   - **根除 Hook 命令拼接绕过审计**：`risk_check/cli.rs` 与 `src/risk-model.ts` 同步将受控本地守卫识别升级为 1:1 零 Shell 元字符（严禁 `& | ; ` $ > < %` 与控制字符）引号词法分词校验——仅放行 `python`/`python3`/`py`（限 `-E`/`-s`/`-u`/`-B`/`-I` 安全标志，严禁 `-c`/`-m`）调用受控路径 `/.local/bin/claude_path_guard.py`（零额外参数）或 `/cl-relay-*`、`/claude-local-relay-*` 下的 `/sentinel_hook.py`，以及 `powershell`/`pwsh` `-File` 调用上述临时目录下的 `/sentinel_hook.ps1`；任何命令拼接（如 `evil.py && echo claude_path_guard.py`）或 `awsCredentialExport` / `gcpAuthRefresh` 凭据脚本均会准确触发「MCP 与供应链边界」告警。
   - **全仓库 4 端 `NO_PROXY` 父域覆盖阻断、无端口回环与裸 IPv6 `::1` 归一**：`identities/store.rs`、`risk_check/cli.rs`、`src/risk-model.ts` 与 `scripts/claude-relay.ps1`（`Test-RelayNoProxySafe` / `Merge-RelaySafeNoProxy` 同步从 21 域扩充至完整 30 域）统一阻断覆盖受保护域名的父域后缀（如 `.com`、`cloudflare.net`、`.b-cdn.net`、`ghost.io`、`auth0.com`），要求至少包含无端口回环主机（拦截仅写 `localhost:8080`），正确识别不带方括号的多冒号 IPv6 `::1` / `::1/128` 令牌，并在 `store.rs` 修复 `settings.local.json` 仅含 `NO_PROXY`/`no_proxy` 或混合大小写代理键（如 `Http_Proxy`、`No_Proxy`）时的自愈归一化。

3. **P1 跨号预启动交接参数净化、`.cmd` 垫片重定向安全、净室复合键裁剪与四端手机 KYC 分流补齐（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts)）**
   - **预启动跨号切号剥离旧 `--resume` / `--fork-session` 与 `.cmd` 安全内联提示**：`claude-relay.ps1` 在启动前触发跨号 `relay_switch` 时自动剥离指向旧账号的 `--resume`、`-c`、`--fork-session` 及 `--allow-account-switch` 参数并重建净室交接参数，保持 `--append-system-prompt` 首参顺序与 `--add-dir` 位于 `--` 分隔符之前；同时移除内联 `--agents` `local-task-worker` 描述中的 `<...>` 尖括号，防止通过 npm `claude.cmd` 垫片启动时被 `cmd.exe` 误解析为文件重定向报错。
   - **净室复合 `acct:` 键防串留与 `ACCOUNT_KEYS` 补齐**：`cleaner_config.rs` 将 `cachedFeatureFlags` 与 `cachedFeatureFlagsAt` 纳入 `ACCOUNT_KEYS`；`cleaner_identity.rs` 在账号切换时无条件清除 `passesLastSeenRemaining`，并收紧 `acct:<uuid>/<org>` 复合映射键匹配规则，杜绝同组织下异号 `acct:B/<same_org>` 残留。
   - **四端手机同源 KYC 桥接 DNS 与规则对齐**：在 `src/risk-model.ts` 为 `Clash Mi` 补齐 `proxy-server-nameserver`（纯 IP DoH 防上游域名解析死锁），为全部四端手机配置（Shadowrocket / Clash Mi / Stash / sing-box）统一补齐 `a-cdn.claude.ai`、`anthropic-api.com`、`segment.com`、TURN TLS `UDP 5349` 阻断与 `stun` 关键词拦截，并对未知客户端标识严格返回 `null`；同步修正 `src/risk-clash-template.ts` 覆写模板注释说明。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.15` 直接升级至 `v0.4.16`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。升级桌面端后建议通过智能接力入口或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力与子代理包装脚本。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.16_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.16`** is the **recommended security and correctness hardening patch release** following a dual-engine adversarial audit of `v0.4.15` (preserving immutable `v0.4.15` release artifacts per [`docs/RELEASE_POLICY.md`](RELEASE_POLICY.md), retaining all Claude Code CLI `v2.1.357` adaptations and 2026-12 routing updates while closing every edge-case boundary finding):

1. **P0 Strict Slot `bypassPermissions` Decoupling, `-ReadOnly` External MCP Write Isolation & Deep `permissions` / `hooks` Merging ([`src-tauri/src/identities/orchestrator/slots.rs`](../src-tauri/src/identities/orchestrator/slots.rs) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1))**
   - **Decoupled `bypassPermissions` from Historical Warning Ack**: Because Claude Code persists `skipDangerousModePermissionPrompt: true` even after a user switches `permissions.defaultMode` back to `"plan"` or `"default"`, both `slots.rs` and `claude-subagent.ps1` now require effective `permissions.defaultMode` (case-insensitive) to equal `"bypassPermissions"` before stamping `"bypassPermissionsModeAccepted": true` or appending `--dangerously-skip-permissions` on headless `-p` write runs; PowerShell 5.1 now parses `settings.json` via `.NET JavaScriptSerializer` dictionary lookup with zero regex fallback.
   - **Hard `-ReadOnly` External MCP Write Isolation & Main-Home Resume Guard**: `claude-subagent.ps1 -ReadOnly` now restricts built-in tools to `--tools Read,Grep,Glob` and passes `--strict-mcp-config` so external write-capable MCP servers cannot execute during read-only retries or failovers, while blocking unowned `-Resume` transcripts belonging to main `~/.claude/projects/` rather than the isolated slot.
   - **Deep `permissions` / `hooks` Slot Merge, Benign Env Value Validation & Child Env Scrubbing**: `slots.rs::build_slot_settings` now deep-merges `permissions` (`deny`, `ask`, `allow`, `additionalDirectories` unioned so partial `settings.local.json` overrides never wipe global `permissions.deny` rules) and `hooks` (per-event deduplicated concatenation), validates values for all 18 allowlisted `CLAUDE_CODE_*` keys (`is_valid_benign_slot_claude_code_env_value` enforcing boolean/numeric/token bounds and non-UNC metacharacter-free local shell paths), strips `awsCredentialExport` / `gcpAuthRefresh` (and snake_case variants), and scrubs inherited `ANTHROPIC_*`, `AWS_*`, `OTEL_*`, `CLAUDE_CONFIG_DIR`, `CLAUDECODE`, and non-allowlisted `CLAUDE_CODE_*` environment variables in child launches.

2. **P0 Zero-Metacharacter Argv Tokenizer for Trusted Local Guard Hooks & Full-Stack 30-Domain + Parent-Domain + IPv6 `::1` `NO_PROXY` Parity ([`src-tauri/src/risk_check/cli.rs`](../src-tauri/src/risk_check/cli.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1))**
   - **Command-Chaining Hook Audit Bypass Closed**: Replaces substring guard checks in `risk_check/cli.rs` and `src/risk-model.ts` with a 1:1 zero-metacharacter (`& | ; ` $ > < %` and control chars forbidden) quoted argv tokenizer permitting only `python`/`python3`/`py` (safe flags `-E`/`-s`/`-u`/`-B`/`-I`, rejecting `-c`/`-m`) invoking rooted `/.local/bin/claude_path_guard.py` (0 extra args) or `/cl-relay-*` / `/claude-local-relay-*` `/sentinel_hook.py`, or `powershell`/`pwsh` `-File` invoking `/sentinel_hook.ps1` under those relay directories, while also flagging `awsCredentialExport` and `gcpAuthRefresh`.
   - **4-Engine `NO_PROXY` Parent-Domain, Loopback & Bare IPv6 `::1` Alignment**: Synchronizes all 30 protected domains across `identities/store.rs`, `risk_check/cli.rs`, `src/risk-model.ts`, and `scripts/claude-relay.ps1` (`Test-RelayNoProxySafe` / `Merge-RelaySafeNoProxy`), blocking parent-domain suffixes covering protected hosts (e.g., `.com`, `cloudflare.net`, `.b-cdn.net`, `ghost.io`, `auth0.com`), requiring an unported loopback token (rejecting `localhost:8080`-only values), handling unbracketed multi-colon IPv6 tokens (`::1`, `::1/128`), and normalizing `NO_PROXY`-only or mixed-case proxy keys (`Http_Proxy`, `No_Proxy`) in `store.rs`.

3. **P1 Pre-Launch Cross-Account Resume Stripping, `cmd.exe`-Safe Inline Agent Prompt, Composite Cleanroom Key Isolation & 4-Client Mobile KYC Parity ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts))**
   - **Pre-Launch Cross-Account Handoff Hygiene & `.cmd` Shim Safety**: `claude-relay.ps1` now strips stale `--resume`, `-c`, `--fork-session`, and `--allow-account-switch` flags via `Build-CleanHandoffArgs` whenever a pre-launch cross-account switch occurs (preserving `--append-system-prompt` at index 1 and `--add-dir` ahead of `--`), and eliminates `<...>` angle brackets from the inline `--agents` `local-task-worker` JSON prompt to prevent `cmd.exe` redirection errors on npm `claude.cmd` shims.
   - **Composite `acct:` Key Isolation & `ACCOUNT_KEYS` Completion**: Adds `cachedFeatureFlags` and `cachedFeatureFlagsAt` to `ACCOUNT_KEYS` in `cleaner_config.rs`, unconditionally purges `passesLastSeenRemaining` across switches in `cleaner_identity.rs`, and tightens `acct:<uuid>/<org>` composite map matching so foreign accounts sharing an organization never survive cleanroom pruning.
   - **4-Client Mobile KYC Bridge DNS & Rule Parity**: Adds `proxy-server-nameserver` to mobile `clash-mi`, synchronizes `a-cdn.claude.ai`, `anthropic-api.com`, `segment.com`, TURN TLS UDP `5349` blocking, and `stun` keyword blocking across Shadowrocket, Clash Mi, Stash, and sing-box, rejects unknown mobile client IDs (`null`), and updates desktop template comments in `src/risk-clash-template.ts`.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.15` to `v0.4.16` without clearing profiles or interrupting active `claude.exe` sessions. Refresh `~/.local/bin` CLI wrappers via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.4.16_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.16_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
