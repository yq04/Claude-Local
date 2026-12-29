<!-- [INPUT]: Verified v0.5.1 targeted regression fixes and usability upgrades atop v0.5.0: (1) restored unlayered CSS cascade eliminating Tailwind v4 @layer theme IACVT circular failure on --font-sans/--font-mono/--shadow-*, restoring typography/KPI/badge proportions and softened sidebar focus rings across light/dark themes; (2) Network Environment Claude service connectivity routing priority (active CLI proxy -> browser slot proxy -> system proxy -> direct), fail-closed invalid-proxy rejection, loopback TCP preflight, 10s/15s dual-hop residential timeout budgets, 120ms stagger, single transient retry, and truthful channel/port display; (3) Risk Verification YAML AST dns anchor/alias expansion & rcode:///dhcp:// fixes, active-CLI-first target resolution with non-disruptive top-right target switcher, withpersona.com 8s/12s retry + inquiry.withpersona.com fallback with explicit error reporting, and filtered active-only cluster auditing with sanitized CLI/warming labels across 2,729 bilingual keys. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.5.1 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.5.1 and SHA256SUMS.txt. -->

# Claude-Local v0.5.1

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-29` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心修复与升级摘要

`v0.5.1` 是面向 `v0.5.0` 的高优先级稳定性与体验修复补丁，聚焦修复三大真实场景回归并升级风控与网络诊断体验：

1. **界面外观与排版全面恢复（[`src/index.css`](../src/index.css) / [`src/styles/tokens.css`](../src/styles/tokens.css) / [`src/style.css`](../src/style.css) / [`src/usage-statistics.css`](../src/usage-statistics.css) / [`src/request-logs.css`](../src/request-logs.css) / [`src/identity-productivity.css`](../src/identity-productivity.css) / [`src/env-pages.css`](../src/env-pages.css)）**
   - **根治 CSS `@layer` 漏声明 Tailwind `theme` 层触发的自定义属性循环失效（`IACVT`）**：修复 `v0.5.0` 将业务与组件库样式包入 `@layer` 后被 Tailwind v4 `@layer theme` 自引用声明覆盖、导致 `--font-sans`、`--font-mono`、`--shadow-*` 失效的回归；恢复与 `v0.4.20` 一致的 unlayered 加载顺序（`tailwindcss` → `cromma-ui/theme.css` → `./styles/tokens.css`），同时保留单源令牌收敛与死规则清理（仅保留 `13` 处必要 `!important`，较 `v0.4.20` 84 处仍压降 `84.5%`）。
   - **关键视觉与交互层级复原**：全面恢复「用量分析」主大数（`40px/700`）与 KPI（`28px/700`）粗体层级、「请求日志」KPI（`22px/700`）/ 搜索框（`12px/400`）与表格胶囊比例、「浏览环境」与「身份管理」计数及状态胶囊尺寸（`10.5px/600`）；消除侧栏点击硬框并采用柔和半透明 `:focus-visible` 焦点环，确保浅色与深色双主题表现一致。

2. **网络环境 `Claude 服务连通性` 精准路由与韧性修复（[`src-tauri/src/network_links.rs`](../src-tauri/src/network_links.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src/vps.tsx`](../src/vps.tsx) / [`src/vps.test.ts`](../src/vps.test.ts)）**
   - **活跃 CLI 优先通道路由与 fail-closed 护栏**：探测路由升级为「**活跃 CLI 代理 → 当前浏览器槽位代理 → 系统代理 → 直连**」优先级，彻底解决活跃 CLI 正常可用但因浏览器停在养号槽位或未配置代理导致连通性误判的问题；非空无效代理实行 **fail-closed** 拒走静默直连。
   - **双跳住宅链稳定性加固与通道透明展示**：新增 `300ms` 本地回环代理端口异步 TCP 快检，将双跳住宅链超时预算放宽至 `10s` 连接 / `15s` 总请求，代理模式下引入 `120ms/槽` 轻错峰并在响应前瞬态传输失败时执行单次 `250ms` 退避重试（绝不对已收到 HTTP 响应重试）；前端结果行直观展示实际探测通道与脱敏本地端口（完整遵守 `privacyMask` 脱敏规则）。

3. **风控验证四大问题修复与目标切换升级（[`src-tauri/src/risk_check/yaml_ast.rs`](../src-tauri/src/risk_check/yaml_ast.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src-tauri/src/risk_check/mod.rs`](../src-tauri/src/risk_check/mod.rs) / [`src-tauri/src/browser/workspaces.rs`](../src-tauri/src/browser/workspaces.rs) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/risk/RiskAuditMatrix.tsx`](../src/risk/RiskAuditMatrix.tsx) / [`src/risk-model.ts`](../src/risk-model.ts)）**
   - **消除 Mihomo「DNS 解析视图不完整」误报**：修复 `yaml_ast.rs` 在 `dns:` 区块正常展开 `&anchor`/`*alias` 别名时仍误标 `saw_alias_at_dns = true` 的 `v0.5.0` 回归（改为仅未解析别名降级，并将 `MAX_ALIAS_EXPANSIONS` 提额至 `2048` 同时严守防 Billion Laughs 节点/深度上限），同步兼容 `rcode://` 安全跳过与 `dhcp://` 系统明文解析判定。
   - **默认对齐活跃 CLI 通道与右上角被测目标切换器**：后端新增只读 `target_key` 解析，默认优先对齐当前活跃 CLI 通道（同端口时自动复用对应浏览器槽位策略），风控页右上角新增被测目标切换器（`[data-risk-target-switcher]`），支持在活跃 CLI、养号卡及已保存 CLI 身份之间自由切换独立实测——**零改写 `browser.active`、零打断运行中 CLI**。
   - **KYC 跨域一致（`withpersona.com`）超时加固与报错透传**：放宽探针超时至 `8s` 连接 / `12s` 总超时并支持瞬态单次重试（`300ms`）及 `inquiry.withpersona.com` 自动回退；主三路实测改为无竞争优先串行完成后再降并发（`4 -> 2`）复用主出口执行多槽位验纯；前端完整透出具体失败原因而非笼统不可达文案。
   - **净化出口聚集告警噪声与脱敏标签区分**：剔除历史孤立资料目录、陈旧未绑定 `legacy`、已删除与已封禁账号的无效槽位（仅审计当前真实在册有效 CLI 身份与在养槽位，改用符号链接安全的 `workspaces::read_slot_proxy`），并以清晰脱敏双语标签区分 CLI 身份与养号槽位；双语目录 1:1 扩充至 **`2,729` 键**（英文零 CJK）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01`、`.baga`、SQLite `user_version = 3`、账号 HMAC、`CCBaga` 浏览器种子域、`s13` 设备指纹连续性、`166×286` 卡片尺寸、Python 唯一账本写者、7 项 `runtime-resources.json` 与固定 MV3 扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`，`background.v3.js`）。
- **平滑无中断升级**：支持从 `0.1.x`–`0.5.0` 直接升级至 `v0.5.1`，无需重建身份或清除浏览器资料，绝不中断正在运行的 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.5.1_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Summary of Fixes & Upgrades

**`v0.5.1`** is a focused patch release atop `v0.5.0` resolving three real-world regressions while upgrading network diagnostics and risk verification usability:

1. **Typography, Visual Hierarchy & Focus-Ring Restoration ([`src/index.css`](../src/index.css) / [`src/styles/tokens.css`](../src/styles/tokens.css) / [`src/style.css`](../src/style.css) / [`src/usage-statistics.css`](../src/usage-statistics.css) / [`src/request-logs.css`](../src/request-logs.css) / [`src/identity-productivity.css`](../src/identity-productivity.css) / [`src/env-pages.css`](../src/env-pages.css))**
   - Fixes the `v0.5.0` CSS `@layer` cascade regression where omitting Tailwind v4's `theme` layer triggered circular custom-property invalidation (`IACVT`) on `--font-sans`, `--font-mono`, and `--shadow-*`. Restores the `v0.4.20`-compatible unlayered stylesheet order (`tailwindcss` → `cromma-ui/theme.css` → `./styles/tokens.css`) while keeping consolidated `tokens.css` and dead-rule cleanup (`13` necessary `!important` guards, `-84.5%` vs `v0.4.20`'s `84`).
   - Fully restores Usage Analytics hero/KPI typography (`40px/700`, `28px/700`), Request Logs KPIs (`22px/700`), search inputs (`12px/400`), table badges, Browser/Identity count & status pills (`10.5px/600`), and softened `:focus-visible` sidebar focus rings across both light and dark themes.

2. **Network Environment `Claude Service Connectivity` Routing & Resilience ([`src-tauri/src/network_links.rs`](../src-tauri/src/network_links.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src/vps.tsx`](../src/vps.tsx) / [`src/vps.test.ts`](../src/vps.test.ts))**
   - Resolves probe routing in strict priority order: **Active CLI proxy → Active browser slot proxy → System proxy → Direct**, failing closed on malformed non-empty proxies instead of silently falling back to direct egress.
   - Adds a `300ms` loopback TCP preflight fast-fail, relaxes dual-hop residential timeouts (`10s` connect / `15s` request), introduces `120ms/slot` light staggering and a single bounded `250ms` retry on pre-response transport faults, and displays the actual probe channel and redacted loopback port in the UI (honoring `privacyMask`).

3. **Risk Verification Fixes & Non-Disruptive Target Switcher ([`src-tauri/src/risk_check/yaml_ast.rs`](../src-tauri/src/risk_check/yaml_ast.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src-tauri/src/risk_check/mod.rs`](../src-tauri/src/risk_check/mod.rs) / [`src-tauri/src/browser/workspaces.rs`](../src-tauri/src/browser/workspaces.rs) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/risk/RiskAuditMatrix.tsx`](../src/risk/RiskAuditMatrix.tsx) / [`src/risk-model.ts`](../src/risk-model.ts))**
   - **Mihomo DNS Projection Fix**: Updates `yaml_ast.rs` to flag `saw_alias_at_dns` strictly on unresolved aliases (raising `MAX_ALIAS_EXPANSIONS` to `2048` while keeping Billion Laughs node/depth quotas intact) and adds `rcode://` / `dhcp://` handling in `mihomo.rs`, eliminating false "incomplete DNS view" warnings on real Clash Verge configs.
   - **Active-CLI Alignment & Target Switcher**: Defaults Risk Verification to the active CLI proxy channel and adds a top-right read-only target switcher (`[data-risk-target-switcher]`) to inspect the active CLI, warming cards, or saved CLI identities without mutating `browser.active` or interrupting running `claude.exe`.
   - **`withpersona.com` Reliability & Diagnostics**: Extends probe budgets (`8s` connect / `12s` total) with a single `300ms` transient retry and `inquiry.withpersona.com` fallback, serializes the 3 primary probes before low-concurrency (`2`) multi-slot checks, and surfaces exact failure reasons in the UI.
   - **Clean Cluster Auditing**: Filters out orphaned profile directories, stale unbound `legacy` configs, deleted records, and banned identities via symlink-safe `workspaces::read_slot_proxy`, rendering sanitized bilingual labels distinguishing CLI identities from warming slots (`2,729` 1:1 bilingual keys, `0` CJK in `en.yaml`).

### Compatibility & Non-Disruptive Upgrade

- **100% Backward Compatible**: Preserves `BAGAID01`, `.baga`, SQLite `user_version = 3`, account HMAC rules, `CCBaga` browser seed derivation, `s13` continuity, `166×286` cards, Python sole ledger writer, 7-entry `runtime-resources.json`, and fixed MV3 extension ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`, `background.v3.js`).
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.5.0` to `v0.5.1` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Verify `Claude-Local_0.5.1_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.5.1_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
