<!-- [INPUT]: Verified v0.4.18 Banned/Archived Account Management Zone (sidecar banned_identities.json + full-stack hard isolation + 100% usage/log retention + warming promotion dual-proxy comparison), removal of intrusive residential/ASN purity Kill-Switch & waive banners (retaining fatal TUN/country protection), post-v0.4.17 anti-ban & relay hardening (auth_failure quarantine, same-exit fork_resume hard block, clean_handoff 3.0 / fork_resume 3.0, 12x /exit background-agent modal fix, prompt/memory self-incrimination & non-English system locale audits, intercom.com/sentry.dev routing), and 2026 open-source security/routing P0 hardening (CLI PS 5.1 DefaultWebProxy & non-blocking telemetry isolation, sing-box v1.11-1.13+ & Shadowrocket always-real-ip & Mihomo modelcontextprotocol.io/NCSI/NTP/IPv6 CIDR upgrades, CVE-2025-59536/CVE-2026-21852 supply-chain audits, Windows dual-stack global IPv6 & IPv6 DNS leak detection, cleaner_config 8-key alignment + unconditional remote-settings.json cleanup, and subagent CLAUDE_CODE_DISABLE_CRON=1 default) atop v0.4.17. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.18 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.18 and SHA256SUMS.txt. -->

# Claude-Local v0.4.18

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-28` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.18` 围绕 **「封禁/归档账号全链路安全隔离」**、**「伴生浏览器断路器去冗余聚焦致命泄露」**、**「跨号接力防传染硬化与后台退场修复」** 以及 **「2026 开源安全边界与双栈分流前沿吸收」** 四大板块完成全栈升级：

1. **封禁 / 归档账号管理区与养号转正双代理对照（[`src-tauri/src/identities/banned.rs`](../src-tauri/src/identities/banned.rs) / [`src-tauri/src/identities/`](../src-tauri/src/identities/mod.rs) / [`src/identities.tsx`](../src/identities.tsx) / [`src/usage-statistics.tsx`](../src/usage-statistics.tsx) / [`src/request-logs.tsx`](../src/request-logs.tsx)）**
   - **零 Schema 侵入的独立私有侧车持久化**：保持 `SQLite user_version = 3`、`BAGAID01`、`.baga` 归档编码、账号 HMAC 与 `CCBaga` 浏览器种子 100% 不变；新增私有 ACL 原子侧车 `identity-vault/banned_identities.json`（含 `banned_at` 及清洗截断后的可选 `reason`/`note`），注册 `identities_set_banned` 命令并在 `identities::State` 投影 `banned_accounts`，纳入 `.clbackup` 可选侧车打包、校验与恢复（旧版备份包 100% 向下兼容），彻底删除账号时同步清理孤儿记录。
   - **跨子系统无条件硬隔离，申诉通道与历史账本 100% 保留**：`store.rs::switch` 硬拒绝将已封禁账号切入 CLI 防止污染 `~/.claude`；`orchestrator/{evaluator,slots,tooling}.rs`（含显式 `account_id`/8+ hex 前缀获取槽位）、`wakeup.rs` 自动续杯、前端正式身份轨/批量查额/72h 到期提醒/悬浮小窗全面排除封禁账号；封禁操作自动将账号加入 `excluded_account_ids` 并清理 `preferred_account_id` / `no_return_account_id` / 续杯目标，申诉恢复后同步解除排除与冷却即时回归；**100% 保留全部历史 Token、等效费用、会话与请求日志**（在 `UsageAccountSummary`、`UsageAccount`、`RequestLogsAccountOption` 标注 `banned` 徽章），并在「用量分析」点击「定位卡片」时自动展开归档区并滚动高亮。
   - **默认折叠归档区、直开申诉浏览器与养号转正双代理对照**：养号区下方按需渲染默认折叠的「已封禁 / 归档」管理区（沿用 `166×286` `.identity-card` 几何与隐私遮罩），封禁卡禁用 CLI 切换，已绑定伴生浏览器的主按钮为「申诉浏览器」（直调 `browser_open_identity_profile`，不切换 CLI），支持正常卡片 `...` 菜单、`QuotaDetailsModal` 行内与 `SmartRelayModal` 认证隔离项旁一键移入封禁区、编辑备注与恢复；同步修正养号转正弹窗的「当前专属代理 / 目标专属代理」并列展示。

2. **移除鸡肋的家宽纯净度 / ASN 强熔断与放行横幅，聚焦致命泄露守护（[`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/browser-model.ts`](../src/browser-model.ts)）**
   - **纯净度 / ASN 降级为只读观测参考**：彻底移除针对 `exit_non_residential`、`exit_broadcast`、`exit_datacenter`、`exit_asn_drift` 的伴生浏览器强熔断触发、3s 纯净度复查、重开/解除拦截以及代理迁移/保存/养号启动的纯净度/ASN/城市阻断弹窗；前端同步移除顶部「放行纯净度熔断 / 撤销放行」横幅与断路器放行按钮，保留「环境观测核验」页的只读纯净度/ASN 诊断展示（`acknowledged_purity_ip` 与 `browser_kill_switch_acknowledge_purity` 命令保持向下兼容反序列化与无痛清理残余非致命告警）。
   - **严格保留致命泄露底线**：继续强力守护 `tun_dropped`（TUN 掉线回退直连）、`country_drift`（跨国漂移）以及受限国家/地区（`CN/HK/RU/BY/KP/IR/SY/CU/VE`）阻断与养号跨国/时区漂移检测。

3. **`post-v0.4.17` 防封与接力深度硬化（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/mod.rs) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src-tauri/src/risk_check/`](../src-tauri/src/risk_check/mod.rs) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts)）**
   - **`auth_failure` 与 `rate_limit` 彻底解耦及 5h 自动熔断隔离**：独立识别鉴权/封禁/地区策略报错，执行 `25–42s` 防传染喘息，自动将异常出站号打入 `excluded_account_ids` + `18_000s`（5h）`auth_failure_quarantined` 隔离（跨 GUI 陈旧保存持久保留）并无条件强制降级为 `clean_handoff`。
   - **同出口跨号 `fork_resume` 硬阻断降级、`New-ScrubbedForkTranscript` 3.0 与 `clean_handoff` 3.0 扩容**：`Get-CanonicalProxyEndpointKey` 对同出口跨号硬阻断 `fork_resume` 自动降级 `clean_handoff`（`SmartRelayModal` 增设 `>=2` 号同出口预警）；独立多端口出口升级 `New-ScrubbedForkTranscript` 3.0（剥除启动环境附件与 `/exit` 轮次、清洗 `%TEMP%\claude` 与旧会话 ID、重映射次级 UUID）；无风险 `clean_handoff` 3.0 扩容至保留最近 5 轮进展（`1800` 字最新 + 4 条 `800` 字前序、内联摘要上限 `4000` 字）。
   - **修复后台子代理运行期 `12× /exit` 退出模态框死循环与提示词/系统语区风控审计**：新增 `1400ms` 退出模态框渲染等待与 `'2' + 80ms Enter` 优先重试；`risk_check` 新增零原文零路径泄露的 `prompt_self_incrimination_flags`（扫描 `~/.claude` 全局 `CLAUDE.md`/`AGENTS.md`/`rules/**/*.md`/`projects/*/memory/*.md` 中的代理/住宅 IP/切号自曝词）与 Win32 `non_english_system_locale` 检测，`slots.rs` 物化槽位 `CLAUDE.md` 时动态按行脱敏，分流规则补齐 `intercom.com` 与 `sentry.dev`。

4. **2026 开源安全边界与分流模板前沿加固（[`src-tauri/src/claude_cli.rs`](../src-tauri/src/claude_cli.rs) / [`scripts/claude-cli.ps1`](../scripts/claude-cli.ps1) / [`src-tauri/src/risk_check/`](../src-tauri/src/risk_check/mod.rs) / [`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts)）**
   - **CLI 更新/重装链路 PS 5.1 全程代理与非阻断遥测隔离**：`scripts/claude-cli.ps1` 入口启用 TLS 1.2 并按活跃代理配置进程级 `[System.Net.WebRequest]::DefaultWebProxy` 与 `NativeInstaller` `-Proxy`，确保下载及 `& $installer` 内部 `Invoke-RestMethod` 全程走代理；`claude_cli.rs` 统一注入 `DISABLE_TELEMETRY`/`DISABLE_ERROR_REPORTING`/`DO_NOT_TRACK`/`CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY`，显式移除 `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` 防止阻断 `claude.exe update`（仅 `read` 保留 `DISABLE_AUTOUPDATER=1`）。
   - **`sing-box` v1.11–1.13+ / Shadowrocket / Mihomo 分流与 `fake-ip-filter` 升级**：升级 `sing-box` 移动 KYC 桥接模板移除 1.13 已废弃语法（改用 `action:'sniff'`/`hijack-dns`/`reject`/`route` 与结构化 HTTPS DoH `dns.servers`）；收窄 Shadowrocket `always-real-ip` 避免全局放弃 Fake-IP 远端解析；桌面 Mihomo 增补 `modelcontextprotocol.io`、Windows NCSI/NTP `fake-ip-filter` 与官方 IPv6 段 `2607:6bc0::/48` 参考；推荐防漏 `settings.json` 补齐 `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY` 与 `DISABLE_FEEDBACK_COMMAND`。
   - **CVE-2025-59536 / CVE-2026-21852 供应链安全审计 & Windows 双栈公网 IPv6 / IPv6 DNS 泄露检测**：`CliSecurityAudit` 新增全局 `has_anthropic_base_url`/`has_hardcoded_oauth_token` 与脱敏项目级 `project_supply_chain_risks`（`anthropic_base_url`/`project_hooks`/`enable_all_project_mcp`，仅留目录基名）；`SystemNetworkAudit` 新增 `global_ipv6_active`，扩展 `parse_windows_ipconfig_utf8` 解析中英文 `IPv6 Address`/`IPv6 地址` 及续行 `DNS Servers` 中的公网 IPv6 与非 TUN 公网 IPv6 DNS 泄露（排除回环、`fe80::/10`、`fc00::/7` 含 `fdfe:dcba::` 及 Windows `fec0::/10` 占位符）。
   - **净室切号单一真源对齐与子代理默认防 Cron 残留**：`cleaner_config.rs::ACCOUNT_KEYS` 补齐 8 项跨号缓存键（`cachedGrowthBookFeatures*`/`cachedStatsigGates`/`cachedDynamicConfigs`/`groveConfigCache`/`metricsStatusCacheByPrincipal`/`summonSidKey`，共 58 项），`cleaner_identity.rs::maintain_account_caches_report` 无条件清理 `.claude/remote-settings.json`；`slots.rs` 扩展良性隐私环境变量白名单（含布尔/0-1 校验）并为隔离槽位默认注入 `CLAUDE_CODE_DISABLE_CRON=1`（双语词条 `2,707` 键 1:1 对齐，英文零 CJK）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.17` 直接升级至 `v0.4.18`，无需清除老浏览器资料或重新登录，绝不中断正在运行的 `claude.exe` 会话。升级后可通过智能接力弹窗或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力与子代理包装脚本。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.18_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.18`** delivers four major upgrades across **Banned/Archived Account isolation**, **Kill-Switch streamlining**, **post-`v0.4.17` anti-ban & relay hardening**, and **2026 open-source security & dual-stack routing defenses**:

1. **Banned / Archived Account Management Zone & Warming Promotion Dual-Proxy Comparison ([`src-tauri/src/identities/banned.rs`](../src-tauri/src/identities/banned.rs) / [`src-tauri/src/identities/`](../src-tauri/src/identities/mod.rs) / [`src/identities.tsx`](../src/identities.tsx) / [`src/usage-statistics.tsx`](../src/usage-statistics.tsx) / [`src/request-logs.tsx`](../src/request-logs.tsx))**
   - **Zero-Schema-Impact Private Sidecar**: Keeps `SQLite user_version = 3`, `BAGAID01`, `.baga` encoding, account HMAC rules, and `CCBaga` browser seeds 100% untouched; stores banned metadata (`banned_at`, sanitized optional `reason`/`note`) in private atomic sidecar `identity-vault/banned_identities.json`, exposes `identities_set_banned` and `State.banned_accounts`, includes optional `.clbackup` sidecar export/verify/restore (full backward compatibility with legacy backups), and cleans orphan entries on account deletion.
   - **Unconditional Cross-Subsystem Isolation with 100% History & Appeal Browser Retention**: Hard-blocks CLI switches into banned accounts in `store.rs::switch`; unconditionally excludes banned IDs across Smart Relay evaluation, `relay_switch`, explicit/prefix `slot_acquire`, 5h Auto-Wakeup, batch quota checks, 72h expiry alerts, and the Floating HUD; automatically syncs `excluded_account_ids` and clears `preferred_account_id`/`no_return_account_id` on ban while clearing exclusions and cooldowns on unban; **preserves 100% of historical tokens, estimated USD costs, sessions, and request logs** with compact `banned` badges and auto-expanding **Locate card** navigation.
   - **Collapsible Archive Zone, Direct Appeal Browser & Dual-Proxy Warming Promotion**: Renders a collapsed-by-default **Banned / Archived** section below warming cards (`166×286` `.identity-card` geometry, privacy mask preserved), replacing the CLI switch action with a direct **Appeal browser** launch (`browser_open_identity_profile` without touching CLI), adding archive/edit/restore actions across card menus, `QuotaDetailsModal`, and `SmartRelayModal`, and fixing the Warming Promotion confirmation dialog to display current vs. target dedicated proxies side by side.

2. **Removed Intrusive Residential Purity / ASN Hard Kill-Switch & Waive Banners ([`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/browser-model.ts`](../src/browser-model.ts))**
   - **Read-Only Purity / ASN Diagnostics**: Removes hard Kill-Switch shutdowns, 3s purity rechecks, relaunch/dismiss blocks, and proxy-save/warming hard popups for `exit_non_residential`, `exit_broadcast`, `exit_datacenter`, and `exit_asn_drift`, along with the top purity-waive banner and acknowledge/revoke buttons; purity and ASN readings remain read-only diagnostics on the Browser Verification page while preserving backward-compatible deserialization of `acknowledged_purity_ip` and painless cleanup in `browser_kill_switch_acknowledge_purity`.
   - **Fatal Leak Guardrails Preserved**: Retains strict protection against `tun_dropped`, `country_drift`, restricted countries (`CN/HK/RU/BY/KP/IR/SY/CU/VE`), and warming country/timezone drift.

3. **Post-`v0.4.17` Anti-Ban & Relay Hardening ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/mod.rs) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src-tauri/src/risk_check/`](../src-tauri/src/risk_check/mod.rs) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts))**
   - **Independent `auth_failure` Quarantine**: Separates auth/ban/policy errors from 429 rate limits, enforces a `25–42s` anti-contagion breather, automatically places the outgoing account into `excluded_account_ids` + 5h `auth_failure_quarantined` cooldown (surviving stale GUI saves), and forces `clean_handoff`.
   - **Same-Exit `fork_resume` Hard Block & Handoff 3.0**: Blocks cross-account `fork_resume` whenever two accounts share a canonical proxy endpoint (downgrading to `clean_handoff`, with `>=2`-account shared-exit warnings in `SmartRelayModal`), upgrades `New-ScrubbedForkTranscript` 3.0 for dedicated multi-port exits, and expands `clean_handoff` 3.0 to 5 recent progress steps (`<= 4000` chars inline summary).
   - **Background-Agent `12× /exit` Modal Fix & Self-Incrimination / Locale Audits**: Adds a `1400ms` exit-modal settle window and `'2' + 80ms Enter` retry; introduces zero-leak `prompt_self_incrimination_flags` scanning across `~/.claude` markdown/memory files, Win32 `non_english_system_locale` detection, per-line slot `CLAUDE.md` scrubbing, and `intercom.com`/`sentry.dev` routing additions.

4. **2026 Open-Source Security & Dual-Stack Routing P0 Hardening ([`src-tauri/src/claude_cli.rs`](../src-tauri/src/claude_cli.rs) / [`scripts/claude-cli.ps1`](../scripts/claude-cli.ps1) / [`src-tauri/src/risk_check/`](../src-tauri/src/risk_check/mod.rs) / [`src-tauri/src/cleaner_config.rs`](../src-tauri/src/cleaner_config.rs) / [`src-tauri/src/cleaner_identity.rs`](../src-tauri/src/cleaner_identity.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts))**
   - **PS 5.1 End-to-End Proxy & Non-Blocking CLI Update Telemetry**: Enables TLS 1.2 and process-wide `[System.Net.WebRequest]::DefaultWebProxy` plus explicit `-Proxy` in `scripts/claude-cli.ps1` so both installer download and `& $installer` `Invoke-RestMethod` honor the active CLI proxy under Windows PowerShell 5.1; injects non-blocking telemetry guards in `claude_cli.rs` while explicitly removing `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` (and `DISABLE_AUTOUPDATER` on updates) so `claude.exe update` is never blocked.
   - **`sing-box` v1.11–1.13+ / Shadowrocket / Mihomo Upgrades**: Migrates mobile `sing-box` KYC profiles off removed 1.13 syntax (`action:'sniff'`/`hijack-dns`/`reject`/`route` + structured HTTPS DoH `dns.servers`), narrows Shadowrocket `always-real-ip` away from `*`, adds `modelcontextprotocol.io`, Windows NCSI/NTP `fake-ip-filter`, and `2607:6bc0::/48` IPv6 reference to desktop Mihomo templates, and adds `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY`/`DISABLE_FEEDBACK_COMMAND` to recommended CLI anti-leak settings.
   - **CVE-2025-59536 / CVE-2026-21852 Supply-Chain & Dual-Stack IPv6 Audits**: Adds global `has_anthropic_base_url`/`has_hardcoded_oauth_token` and redacted leaf-only `project_supply_chain_risks` (`anthropic_base_url`, `project_hooks`, `enable_all_project_mcp`) to `CliSecurityAudit`, plus `global_ipv6_active` and continuation-safe global IPv6 / non-TUN IPv6 DNS leak detection (filtering loopback, `fe80::/10`, `fc00::/7`, and Windows `fec0::/10` placeholders) in `SystemNetworkAudit`.
   - **Cleanroom Single-Source Alignment & Subagent Cron Guard**: Aligns 8 missing cross-account cache keys into `cleaner_config.rs::ACCOUNT_KEYS` (58 keys total), unconditionally purges `.claude/remote-settings.json` in `maintain_account_caches_report`, validates 22 benign slot env keys in `slots.rs`, and defaults isolated subagent slots to `CLAUDE_CODE_DISABLE_CRON=1` (`2,707` 1:1 bilingual keys, `0` CJK in `en.yaml`).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.17` to `v0.4.18` without clearing profiles or interrupting active `claude.exe` sessions. Refresh `~/.local/bin` CLI wrappers via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.4.18_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.18_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
