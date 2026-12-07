<!-- [INPUT]: Verified v0.4.11 tiered per-slot Kill-Switch & acknowledged_purity_ip isolation (TUN global stop, multi-slot slot_alerts map, per-tick exited-slot pruning, warming/baseline consistency & multi-token Browser.session), CLI relay live-TUI zero-overwrite & external-worker/under-threshold 300s deferral root fix (Write-LiveRelayNotice console title, single-Esc, split armed/turn ledger cache, dual-case 8-key proxy lock, UTF-8 statusLine, scoped HandoffScope, orchestrator proxy/concurrency parity & 1–5 maxSameExitConcurrency UI), and multi-port residential proxy/Mihomo upgrades (bidirectional Browser↔SmartRelay sync, credential/HTTP-fallback loopback batch probe with real exit IP/24 clustering, exposed/UDP/shared-group/sub-rules Mihomo audit, and 2–12 custom port dual-hop Clash template generator) atop v0.4.10. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.11 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.11 and SHA256SUMS.txt. -->

# Claude-Local v0.4.11

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-07` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.11` 聚焦 **CLI 自动接力零界面覆写、分级单槽位防泄露断路器、多端口多家宽精准隔离与跨工作区接力交接**，落地三大全栈修复与增强：

1. **CLI 接力实时 TUI 零覆写根治与全链路接力编排升级（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`scripts/claude_quota.py`](../scripts/claude_quota.py) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/mod.rs) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx)）**
   - **彻底根治未达切号条件前在活跃 CLI 输入框刷出英文长串的问题**：
     - 定位到交互式终端下后台循环的 `Write-Host` 会直接向共享 `CONOUT$` 输出缓冲写入提示（如 `External non-Claude worker agent is still running; deferring /exit up to 300s until completion...`），覆写 Ink `> ` 提示行却无法交互编辑；新增 `Write-LiveRelayNotice` 将交互期实时提示全部路由至控制台窗口标题（退出自动还原，重定向/测试模式仍保留文本输出）。
     - 修复 `TurnEndPath` 在核实目标账号是否满足切号门槛前就先行检测外部进程并误报 300s 延后的时序缺陷；拆分 `$lastLedgerArmedEligible` / `$lastLedgerTurnEligible` 缓存避免 `-RequireExplicitTargets` 污染回合末判定；收紧 `Test-HasActiveExternalWorker` 排除 MCP 服务器与普通 Shell 且仅匹配 `claude-local` CLI 子命令（不再误命中含 `Claude-Local` 路径的工作区）。
     - 移除 150ms 双 `Esc` 注入（避免误触 Claude Code `Esc Esc` Rewind），并修复 `/exit` 已发出后的 429 重注状态复位。
   - **代理锁、交接隔离与编排器口径统一**：
     - `claude-relay.ps1` 与 `claude-subagent.ps1` 补全 8 项大小写代理键锁死及直连模式清零，修复 `-p -AutoContinue:$false` 下 `fork_resume` 误触发，并为写模式子代理加上 429 重放保护；`claude_quota.py` `handle_statusline` 切换为显式 UTF-8 二进制 `stdin` 读取防止中文 Windows 编码异常。
     - 统一 Rust `evaluator.rs` 与前端 `smart-relay-model.ts` 的代理回退优先级（`slotProxies > 全局基线 > summary.proxy`）、`reset_harvest` 有限/72h 排序与 `current_spent` 触发类型；修复 `slots.rs` 同身份 CLI+浏览器出口并发重复计数与 TUN 分桶、升级共享槽位资源增量化 `(len, mtime)` 拷贝与陈旧清理，并将非槽位退出等待宽限放宽至 `3s`。
     - 落地按 `(session_id, cwd)` 隔离的 `HandoffScope`（`relay_switch_scoped_in` 与同步更新根/域 JSON 的 `set_handoff_reason_at_in`），并在智能接力设置弹窗开放 `1–5` `同出口最大并发数` 选择器（严守 `108px` 单轴排版）。

2. **分级单槽位防泄露断路器（Kill-Switch）、纯净度免阻断确认与多标签核验隔离（[`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/browser/server.rs`](../src-tauri/src/browser/server.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/warming-cards.tsx`](../src/warming-cards.tsx)）**
   - **单槽位独立告警与分级熔断闭环**：将 `KillSwitchState` 升级为 `global_alert` + 按槽位隔离的 `slot_alerts: BTreeMap<String, SlotKillSwitchAlert>`（保留顶层向后兼容投影），支持对非受限国但存在机房/广播/脏子网风险的出口经显式确认后按 IP 粒度写入 `acknowledged_purity_ip`（仅对该 IP 生效、换 IP 自动失效，支持一键「撤销放行」）；修复 TUN 模式下 `scoped_slot = None` 全局急停、多槽位巡检不再因首个异常 `break` 漏检、全部 5 处浏览器启动点按槽位精准传递名称防止健康槽位 B 误清异常槽位 A 告警，并每轮自动清扫已自退残留槽位避免长期卡死放行按钮。
   - **养号卡、基线一致性与并发核验会话修复**：收紧 `warming.rs` 移除绕过「撤销放行」的 `|| card.exit_baseline` 旁路、在 `lock_current = true` 时拦截受限国家并同步失效缓存与告警；`browser_save` 在确认更换代理但新出口探测超时时同步清空陈旧 `acknowledged_purity_ip` 与 `exit-baseline.json` 并联动养号卡基线，统一复用 `network::exit_purity_risk_reason`；养号卡失配弹窗直接展示后端明确原因；将 `Browser.session` 升级为有界多令牌映射（上限 16），消除多账号并行核验页互相覆盖导致 `410 Gone` 的冲突。

3. **多端口多家宽协同、真实出口聚合探测与 Mihomo 深度防漏审计（[`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/vps.tsx`](../src/vps.tsx)）**
   - **双向代理同步与回环多端口实测聚合**：在「浏览环境」页新增反向「同步到智能接力」按钮、多槽位告警摘要与住宅恢复撤销提示；`risk_check/probe.rs` 在回环去重键纳入凭据哈希、支持仅 HTTP 本地端口的 `socks5:// → http://` 自动回退、提高批量探测上限并报告省略数，并在风控页展示实测 `同出口 IP` 与 `同 /24 网段` 真实聚集告警；`network.rs` 同步归一 `PURITY_CACHE` 回环缓存键。
   - **Mihomo 多端口隔离审计与 2–12 口双跳模板生成器**：`mihomo.rs` 新增监听暴露非回环地址、专属端口开启 `udp: true`、多端口指向同一目标组、全量代理 `sub-rules` 防漏复核（忽略纯直连子规则、兼容 `SUB-RULE,(IN-NAME,...)`、带引号 `MATCH` 与 `DESTINATION-PORT,443`）、`dns.ipv6: true` 与 `respect-rules + prefer-h3` 冲突审计；独立抽出 [`src/risk-clash-template.ts`](../src/risk-clash-template.ts) 并升级「网络环境」多端口 Clash 弹窗——支持 `2–12` 个自定义非连续端口、一键导入当前已绑定槽位端口、重复/冲突校验、完整域名齐平及可选 `fallback + dialer-proxy + keep-alive-idle: 30` 双跳骨架（双语词库同步扩至 `2,660` 键 1:1 对齐，英文值零 CJK）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 兼容参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.10` 直接升级至 `v0.4.11`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.11_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.11`** focuses on **zero-overwrite interactive CLI relay UX, tiered per-slot Kill-Switch isolation, multi-port residential proxy auditing, and scoped cross-workspace handoffs**:

1. **Root-Cause Fix for Live CLI TUI Prompt Overwrite & Full-Stack Relay Orchestration Upgrades ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`scripts/claude_quota.py`](../scripts/claude_quota.py) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/mod.rs) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx))**
   - **Eliminates Live CLI Input Overwrite & Premature 300s Deferral Notices**:
     - Introduces `Write-LiveRelayNotice` to eliminate all 7 interactive-TUI `Write-Host` calls that wrote directly to the shared `CONOUT$` buffer over Ink's `> ` prompt (such as `External non-Claude worker agent is still running; deferring /exit up to 300s until completion...`), routing live notices cleanly to the console window title (restored on exit while keeping text output when redirected or in fast test mode).
     - Fixes `TurnEndPath` checking external workers before verifying actual switch eligibility; splits `$lastLedgerArmedEligible` / `$lastLedgerTurnEligible` cache state so `-RequireExplicitTargets` polling never corrupts turn-end checks; tightens `Test-HasActiveExternalWorker` to exclude MCP servers/plain shells and match only `claude-local` CLI subcommands (not workspace paths containing `Claude-Local`).
     - Removes 150ms double-`Esc` injection (preventing accidental Claude Code Rewind) and resets 429 re-injection state cleanly after `/exit` is sent.
   - **Proxy Lock, Scoped Handoff & Orchestrator Parity**:
     - Covers all 8 upper/lower proxy keys plus direct-mode clearing in both PS1 wrappers, fixes `fork_resume` under `-p -AutoContinue:$false`, guards write-mode 429 replay in `claude-subagent.ps1`, and switches `claude_quota.py` `handle_statusline` to explicit UTF-8 binary `stdin`.
     - Aligns Rust `evaluator.rs` and TypeScript `smart-relay-model.ts` proxy fallback priority (`slotProxies > global baseline > summary.proxy`), finite/72h `reset_harvest` ranking, and `current_spent` trigger kind; fixes `slots.rs` same-identity CLI+browser exit double-counting and TUN buckets, upgrades shared slot resource copy to incremental `(len, mtime)` with stale pruning, and extends `poll_until_non_slot_stopped` grace to `3s`.
     - Wires `(session_id, cwd)`-scoped `HandoffScope` (`relay_switch_scoped_in` + `set_handoff_reason_at_in` updating both root and scoped JSON) and exposes a `1–5` `maxSameExitConcurrency` selector in `SmartRelayModal.tsx` (preserving the `108px` single-axis grid).

2. **Tiered Per-Slot Browser Kill-Switch, Purity Ack Isolation & Multi-Token Verification Sessions ([`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/browser/server.rs`](../src-tauri/src/browser/server.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src/browser.tsx`](../src/browser.tsx) / [`src/warming-cards.tsx`](../src/warming-cards.tsx))**
   - **Per-Slot Alert Isolation & Tiered Enforcement**: Upgrades `KillSwitchState` to `global_alert` + `slot_alerts: BTreeMap<String, SlotKillSwitchAlert>` (with backward-compatible top-level projection) and per-IP `acknowledged_purity_ip` overrides for non-restricted-country purity warnings (invalidated automatically when the exit IP changes, with one-click revoke); fixes TUN global stops (`scoped_slot = None`), removes early `break;` in multi-slot monitoring, passes explicit slot names at all 5 browser spawn sites so launching healthy slot B never clears slot A alerts, and prunes self-exited residual slots each tick so UI recovery stays unblocked.
   - **Warming/Baseline Consistency & Concurrent Verification Tabs**: Removes the `|| card.exit_baseline` bypass of browser purity revocation in `warming.rs`, blocks unsupported countries under `lock_current = true`, invalidates caches/alerts, clears stale `acknowledged_purity_ip` and `exit-baseline.json` in `browser_save` on confirmed proxy-change probe timeouts, unifies purity checks via `network::exit_purity_risk_reason`, renders backend `res.message` in `warming-cards.tsx`, and upgrades `Browser.session` to a bounded multi-token map (cap 16) eliminating `410 Gone` collisions across concurrent verification tabs.

3. **Bidirectional Multi-Port Proxy Sync, Real-Exit Clustering Probe & Deep Mihomo Isolation Audit ([`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-clash-template.ts`](../src/risk-clash-template.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/vps.tsx`](../src/vps.tsx))**
   - **Reverse Sync & Loopback Batch-Probe Hardening**: Adds a reverse **Sync to Smart Relay** action, multi-slot alert summary, and residential-recovered revoke hint in `browser.tsx`; hardens `risk_check/probe.rs` with credential-hashed loopback dedup keys, automatic `socks5:// -> http://` fallback for HTTP-only local ports, raised probe cap with omitted-count reporting, and real exit `same_ip` / `same_subnet24` cluster warnings in `risk-verification.tsx`, while normalizing `PURITY_CACHE` loopback keys in `network.rs`.
   - **Mihomo Multi-Port Isolation Audit & 2–12 Port Dual-Hop Template Generator**: Extends `mihomo.rs` to detect non-loopback exposed listeners, UDP-enabled dedicated listeners, shared downstream groups across multiple ports, full proxy `sub-rules` leak coverage (ignoring direct-only sub-rules and supporting `SUB-RULE,(IN-NAME,...)`, quoted `MATCH`, and `DESTINATION-PORT,443`), `dns.ipv6: true`, and `respect-rules + prefer-h3` conflicts; extracts [`src/risk-clash-template.ts`](../src/risk-clash-template.ts) and upgrades the Network page Clash generator for `2–12` custom non-contiguous ports, one-click bound slot import, conflict validation, complete domain parity, and optional `fallback + dialer-proxy + keep-alive-idle: 30` dual-hop skeletons (`2,660` 1:1 bilingual keys, `0` CJK in English values).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.10` to `v0.4.11` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.11_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.11_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
