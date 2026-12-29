<!--
[INPUT]: Independent Windows x64 product, retained CCBaga/MIT attribution, 0.5.1 post-0.5.0 regression fix & UX upgrade patch (unlayered CSS cascade restoring --font-sans/--font-mono/--shadow-* typography/KPI/badge proportions & softened sidebar focus rings across light/dark themes; active-CLI-first fail-closed Claude service connectivity routing with loopback TCP preflight, 10s/15s dual-hop budgets, 120ms stagger, single transient retry & channel/port display; Mihomo YAML dns anchor-alias & rcode:///dhcp:// fixes, active-CLI-aligned Risk target switcher without mutating browser.active, withpersona.com 8s/12s retry + inquiry.withpersona.com fallback with exact error reporting, and filtered active-only cluster auditing with sanitized CLI/warming labels across 2,729 bilingual keys), atop 0.5.0 full-stack Phase 1-5 architecture, anti-ban, native CLI relay & harness milestone (7 SSOT spec/*.json + 3 zero-dep generators across Rust/TS/PS1/Python + 112 typed IPC bindings + 2,717 typed i18n keys + sole src/ipc/client.ts gateway + build.rs dist freshness + dual-lane lock_rank.rs; pure-Rust YAML 1.2 AST mihomo.rs + native Win32 GetAdaptersAddresses + SMHNR/DPAPI read-only audits + SwitchTx<S> Typestate + ImmediateWriteTx + VaultUnitOfWork + browser/network/ 4-module split + pure KillSwitchFsm + BrowserLauncher/PendingLaunchGuard + RFC 9112 loopback_http.rs + MV3 v3.0.0 background.v3.js; headless --sentinel-hook/~5ms & --relay-engine + cr -Status 5m Prompt Cache + O(1) streaming usage.rs + SQLite-pushed usage_logs.rs; 4 god-TSX decompositions + full CSS @layer reducing !important 84->3; executable feature-map.json 112/112 + headless --driver/--driver-http E2E + 6-process ledger stress + 4 TLA+ specs + 5 pstack skills), atop 0.4.20 full-stack Phase 0 security, concurrency, anti-ban & CI harness hardening (atomic `Store::switch` `proxy_baseline` + 13 `IMMEDIATE` transactions + RAII `Cleaner` guards + zero `PROCESS_VM_READ` + PID-reuse `created` ancestry + 64 MiB archive spillover + live Floating HUD ban projection, empty-proxy `!tun_active` exit preflight + virtual-adapter-first TUN detection + zero-allowlist project hook / CVE-2025-59536 / CVE-2026-21852 / `.mcp.json` / OS OTel / MSIX Desktop audits + fast `probe_country_fast` Kill-Switch recovery + Mihomo `MATCH` short-circuit & DoH `#Group&h3=true`, Python fail-closed `.corrupt.<ts>` ledger isolation + `fork-ignore-sessions.json` double-count elimination + `relay-live` `FILETIME` guard + 22-key subagent parity + PS 5.1/7 script compatibility, frontend race/privacy/pricing parity across 2,717 bilingual keys, and stdlib `scripts/ci_guard.py` + CI `clippy -D warnings` + archived slim `HANDOFF.md`), atop 0.4.19 zero-env relay-live PID IPC (eliminating CLAUDE_LOCAL_RELAY_* env vars via %APPDATA%\ai.local.claude-local\relay-live\relay-<pid>.json + Win32 CreateToolhelp32Snapshot ancestor PID lookup), silent feedback survey/command suppression (CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY=1 & DISABLE_FEEDBACK_COMMAND=1), and 3 new anti-ban risk audits (Clash default port 7890 exposure, Claude Desktop / umber_finch co-installation risk, and OpenTelemetry / 1P telemetry exposure across env & settings), atop 0.4.18 Banned/Archived Account Management Zone (sidecar banned_identities.json + full-stack hard isolation + 100% usage/log retention + warming promotion dual-proxy display), removal of intrusive residential/ASN purity Kill-Switch & waive banners (retaining fatal TUN/country protection), post-v0.4.17 anti-ban & relay hardening (auth_failure quarantine, same-exit fork_resume hard block, clean_handoff 3.0 / fork_resume 3.0, 12x /exit background-agent modal fix, prompt/memory self-incrimination & non-English system locale audits, intercom.com/sentry.dev routing), and 2026 open-source security/routing P0 hardening (CLI PS 5.1 DefaultWebProxy & non-blocking telemetry isolation, sing-box v1.11-1.13+ & Shadowrocket always-real-ip & Mihomo modelcontextprotocol.io/NCSI/NTP/IPv6 CIDR upgrades, CVE-2025-59536/CVE-2026-21852 supply-chain audits, Windows dual-stack global IPv6 & IPv6 DNS leak detection, cleaner_config 8-key alignment + unconditional remote-settings.json cleanup, and subagent CLAUDE_CODE_DISABLE_CRON=1 default), atop 0.4.17 CLI Smart Relay failure & hook-spam root-cause fixes, zero-extra-turn enriched inline clean_handoff 2.0 & cryptographically scrubbed fork_resume 2.0, Smart Relay / Auto-Wakeup / statusLine optimization & healthy outgoing backup preservation, panoramic risk-audit blind-spot elimination, 15s coalesced PURITY_CACHE + lock-free Kill-Switch probe_fresh, and cross-stack single-source routing/NO_PROXY deduplication, atop 0.4.16 post-release adversarial security & correctness hardening (strict slot/subagent bypassPermissions decoupling from skipDangerousModePermissionPrompt, -ReadOnly --strict-mcp-config external MCP write isolation, deep permissions/hooks slot merge & benign env value validation + child env scrubbing, zero-metacharacter argv tokenizer for trusted local guard hooks, 4-engine 30-domain + parent-domain + bare IPv6 ::1 NO_PROXY parity, pre-launch cross-account --resume/--fork-session stripping & cmd.exe-safe inline --agents prompt, composite acct: key cleanroom isolation, and 4-client mobile KYC DNS/domain/STUN/UDP-5349 parity), atop 0.4.15 Claude Code v2.1.357 cleanroom cross-account cache isolation & isolated subagent slot execution/permission parity, headless subagent opt-in bypassPermissions & clean_handoff --add-dir checkpoint authorization, expanded 2026-12 Claude/KYC/anti-fraud routing catalog & official Anthropic AS399358 IPv4 CIDRs (160.79.104.0/21, 153.61.208.0/20, 153.61.224.0/22; excluding shared GCP 34.8.0.0/16), 30-domain 1:1 NO_PROXY guard parity, and trusted local guard hook risk-audit decoupling, atop 0.4.14 CLI relay oversized-JSONL freeze elimination & subagent/handoff streaming hardening (adaptive bounded FileStream-seek JSONL tail reading replacing Get-Content -Tail, O(N) anchored redaction regexes with MaxLen pre-capping across PS 5.1/7, deduplicated continued-in subagent classification, verified-native-handoff zero-rescan fast path, mtime/length-cached live 2s polling, Claude Code 2.1.354 3-phase Base64 PowerShell AST sidecar exclusion, streaming O(1)-memory subagent failover guards & dead-code pruning, and Rust handoff.rs 256 KiB -> 4 MiB adaptive tail expansion), atop 0.4.13 Claude Code 2.1.354 cleanroom cross-account cache isolation hardening (9 new privacy/passes/window/credit keys, per-slot `clientDataCacheSlots` org pruning, `cachedGrowthBookFeaturesAt` purge, array-form model cache filtering & 1:1 native/frontend SmartRelay CLI model alias canonicalization), atop 0.4.12 full-stack Claude Opus 5.6 (claude-opus-5-6) & Claude Sonnet 5.6 (claude-sonnet-5-6) synchronization across Smart Relay, Settings, native CLI orchestrator (seamless 5.5 -> 5.6 canonicalization), Usage Analytics, Request Logs, passive/local quota pricing, 5h Auto-Wakeup fallback & cleanroom cache isolation, atop 0.4.11 tiered per-slot Kill-Switch & acknowledged_purity_ip isolation (TUN global stop, multi-slot alert map, exited-slot pruning, warming/baseline consistency & multi-token Browser.session), CLI relay live-TUI zero-overwrite & external-worker/under-threshold 300s deferral root fix (Write-LiveRelayNotice console title, single-Esc, split armed/turn ledger cache, dual-case 8-key proxy lock, UTF-8 statusLine, scoped HandoffScope, orchestrator parity & 1–5 maxSameExitConcurrency UI), and multi-port residential proxy/Mihomo upgrades (bidirectional Browser↔SmartRelay sync, credential/HTTP-fallback loopback batch probe with real exit IP/24 clustering, exposed/UDP/shared-group/sub-rules Mihomo audit, and 2–12 custom port dual-hop Clash template generator), atop 0.4.10 multi-source IP purity consensus (broadcast/Tier-1/IPXO lease/subnet proxy detection), high-priority CLI `--settings` multi-port proxy lock & unified `store.rs` alignment, Mihomo `sub-rules:`/`listeners[].rule` parser + TUN `REJECT-DROP` multi-port template, persistent `exit-baseline.json` migration guard, and panoramic Risk Verification (multi-slot purity, remote EDNS check, project `.claude/settings` conflict scan), atop 0.4.9 CLI relay sentinel UTF-8 binary stdin / explicit hook-event isolation / fail-safe JSON parse fix, P0+P1 multi-port per-account proxy architecture (`proxy_baseline` fallback, stripped `slotProxies["current"]`, browser-to-CLI inheritance & bidirectional sync, active CLI apply), Mihomo multi-port dedicated listener & `tun:` indented-sequence parsing, and rotating `deploy-local.ps1` backups, atop 0.4.8 versioned MV3 Service Worker (`background.v2.js`) fixing Chromium 148 `ScriptCache` freeze on existing profiles, `profile.rs` `CACHE` fix, isolated `deploy-local.ps1` extension cleanup, content-hashed `quota_bridge_revision`, zero-write `/bridge-diagnostic` fast-fail, 5s optional sync timeouts, strict zero-extension OAuth isolation + official manual code callback allowlist, and legacy `native_graphics: false` one-click restore, atop 0.4.7 companion browser /duet ECH GREASE & login attestation fixes, MV3 SPA /new#settings/usage + cf-mitigated detection + v2 quota fallbacks, first-class manual reset-card calibration, and full-chain CLI relay/handoff/subagent context desensitization, atop 0.4.6 sub-second claude.ai launch pipeline, 2-button QuotaDetailsModal & 10-page UI unification, and 6-domain multi-account / companion browser security hardening, atop 0.4.5 Request Logs full-stack overhaul & mid-response stream-drop resilience, atop 0.4.4 per-request Request Logs workspace & companion browser anti-leak / 30s datacenter Kill-Switch hardening, atop 0.4.3 5-provider resilient exit verification, 0.4.2 zero-warning Rust cleanup & modular splits, 0.4.1 CLI-browser exit sync & cooldown convergence, 0.4.0 proactive 2-stage threshold auto-relay & Sift/Yoti/KYC audit, 0.3.7 Strategy A1 reset_harvest & modular --orchestrate CLI relay, 0.3.6 workbench overhaul, 0.3.5 UI De-AI unification across all 9 pages, 0.3.3 kernel-handle CLI liveness & zero-residue rollback, 0.3.2 five-core-area polish, 0.3.1 Usage Analytics 2.1, and 0.3.0 cleanroom/Smart Relay 2.0/HUD 2.0 foundation.
[OUTPUT]: Bilingual-linked flagship project presentation foregrounding anti-ban engineering, isolated Fingerprint Chromium, KYC/WebRTC/DNS/IPv6 protection, zero-kill encrypted vault switching, full-lifecycle warming cards, and 2x Usage Analytics.
[POS]: Primary repository introduction (Simplified Chinese default, linked to README_EN.md).
[PROTOCOL]: Keep private data, format compatibility and distribution boundaries in linked project documents.
-->

<div align="center">

<img src="assets/claude-local-mark.svg" width="84" height="84" alt="Claude-Local Logo" />

# Claude-Local

**面向 Windows 10 / 11 x64 的 Claude 多账号全链路防关联工作台：硬件级指纹隔离伴生浏览器 · 跨域 KYC / WebRTC / DNS / IPv6 防泄露工程 · 零强杀净室加密切号 · 全生命周期 Free 养号与智能接力 · 2× 高清用量价值分析**

基于开源项目 [CCBaga](https://github.com/liseami/CCBaga)（[@liseami](https://github.com/liseami)）二次开发并独立维护，保留原贡献者版权与 [MIT 许可](LICENSE) · 纯本地单机优先（Local-First） · 零云端凭据托管 · 绝不强杀运行中的 `claude.exe`

[![Latest Release](https://img.shields.io/badge/Release-v0.5.1-d97757?style=flat-square)](https://github.com/yq04/Claude-Local/releases/tag/v0.5.1)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4?style=flat-square)](https://github.com/yq04/Claude-Local/releases)
[![Tech Stack](https://img.shields.io/badge/Stack-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React%2019%20%C2%B7%20Python-2b3137?style=flat-square)](docs/DEVELOPMENT.md)
[![License](https://img.shields.io/badge/License-MIT-2ea44f?style=flat-square)](LICENSE)
[![Lineage](https://img.shields.io/badge/Derived%20from-CCBaga-6f42c1?style=flat-square)](docs/PROJECT_ORIGIN.md)

<p>
  <strong>🌐 语言 / Language：</strong>
  <strong>🇨🇳 简体中文（当前）</strong> · <a href="README_EN.md"><strong>🇺🇸 English</strong></a>
</p>

<p>
  <a href="https://github.com/yq04/Claude-Local/releases/download/v0.5.1/Claude-Local_0.5.1_x64-setup.exe"><strong>⬇️ 下载 v0.5.1 安装包 (Windows x64)</strong></a>
  ·
  <a href="https://github.com/yq04/Claude-Local/releases/tag/v0.5.1"><strong>✨ v0.5.1 Release 页面</strong></a>
  ·
  <a href="#-为什么选择-claude-local直击多账号风控四大痛点"><strong>🔥 四大防封壁垒</strong></a>
  ·
  <a href="#️-核心架构与界面全览"><strong>🖼️ 核心功能全览</strong></a>
  ·
  <a href="#-架构设计与数据安全边界"><strong>🛡️ 安全边界</strong></a>
</p>

</div>

---

## 📖 目录

- [🔥 为什么选择 Claude-Local？（直击多账号风控四大痛点）](#-为什么选择-claude-local直击多账号风控四大痛点)
- [✨ 八大核心能力矩阵](#-八大核心能力矩阵)
- [🖼️ 核心架构与界面全览](#️-核心架构与界面全览)
  - [1. 硬件级自洽的防关联伴生浏览器、20 项真机探针与断流急停（Kill-Switch）](#1-硬件级自洽的防关联伴生浏览器20-项真机探针与断流急停kill-switch)
  - [2. 跨域风控 / Persona KYC 核验、一键 Clash 防漏覆写与手机小火箭同源桥接](#2-跨域风控--persona-kyc-核验一键-clash-防漏覆写与手机小火箭同源桥接)
  - [3. 多身份加密保险库、跨账号四维消毒与全生命周期 Free 养号专区](#3-多身份加密保险库跨账号四维消毒与全生命周期-free-养号专区)
  - [4. 电脑/网络环境对齐、多账号智能接力与进程内 5h 自动续杯](#4-电脑网络环境对齐多账号智能接力与进程内-5h-自动续杯)
  - [5. 配套效率看板：桌面额度小窗（HUD）与本地用量价值分析](#5-配套效率看板桌面额度小窗hud与本地用量价值分析)
- [🧬 与 CCBaga 的来源关系与独立演进](#-与-ccbaga-的来源关系与独立演进)
- [📦 获取、安装与版本记录](#-获取安装与版本记录)
- [⚙️ 运行前置条件与源码构建](#️-运行前置条件与源码构建)
- [🛡️ 架构设计与数据安全边界](#️-架构设计与数据安全边界)
- [🔧 已知局限与常见问题排障](#-已知局限与常见问题排障)
- [🤝 参与贡献、开源许可与致谢](#-参与贡献开源许可与致谢)

---

## 🔥 为什么选择 Claude-Local？（直击多账号风控四大痛点）

在 Windows 桌面端同时维护多个 **Claude Code CLI** 与 **Claude Pro / Max / 待转正 Free** 账号时，绝大多数封号并非因为“额度用多了”，而是栽在 **跨域名出口分裂、底层网络泄露、劣质指纹伪装穿帮、以及切号本地残留污染** 四大隐蔽陷阱上。Claude-Local 从底层工程上逐一闭环解决：

| 真实风控痛点 | 传统做法为何频繁翻车 | Claude-Local 的系统级解决方案 |
| :--- | :--- | :--- |
| **1. 主站、Persona KYC、Stripe 绑卡与 Sentry 遥测出口分裂** | 代理规则只写了 `claude.ai`，结果触发 Persona 实名认证（`withpersona.com`）、Stripe 3DS 支付（`stripe.network`）或前端 Sentry 遥测（`sentry.io`）时走了直连或机场机房节点；或者拿手机用蜂窝流量/异地节点扫电脑上的 KYC 二维码，秒触发欺诈封号。 | **跨域同源核验 + 桌面/手机双端家宽桥接**：内置 `claude.ai` 与 `withpersona.com` 真实出口一致性实测；提供一键 **Clash/Mihomo 全局防漏覆写 YAML**（覆盖 Claude / Persona / Stripe / Sentry / WorkOS / Cloudflare 全域名同路锁死 + `ipv6: false` 防双栈旁路）；内置 **手机小火箭（Shadowrocket）同源家宽扫码桥接**，让手机与电脑 100% 共用同一静态住宅 IP 完成 KYC。 |
| **2. WebRTC STUN 穿透、Windows 双网卡明文 DNS 抢答与语言头穿帮** | 即使开了系统代理或普通 TUN，Windows 多宿主智能名称解析（SMHNR）仍会从物理网卡抢发明文 DNS；WebRTC 会探测物理网卡局域网/公网 IPv6；浏览器请求头残留 `en-US,zh-CN;q=0.9` 直接暴露真实区域。 | **内核三重强锁 + 严格路由体检 + 语言子标签净化**：伴生浏览器自动向每个资料写入 Google 官方 `WebRTC Network Limiter` 同款三重策略（禁非代理 UDP + 禁多路由枚举）与 `dns_prefetching.enabled = false`；规范注入 `--accept-lang=en-US,en` 杜绝中文子标签残留；自动审计本机 `tun.strict-route: true` 与远程加密 DoH。 |
| **3. 劣质防关联插件“假面具”硬件特征自相矛盾** | 普通反指纹插件强行把 UA 改成 macOS 或随机向 Canvas 涂抹噪点，但底层 `navigator.platform` 仍是 `Win32`、WebGL 仍暴露 `Direct3D11`、CPU 核数在 Worker 线程不一致，被 Cloudflare Turnstile 直接判定为高危脚本环境。 | **Fingerprint Chromium 硬件级自洽 + 按需防泄露断路器（Kill-Switch）**：每个身份/养号卡独占 `profile/` 目录与 32 位确定性种子；主线程、High-Entropy UA-CH、CPU 核数与真实 D3D11/WebGL 显卡渲染 100% 自洽；内置 **20 项真机探针（含 Canvas 2D FNV-1a 像素哈希与同 IP 机房分类）**；当检测到系统 TUN 掉线（5s）或出口国家漂移（60s）时，**Kill-Switch 自动保护性关闭浏览器**，阻断直连裸奔。 |
| **4. CLI 切号残留污染与强杀进程丢代码** | 直接替换 `.claude.json` 或用网关半途热换 Token，导致旧账号的设备 ID、缓存路径、组织 UUID 以及 `.jsonl` 会话中旧账号加密的 `thinking` 签名直接发给新账号，引发同人多号关联连坐。 | **零强杀进程锁 + 1,500+ 行跨账号四维消毒引擎**：切号前强制检查运行中的 `claude.exe`（绝不强杀终端会话），在加密 SQLite + `BAGAID01`（Zstd + AES-256-GCM）归档间执行原子切换，并自动对跨账号缓存、代理、仓库路径与历史会话签名执行四维消毒。 |

---

## ✨ 八大核心能力矩阵

**v0.3.0 最新亮点**：全链路对标 6 大开源多账号工具（`magpie` / `cc-switch` / `claude-swap` / `orca` / `Antigravity-Manager` / `cockpit-tools`），实现 **Claude Code v2.1.309~2.1.318 净室隔离与三锁协议（7 凭据键 + 25 账号缓存键 + `1p_failed_events` 遥测清扫 + `statsig` 净室重建 + 8 类锁文件/孤儿会话清理）**、**OAuth 授权 URL 零泄露剪贴板直投伴生浏览器**、**CLI 遥测护盾与 MCP 供应链安全审计（含本机/项目级 MCP 版本锁定与 Windows 裸命令检测）**、**智能接力 2.0（防乒乓动态阈值、429 冷却监狱、单向不回跳锁、WeekLow 周末冲刺晋升与真实小数百分比 `99.9%`）**、**悬浮窗 2.0（接力备选胶囊、时间消耗步调与 24h 周初静默、快捷键缩放）** 及 **三段式净室切换管线与 5h 续杯锚点核验**。[完整发布说明](docs/RELEASE_NOTES_0.3.0.md)。

现有全库 `.clbackup` 备份与「复制跨机防关联交接卡」保留；单身份加密导入/导出及 `.bagapack` 跨机身份包方案已取消，交接卡仅复制环境说明。环境核验不保证账号不受风控。

| 核心支柱 | 工程实现与能力亮点 |
| :--- | :--- |
| **🌐 指纹隔离伴生浏览器与 20 项防封实测** | 每身份与养号卡独占 Chromium 资料目录与确定性种子；内置 **WebRTC 三重强锁、禁 DNS 预取、语言子标签净化、D3D11/WebGL/CPU/UA-CH 硬件自洽、Canvas 2D FNV-1a 像素哈希与 WebAudio 实测、同 IP 机房（Hosting）分类核验**；**`v0.2.5` 支持关闭浏览器或跨菜单切页后按 `(槽位, 配置)` 自动保留 10 项核验绿勾与机器出口结果**。 |
| **⚡ 伴生浏览器防泄露断路器（Kill-Switch）** | 按需激活（无受管浏览器运行时零开销）：后台以 **5s 周期监测系统 TUN 虚拟网卡掉线**、**60s 周期监测出口国家漂移**；一旦异常立即优雅关闭全部受管伴生浏览器并点亮托盘/横幅红色告警，恢复网络后一键重开，**全程绝不中断正在运行的 `claude.exe` 终端会话**。 |
| **🛡️ 跨域 KYC 核验、桌面 Clash 覆写与手机扫码桥接** | 第 1 步进页自动审计本机远程 DNS 锁、`strict-route` 与 KYC 分流配置，第 2 步实测比对 `claude.ai` 与 `withpersona.com` 真实出口 IP 及家宽属性；提供 **桌面端一键 Clash/Mihomo 防漏覆写 YAML（含 `ipv6: false`、封锁 STUN/QUIC/Fake-IP、`:7899` 独立监听与全域名同源规则）** 及 **手机小火箭（Shadowrocket / Clash Mi / Stash / sing-box）双栏扫码桥接**。 |
| **🔐 多身份加密保险库与跨账号四维消毒** | 100% 兼容 `BAGAID01` / `.baga`（Zstandard + AES-256-GCM）与 SQLite `user_version = 3`；切号前执行 `claude.exe` 进程锁保护，自动清理跨账号缓存、代理配置、项目路径与 `.jsonl` 历史签名残留；支持涵盖 **加密身份库 + 浏览器种子 + 养号卡片 + 手动订阅记录** 的全链路 `.clbackup` 口令加密备份与隔离救援恢复。 |
| **🌱 Free 养号卡片专区与全生命周期守护** | 独立于 CLI 正式身份库的 **Free 养号专区**（支持 `待注册 → 已过 KYC → Free 养号中 → Pro 待转正` 四阶段与自然日 `Day N` 追踪）；首次实测通过自动锁定常驻国家与 IANA 时区，后续打开前若检测到跨国或同国跨时区漂移自动弹窗拦截；内置阶段化防封 SOP 指南，升级 Pro 后一键零重绑无损转正为 CLI 身份。 |
| **🔀 多账号智能接力与轮换（Smart Relay）** | 借鉴 [magpie](https://github.com/yetone/magpie) 的顺位评估模型（默认关闭，按需开启）；支持 **智能（三级余量池 + 最快重置优先）/ 按顺序 / 轮流 / 余量优先 / 重置前用完** 五大策略、限流顺位保持或沉底、首选主力号滞回恢复提醒与一键安全切号接力。 |
| **⏱️ 进程内原生 5h 自动续杯调度** | 由 Rust 进程内唯一调度器驱动，支持自定义生效时段（如 `08:00–23:00`）、主力号阈值预热与逐账号阶梯退避；严格校验服务端 `new_5h_confirmed` 窗口锚点，不注册任何 Windows 后台服务或计划任务，退出软件即刻停止。 |
| **🖥️ 桌面额度小窗（HUD）与本地用量价值分析** | 配套提供三态桌面悬浮小窗（展开 / 紧凑 / 侧边磁吸自动隐藏胶囊，展示 5h/7d 剩余额度、耗尽预估 ETA、近 10 分钟 `tok/m` 速率与真实 5h 四类 Token 缓存命中率）及本地去重账本仪表盘（按官方 API 单价折算美元等效花费 `$`、缓存节省 `$` 与模型/Effort 分布）。 |

---

## 🖼️ 核心架构与界面全览

> **截图版本与隐私说明**：界面截图采集自隔离环境下的真实前端，账号、组织、用量与 CLI 版本均为**合成演示数据**；邮箱仅使用保留域名 `@example.invalid` 并启用隐私遮罩，不含任何真实凭据、代理地址或个人路径。最新 `v0.2.6` 增强详见上方亮点与 [0.2.6 发布说明](docs/RELEASE_NOTES_0.2.6.md)；下方截图沿用历史版本示意。

### 1. 硬件级自洽的防关联伴生浏览器、20 项真机探针与断流急停（Kill-Switch）

![Claude-Local 浏览环境](docs/screenshots/0.2.0/browser-environment.png)

- **双上下文清晰归属与按需启动**：顶栏明确区分「当前 CLI 身份」与「已选浏览器资料（CLI 身份或养号卡）」，支持一键「重新打开实测页」、「正常退出浏览器」与「返回当前 CLI 浏览器并核验」；日常启动主程序绝不后台自启浏览器。
- **10 大类 / 20 项硬件与网络深度核验（`v0.2.5` 升级）**：
  - **网络与出口层**：核验目标地区网络出口、浏览器与机器出口 IP 一致性、同 IP 机房（Hosting）/ ISP 住宅属性分类（`api.ipquery.io` 词边界精准识别）、以及分阶段无 STUN WebRTC 本地候选观察。
  - **区域与时钟层**：核验网页 IANA 时区、出口时区与本机系统时区三方对齐，验证 `Intl` 时区偏移与本地时钟一致性，核验网页语言列表纯净度（`--accept-lang=en-US,en` 无次选中文残留）与地理位置权限关闭（`denied`）。
  - **硬件与反自动化层**：核验本机与网页上报的操作系统内核版本及 CPU 逻辑核数一致性、Chromium 引擎版本、`navigator.webdriver = false` 隐藏状态、真实 D3D11/ANGLE 硬件显卡渲染器（拦截 `SwiftShader` 等软件光栅化）、桌面端 UA-CH 与屏幕色深（`≥24-bit`），以及 **Canvas 2D FNV-1a 真实像素指纹哈希（`Canvas #xxxxxxxx`）与 `OfflineAudioContext` 音频节点图实测**。
- **跨菜单与关窗自动保留实测结果（`v0.2.5` 新增）**：实测通过后，即使关闭伴生浏览器、切换左侧菜单页面或执行日常图片/脚本缓存清理，10 项绿勾（`✓ 检测通过`）与机器出口结果依然按 `(槽位, 配置)` 完整保留，仅在修改指纹设置、深度重置资料或触发断路器时自动失效。
- **按需无阻断防泄露断路器（Kill-Switch）**：当受管浏览器运行期间检测到系统 TUN 虚拟网卡断开（连续 2 次 · 5s 周期）或机器出口国家偏离锁定国家（60s 周期）时，立即优雅关闭受管浏览器并弹出醒目告警横幅，**全程绝不中断正在运行的 `claude.exe` 会话**。

---

### 2. 跨域风控 / Persona KYC 核验、一键 Clash 防漏覆写与手机小火箭同源桥接

| 快速配置（四卡独立状态读取与工作区导流） | 网络环境（四大官方域名只读并发探针与链式家宽 AI 提示词） |
| :---: | :---: |
| ![Claude-Local 快速配置](docs/screenshots/0.2.0/quick-setup.png) | ![Claude-Local 网络环境](docs/screenshots/0.2.0/network-environment.png) |

- **「风控验证」两步闭环体检**：
  - **第 1 步 · 本机静态防漏配置（进页自动检查）**：自动扫描浏览器远程 DNS 锁（`socks5h` / `--host-resolver-rules`）、Mihomo 运行期 `tun.strict-route: true` + 远程加密 DoH，以及 `claude.ai` / `withpersona.com` / `:7899` 独立监听规则（支持识别 `rules`、`prepend-rules` 与 `append-rules`）；若 `strict-route` 未开启，提供一键「修复 Strict-Route」分层向导与原位复核。
  - **第 2 步 · 跨域真实出口与家宽属性实测**：一键并发实测 `claude.ai` 主站链路与 `withpersona.com` KYC 链路的真实出口 IP、国家、ASN 及机房/住宅属性，确保登录、绑卡与实名认证 100% 走同一静态住宅 IP。
- **桌面端 Clash Verge / Mihomo 一键防漏覆写配置（`.yaml`，`v0.2.5` 增强）**：
  - 点击「查看一键覆写配置 (.yaml)」或「复制覆写配置 (.yaml)」，直接生成可粘贴至 Clash Verge 全局扩展覆写（Merge）的完整配置：
    1. **封死双栈 IPv6 旁路**：显式设置顶层 `ipv6: false` 与 `dns.ipv6: false`，防止校园网/双栈宽带下 IPv6 流量绕过纯 IPv4 静态家宽；
    2. **阻断 WebRTC STUN/TURN、QUIC 与 Fake-IP 泄露**：强制拦截 `UDP 443`、`UDP 3478/19302/5349`、`DOMAIN-KEYWORD,stun` 与 `198.18.0.0/15`；
    3. **全量关联域名同源锁死**：将 `claude.ai`、`claude.com`、`anthropic.com`、`withpersona.com`、`persona.org`、`stripe.com`、`stripe.network`、`sentry.io`、`workos.com`、`authkit.app`、`challenges.cloudflare.com`、`statsig.com`、`intercom.io` 及出口核验域统一绑定至同一静态家宽出口与 `:7899` 纯 TCP 监听端口。
- **手机端小火箭（Shadowrocket）同住宅出口双栏扫码桥接**：
  - 当网页弹出 Persona 扫码拍照认证时，支持「局域网同住宅桥接」与「独立直连前置代理链」两种模式；支持直接粘贴完整 SOCKS5 代理串自动拆解主机/端口/账号/密码，在内存中生成离线二维码，确保手机与电脑共用同一静态家宽 IP。
- **「电脑环境」与「网络环境」一键协同**：
  - **电脑环境**：一键将 Windows 系统时区、首选语言（`en-US`）、区域格式（`en_US`）及系统定位服务关闭状态对齐至目标出口地区，所有系统修改均保存快照并支持一键还原；内置 Claude Code CLI 版本检查与四维残留精细清理。
  - **网络环境**：对 `claude.ai`、`api.anthropic.com`、`console.anthropic.com` 与安装包域执行只读并发探测，并提供针对「机场节点 + Kookeey 静态家宽 `dialer-proxy` 链式代理」的一键 AI 自动配置提示词。

---

### 3. 多身份加密保险库、跨账号四维消毒与全生命周期 Free 养号专区

![Claude-Local 身份管理工作台](docs/screenshots/0.2.0/identity-management.png)

- **`180×286` 专属身份工牌与零强杀安全切换**：
  - 当前运行身份置顶并带呼吸绿光，`PRO` / `MAX` 徽章旁直观显示 `MM/DD` 自动续订或到期日；卡片菜单内置 **「进入 Claude.ai（独立浏览器）」**、**「打开官方用量页」** 与 **「返回 CLI 浏览器」**。
  - 点击「切换」或「新身份」时，强制检查 `claude.exe` 运行状态，自动完成旧身份加密归档（`.baga`）、跨账号四维残留消毒与目标身份凭据还原；若勾选「联动浏览器」，切号后自动调起对应槽位的隔离浏览器。
- **独立的「Free 养号卡片」全生命周期专区**：
  - 每张养号卡拥有独立浏览器槽位与确定性指纹种子，支持 `待注册 → 已过 KYC → Free 养号中 → Pro 待转正` 四阶段与自然日 `Day N` 追踪，养号操作绝不触碰当前 CLI 身份指针。
  - **常驻国家/时区自动锚定与漂移拦截（`v0.2.5` 增强）**：首次浏览器核验通过后自动锁定常驻国家与 IANA 时区；后续打开前若检测到跨国或同国跨州时区漂移（如 `US (America/Los_Angeles)` → `US (America/New_York)`），自动弹窗预警拦截。
  - **阶段防封 SOP 指南与无损转正 Pro**：内置待注册、刚过 KYC 72h 观察期、日常轻度使用与升级绑卡四阶段防封 SOP；网页升级 Pro 后一键「转正为 CLI 身份」，100% 继承原浏览器槽位、种子与登录 Cookie。

---

### 4. 电脑/网络环境对齐、多账号智能接力与进程内 5h 自动续杯

- **多账号智能接力与轮换（Smart Relay，默认关闭）**：
  - 在「身份管理」顶栏右侧胶囊 `[• 智能接力 | 策略]` 或「软件设置」中按需开启；平铺展示全部账号 `5h / 7d` 余量，提供 **智能 / 按顺序 / 轮流 / 余量优先 / 重置前用完** 5 种路由策略、限流顺位处理与 **首选账号（Preferred）冷却恢复滞回切回提醒**，点击一键接力仍走标准安全切号与四维消毒流程。
- **Rust 进程内原生 5h 自动续杯调度**：
  - 支持在顶栏 `[• 自动续杯 | 20:00–23:00]` 自定义生效时段；当账号 5h 窗口到期后，在生效时段内自动发送极简 ping 提前开启新一轮 5h 计时窗口，无需注册任何系统后台服务。

---

### 5. 配套效率看板：桌面额度小窗（HUD）与本地用量价值分析

![Claude-Local 用量分析](docs/screenshots/0.2.2/usage-analytics.png)

- **桌面实时额度小窗（`v0.2.5` 界面与数据校准）**：
  - 顶栏开关统一为 **`额度小窗`**（左侧绿/灰圆点指示并支持直接点击切换）；支持展开、紧凑与贴边自动隐藏胶囊三态，置顶、位置锁定、18px 边缘磁吸与 50%–100% 透明度无级调节。
  - **紧凑身份头栏 + 真实 5h 缓存命中率 + 耗尽预估 ETA**：左侧紧凑排列 `[账号名 ✓ [Pro]]`，右侧显示实时会话状态；5h 进度条内置时间刻度与耗尽预估（`预计 Xh Ym 后耗尽` / `余量充裕`），并直接聚合 5h 窗口内真实四类 Token 计算缓存命中率，与「用量分析」页 100% 同口径。
- **「用量分析」黄金比例仪表盘（`v0.2.5` 重构）**：
  - 采用左大卡（总 Token + 四色构成 `2×2` 网格）+ 右侧等高 `2×2` 核心指标卡（**API 等效花费 `$`**、**缓存节省 `$`**、**缓存命中率 `%` + 复用倍数**、**日均/时均等效花费 `$`**），搭配用量趋势面积图、模型/Effort 分布双轨进度条、多账号对比与 TSV 导出。

---

## 🧬 与 CCBaga 的来源关系与独立演进

本项目**基于开源项目 [CCBaga](https://github.com/liseami/CCBaga)（由 [@liseami](https://github.com/liseami) 与社区贡献者开发）进行二次开发**。我们衷心感谢原作者在多账号归档格式与浏览器隔离工作流上的开创性设计。

Claude-Local 在完整保留上游数据格式兼容性的前提下，围绕 **Windows 10 / 11 x64 桌面工程可靠性、硬件级自洽伴生浏览器与 20 项防封实测、WebRTC 三重强锁与按需防泄露断路器（Kill-Switch）、跨域风控 / Persona KYC / 双栈 IPv6 防旁路与手机同源家宽桥接、Free 养号全生命周期、多账号智能接力、进程内 5h 自动续杯以及桌面额度小窗 / 美元花费分析** 进行了独立重构与扩展：

| 维度 | 继承自 CCBaga 的基线设计 | Claude-Local (`v0.2.5`) 的独立演进与增强 |
| :--- | :--- | :--- |
| **防关联浏览器与断路器** | 基础隔离浏览器资料与环境检测 | **Fingerprint Chromium 深度加固**：新增 Google 官方 `WebRTC Network Limiter` 三重 `Preferences` 强锁、`dns_prefetching.enabled = false`、`--accept-lang=en-US,en` 语言子标签防泄露、Canvas 2D FNV-1a 真实像素哈希与 WebAudio 节点图实测、同 IP 机房词边界分类、**关窗/跨页保留 `(槽位, 配置)` 实测结果**，以及 **按需无阻断防泄露断路器（Kill-Switch，5s TUN 掉线 / 60s 国家漂移急停，零 CLI 干扰）**。 |
| **风控 / KYC 与防泄露工程** | — | 全新 **「风控验证」工作台**：两步本机静态体检（含 `strict-route` 闭环向导）+ `claude.ai` 与 `withpersona.com` 跨域真实出口实测；内置 **桌面端一键 Clash/Mihomo 防漏覆写 YAML（含 `ipv6: false` 双栈防旁路、STUN/QUIC/Fake-IP 封锁、`:7899` 独立监听与 Claude/Persona/Stripe/Sentry/WorkOS 全域名同源锁死）** 及 **手机小火箭双栏扫码同源桥接**。 |
| **加密保险库与四维消毒** | `BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 与浏览器种子域 | **100% 向下兼容已有身份库与浏览器种子**；新增 Zstandard 流式压缩、有界 tar 解包限额、`ScratchGuard` 暂存自清理、32 字节主密钥强校验、1,500+ 行跨账号缓存/代理/路径/会话签名四维消毒，以及覆盖 **加密身份库 + 养号卡片 + 手动订阅记录的全链路 `.clbackup` 口令加密备份与隔离恢复副本**。 |
| **Free 养号全生命周期与智能接力** | 单一身份列表 | 新增 **独立 Free 养号卡片专区**（四阶段进度、常驻国家/IANA 时区自动锚定与打开前跨国/跨州漂移拦截、阶段防封 SOP 指南、零重绑继承槽位/种子转正 Pro）；新增 **Magpie 风格多账号智能接力与轮换**（默认关闭，五大路由策略 + 首选号滞回恢复 + 一键安全切号）。 |
| **自动续杯、额度小窗与价值分析** | 基础身份状态管理 | 建立 **CLI 被动额度观察 + Python 单写者账本 + Rust 进程内唯一 5h 自动续杯调度器**（零 `.claude.json` 写入）；自研 **多模态桌面额度小窗（HUD，含 5h 真实四类 Token 缓存命中率与耗尽 ETA）** 与 **官方 API 美元等效花费（`$`）/ 缓存节省分析仪表盘**。 |

---

## 📦 获取、安装与版本记录

### 1. 下载最新安装包（`v0.5.1`）

| 发行资产 | 适用系统 | 文件大小 | SHA-256 校验和 |
| :--- | :--- | :--- | :--- |
| **[Claude-Local_0.5.1_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.5.1/Claude-Local_0.5.1_x64-setup.exe)** | Windows 10 / 11 (64-bit x64) | 见 Release 资产 | [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.5.1/SHA256SUMS.txt) |

下载后在 PowerShell 中计算 SHA-256，并与 [v0.5.1 Release](https://github.com/yq04/Claude-Local/releases/tag/v0.5.1) 公布的校验值比对：

```powershell
Get-FileHash .\Claude-Local_0.5.1_x64-setup.exe -Algorithm SHA256
```

### 2. 安装与无损升级说明

1. **安装位置与标识**：采用当前用户模式 NSIS 安装程序，默认安装至 `%LOCALAPPDATA%\Programs\Claude-Local`；主程序为 `claude-local.exe`，应用包标识为 `ai.local.claude-local`, 伴侣浏览器注册名为 `Claude-Local-Browser`。
2. **用户数据目录**：所有加密身份库、主密钥、额度/用量账本、外观壁纸配置与隔离浏览器个人资料均独立保存在 `%APPDATA%\ai.local.claude-local`。
3. **平滑升级**：从 `0.1.x`、`0.2.x`、`0.3.x` 与 `0.4.0`–`0.5.0` 升级至 `0.5.1` 保留已有身份库、密钥与浏览器登录状态，无需重建身份；升级过程不强制关闭正在运行的 `claude.exe` 会话。建议升级前在「软件设置 → 数据管理」中导出一份口令加密备份。

### 3. 发行版本演进记录

| 版本 | 发布日期 | 核心演进内容 | 详细文档 |
| :--- | :--- | :--- | :--- |
| **`v0.5.1`** *(Latest)* | 2026-12-29 | **排版外观恢复、网络连通性活跃 CLI 精准路由与风控验证四大问题根治升级**：修复 `v0.5.0` `src/index.css` `@layer` 漏声明 Tailwind `theme` 层导致的 `--font-sans`/`--font-mono`/`--shadow-*` 自定义属性循环失效（`IACVT`），恢复 unlayered 级联顺序并保留单源令牌与死规则清理（仅保留 `13` 处必要 `!important`），全面复原用量分析主大数/KPI 粗体层级、请求日志搜索框与胶囊比例、浏览/身份计数与状态胶囊尺寸及柔和侧栏焦点环；网络环境 `Claude 服务连通性` 升级为「活跃 CLI 代理 → 浏览器槽位代理 → 系统代理 → 直连」优先级路由、fail-closed 拒绝无效代理静默直连、增补 `300ms` 回环快检、`10s/15s` 双跳住宅超时预算、`120ms` 轻错峰与单次瞬态重试，并在结果行清晰展示实际通道与脱敏本地端口；风控验证修复 Mihomo YAML `dns:` 锚点别名展开误标与 `rcode://`/`dhcp://` 解析消除「DNS 解析视图不完整」误报，默认对齐活跃 CLI 通道并新增右上角只读被测目标切换器（零改写 `browser.active`、零打断活体 CLI），放宽 `withpersona.com` 至 `8s/12s` 单次重试 + `inquiry.withpersona.com` 回退并透出具体报错原因，过滤历史孤立/陈旧 `legacy`/已删/已封禁槽位噪声并以脱敏可读标签区分 CLI 与养号槽位（`2,729` 键 1:1 双语对齐） | [发布说明](docs/RELEASE_NOTES_0.5.1.md) |
| **`v0.5.0`** | 2026-12-29 | **全栈 Phase 1–5 架构跃升、防封引擎重构、原生 CLI 接力加速与 Harness 形式化验证体系**：建立 7 份 `spec/*.json` 跨语言单一真源 + 3 套零依赖生成器（覆盖 Rust/TS/PS1/Python 四端、`112` 项强类型 IPC 命令与 `2,717` 项编译期双语键），全仓 26 个前端模块迁至唯一网关 `src/ipc/client.ts`（零裸 `invoke`/零静默 `.catch`），落地 `build.rs` `dist/` 新鲜度守卫与 `lock_rank.rs` 双车道锁序守卫；新建纯 Rust 零依赖 YAML 1.2 AST（`yaml_ast.rs`）重写 `mihomo.rs`（锚点/合并键/流式集合/Billion Laughs 防护/凭据段零分配跳过），Windows 原生 `GetAdaptersAddresses`（`<1ms` 零 `ipconfig` 子进程）+ 只读 SMHNR 与零明文 DPAPI 计数体检；`SwitchTx<S>` Typestate 切号 + `ImmediateWriteTx` + `VaultUnitOfWork` 侧车原子联动；`browser/network/` 四模块拆分 + 纯函数 `KillSwitchFsm` + 统一 `BrowserLauncher`/`PendingLaunchGuard` + 统一 RFC 9112 `loopback_http.rs`（消除持双锁阻塞写与 40ms 忙轮询）；MV3 扩展安全升级至 `v3.0.0` / `background.v3.js`（固定扩展 ID 与 7 项 `runtime-resources.json` 不变，新增 `/login*` 秒级快失败、`chrome.storage.session` 持久化防重放与集合等价 `sameIdentity`）；新增无头 `--sentinel-hook`（~5ms 快路径）与 `--relay-engine`（6 项原生算子 + `cr -Status` 5 分钟 Prompt Cache `HOT/WARM/COLD` 看板）、`usage.rs` O(1) 内存流式解析与 `usage_logs.rs` 全 SQLite 分页下推；行为保持拆解四大上帝 TSX 组件（`-2,944` 行）+ 全仓 CSS `@layer` 分层（`!important` 由 `84` 压降至 **`3`**）；落地可执行 `feature-map.json`（112/112 全覆盖）、无头沙箱 `--driver`/`--driver-http` E2E、6 进程并发写账本压测、4 份 TLA+ 形式化规范与 5 个 `pstack` 项目技能模板（100% 保持 `BAGAID01`/`SQLite user_version=3`/`s13` 向下兼容） | [发布说明](docs/RELEASE_NOTES_0.5.0.md) · [交付核验](docs/RELEASE_VERIFICATION_0.5.0.md) |
| **`v0.4.20`** | 2026-12-29 | **全栈 Phase 0 安全、并发防封、跨端账本韧性与 CI 工程护栏全面加固**：Rust 身份库落地 `Store::switch` 先落盘 `proxy_baseline` + 单次 `IMMEDIATE` 事务提交、全库 13 处 `IMMEDIATE` 写事务、带 `Drop` 的类型化 RAII `Cleaner` 守卫与 AB-BA 锁序解耦、`backup.rs` `spawn_blocking` 与零破界 64 MiB `BAGAID01` 溢写兜底，彻底移除 `browser_arguments` `PROCESS_VM_READ`、补齐 `created` 时间序防 PID 复用误杀与 `adopt_sessions` 子代理路径匹配，`slots.rs` 显式 `-AccountId` 增补排除/冷却硬拦截并擦除失败明文凭据，`banned.rs` 损坏 fail-closed 隔离，`monitor_window.rs` 补齐 `currentBanned`/`bannedNames`/`current.banned` 让悬浮小窗封禁防线正式生效；伴生浏览器与全景风控补齐空代理 `!tun_active` 轻量预检与 Linux/macOS 门禁对齐、`system_net.rs` 虚拟网卡先于 Wintun 根治 Tailscale/WireGuard 致盲 `tun_dropped` 与非 TUN `fe80::`/ULA IPv6 DNS 检测、`risk_config_source.rs` 路径归一恢复 Windows 项目级 CVE-2025-59536/CVE-2026-21852 审计与 `flclashcore.exe` 识别、项目级 `hooks` 零白名单 + `.mcp.json`/OS OTel/MSIX Desktop 审计、`probe_country_fast` 消除断路器 8s 死锁与允许切显式代理恢复、`mihomo.rs` `MATCH` 短路/DoH `&h3=true`/8 MiB 上限与 `probe.rs` 去假绿回退；CLI 接力与 Python 单写者账本落地 3 份核心 JSON 损坏 fail-closed `.corrupt.<ts>` 隔离、`claude-relay.ps1` ↔ `usage.rs` 本地 `fork-ignore-sessions.json` 消除跨号 `fork_resume` 历史双计、`relay-live` 双端 `FILETIME` 防 PID 复用、`claude-subagent.ps1` 22 键白名单与反馈/Cron 屏蔽、`deploy-local.ps1`/`build-windows-share.ps1` PS 5.1/7 双兼容、`usage_logs.rs` `haiku-5-5 >100k` 与 `handoff.rs` `Task Items` 前置；前端根治 `identities.tsx` 陈旧闭包/`revision` 抢锁、`SmartRelayModal` 代理草稿覆盖与 `privacyMask` 端点遮罩、`request-logs`/`usage-statistics` 串查询与扩展计费对齐、`warming-cards` 预检去 fail-open 与 `i18n.ts` 禁递归翻译用户插值（`2,717` 键 1:1 对齐）；工程护栏新增纯标准库 `scripts/ci_guard.py`、补全 CI `clippy -D warnings`/`RUSTFLAGS="-D warnings"`/`test-cli-orchestrator-scripts.py` 并归档瘦身 `HANDOFF.md`（-97.4%） | [发布说明](docs/RELEASE_NOTES_0.4.20.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.20.md) |
| **`v0.4.19`** | 2026-12-28 | **CLI 接力零环境变量指纹清除、静默遥测/反馈抑制升级与三项防关联风控深度审计**：彻底消除 `claude-relay.ps1` 向 `claude.exe` 子进程注入的 `CLAUDE_LOCAL_RELAY_*` 自定义环境变量，改为写入主程序私有目录 `%APPDATA%\ai.local.claude-local\relay-live\relay-<pid>.json`（随进程结束自动原子清理并清扫过期陈旧文件），`claude_quota.py` 通过 Win32 `CreateToolhelp32Snapshot` 沿父进程链（最深 8 跳）无痕反查归属与接力标记并强制收紧 `CLAUDE_LOCAL_RELAY_STATE_PATH` 边界校验；`claude-relay.ps1` 与隔离槽位 `slots.rs` 同步注入 `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY=1` 与 `DISABLE_FEEDBACK_COMMAND=1` 并在 CLI 防护体检与一键加固中实现 10 键全对齐；风控审计与双语 UI 新增三项只读检查——Mihomo 默认 Clash 端口 `7890` 暴露检测（`default_clash_port_7890`，避免默认指纹端口）、Claude Desktop 安装及 `umber_finch` 设备风控共存检查（`claude_desktop_installed` / `claude_desktop_umber_finch_present`）、以及 OpenTelemetry / 1P 遥测环境变量与 `settings*.json` 暴露检查（`otel_telemetry_exposed`），`2,715` 键 1:1 双语对齐且保持 `BAGAID01` / `SQLite user_version=3` / `s13` 完全不变 | [发布说明](docs/RELEASE_NOTES_0.4.19.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.19.md) |
| **`v0.4.18`** | 2026-12-28 | **封禁/归档账号管理区、移除家宽纯净度/ASN 强熔断、`post-v0.4.17` 防封与接力硬化及 2026 开源安全/分流前沿加固**：保持 `SQLite user_version=3`/`.baga`/HMAC/`CCBaga` 种子不变，新增私有侧车 `banned_identities.json` 与 `identities_set_banned`，实现 CLI 防误切、接力/子代理/续杯/批量查额/HUD 全域硬排除，100% 保留历史用量与请求日志（支持「定位卡片」自动展开归档区）、保留申诉伴生浏览器直开，并修复养号转正弹窗双代理对照显示；彻底取消非家宽/广播/机房/ASN 强熔断与「放行纯净度熔断/撤销放行」横幅（降级为只读诊断，保留 TUN 掉线与受限国家/地区/跨国漂移强保护）；落地 `auth_failure` 5h 自动隔离与强制 `clean_handoff`、同出口跨号 `fork_resume` 硬阻断降级、`New-ScrubbedForkTranscript` 3.0 与 5 轮/`4000` 字 `clean_handoff` 3.0、后台子代理 `12× /exit` 模态框修复、`CLAUDE.md`/memory 自曝词扫描与槽位动态脱敏、`non_english_system_locale` 检测及 `intercom.com`/`sentry.dev` 补齐；吸收 2026 P0 安全前沿——CLI 更新/重装 PS 5.1 进程级 `DefaultWebProxy` 与非阻断遥测隔离、`sing-box` v1.11–1.13+ 模板与 Shadowrocket `always-real-ip` 收窄、Mihomo `modelcontextprotocol.io` + NCSI/NTP `fake-ip-filter` + `2607:6bc0::/48`、CVE-2025-59536 / CVE-2026-21852 供应链安全审计、Windows 双栈公网 IPv6 与 IPv6 DNS 泄露检测、`cleaner_config.rs` 8 键单一真源对齐 + `.claude/remote-settings.json` 无条件清理及子代理槽位 `CLAUDE_CODE_DISABLE_CRON=1` 默认注入（`2,707` 键 1:1 双语对齐） | [发布说明](docs/RELEASE_NOTES_0.4.18.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.18.md) |
| **`v0.4.17`** | 2026-12-25 | **CLI 额度接力失败与 Hook 报错根因修复、省 Token 富化内联 `clean_handoff` 2.0 与深度去敏 `fork_resume` 2.0、智能接力/续杯优化及全景风控跨栈去冗余**：将子代理槽位辅助进程 `--ant-search-server`/`--ripgrep` 归类为 `BackgroundWorker` 并沿 `parent_pid` 向上 4 跳排除槽位子孙进程，根治主配置切号误报进程占用；父循环向 `threshold_armed.json` 同步 `defer_forced_stop: true`，使双哨兵在未达 `hard_cap_pct` 的后台/子代理等待期静默零输出放行，彻底消除 `"PostToolUse hook stopped continuation: Local checkpoint..."` 报错刷屏；新增 `$exitCommandSentAtUtc` `/exit` 超时复位重试、陈旧/已 429/主会话已收 `tool_result` 的 `subagents/*.meta.json` 过滤、`turn_duration` 中断 `tool_use` 清理、1000ms WMI 快照缓存与全路径 `daemon` 清理；`handoff.rs` 扩展提取 `LatestRequest`/`PriorStep1..N`/`20` 项改动文件（跳过 `v2.1.358` 闩锁元记录）并由 `Build-InlineCheckpointSummary` 将 `<=2400` 字符去敏摘要直接预注入 `--append-system-prompt`（新号首轮零额外读盘即续跑），`fork_resume` 2.0 升级全量 `v2.1.358` 闩锁/签名剥离、`uuid`/`parentUuid` 父链重锚定、`(srv)toolu_01*` 一致性重映射与悬空工具块成对自愈；`relay_switch` 合并单次评估并在 `preferred_recovered` 及 GUI 手动切离健康账号时保留出站备号免锁（`SmartRelayModal` 新增防回切徽章与一键解锁），`slot_acquire` 去 SQLite N+1，`wakeup.rs` 排除账号自绑伴生浏览器免自锁，`claude_quota.py` 状态栏 1:1 对齐订阅/手动重置卡校准；全景风控新增单连接只读 `read_risk_audit_vault_readonly` 覆盖继承全局代理、未入库 `"current"` 与养号卡碰撞审计，`network.rs` 接入 15s 回环合流 `PURITY_CACHE` 并为断路器提供无锁 `probe_fresh()` 直探，消除风控页探测白屏闪烁并收口跨栈分流域名/官方 CIDR/30 域 `NO_PROXY` 单一真源（`2,662` 键 1:1 双语对齐） | [发布说明](docs/RELEASE_NOTES_0.4.17.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.17.md) |
| **`v0.4.16`** | 2026-12-23 | **双引擎对抗审计安全与正确性全面加固（子代理槽位权限严格解耦、`-ReadOnly` 外部 MCP 写隔离、受控守卫 Hook 零元字符分词、4 端 `NO_PROXY` 父域/裸 IPv6 防绕行与预启动跨号参数净化）**：`slots.rs` 与 `claude-subagent.ps1` 将 `bypassPermissions` 与历史残留 `skipDangerousModePermissionPrompt` 严格解耦（仅当 `permissions.defaultMode == "bypassPermissions"` 时生效，PS 5.1 改用 `.NET JavaScriptSerializer` 字典解析消除正则误判），`-ReadOnly` 附加 `--tools Read,Grep,Glob --strict-mcp-config` 硬隔离外部写权限 MCP 并拦截指向主 `~/.claude` 的无归属 `-Resume`；`slots.rs` 深度合并 `permissions`（保护全局 `deny` 不被局部 `settings.local.json` 覆盖）与 `hooks`、严格校验 18 项良性 `CLAUDE_CODE_*` 取值、剥离 `awsCredentialExport`/`gcpAuthRefresh` 并清空子进程继承敏感环境变量；`risk_check/cli.rs` 与 `risk-model.ts` 升级为 1:1 零元字符引号词法分词根除命令拼接绕过本地守卫 Hook 审计；`store.rs`、`risk_check/cli.rs`、`risk-model.ts` 与 `claude-relay.ps1` 四端同步 30 域 + 父域覆盖拦截 + 无端口回环 + 裸 IPv6 `::1` `NO_PROXY` 校验（修复 `settings.local.json` 仅含 `NO_PROXY`/混合大小写自愈）；`claude-relay.ps1` 在预启动跨号切号时剥离旧 `--resume`/`-c`/`--fork-session` 并净化 `.cmd` 垫片尖括号重定向隐患；`cleaner_config.rs`/`cleaner_identity.rs` 收紧 `acct:<uuid>/<org>` 复合键防同组织异号残留，四端手机 KYC 桥接补齐 `Clash Mi` `proxy-server-nameserver`、`a-cdn.claude.ai`/`anthropic-api.com`/`segment.com`、`UDP 5349` 与 `stun` 拦截 | [发布说明](docs/RELEASE_NOTES_0.4.16.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.16.md) |
| **`v0.4.15`** | 2026-12-23 | **Claude Code `v2.1.357` 净室跨号隔离与子代理槽位权限同步、跨号 `clean_handoff` 检查点目录授权及 2026-12 最新 Claude/KYC 分流与官方 `AS399358` 网段升级**：`cleaner_config.rs` / `cleaner_identity.rs` / `online.rs` 封堵 `v2.1.357` 新增跨号关联键（`lowerAutoWindowAnsweredBy`/`lowerAutoWindowTriedOn`/`passesLastSeenRemaining`/`stopHoldSecondsByAccount`）并在切号时无条件清除 `cachedFeatureFlags*`（严守 `s13` 不变量）；`slots.rs` 为隔离槽位放行 18 项良性本地执行与 Windows 挂载盘/PowerShell 免误报 `CLAUDE_CODE_*` 环境变量、同号保留 `cachedFeatureFlags*` 并按需预置 `bypassPermissionsModeAccepted: true`；`claude-subagent.ps1` 支持兼容双大小写代理键的槽位 `bypassPermissions` 无头免交互同步与扩展 `-ReadOnly` MCP/ToolSearch 工具集，`claude-relay.ps1` 为跨号 `clean_handoff` 注入 `--add-dir` 检查点目录授权并对齐内联 `local-task-worker` 模板；全端 Mihomo/多端口/四端手机 KYC 模板与提示词补齐 `claude-media.com`、`servd-anthropic-website.b-cdn.net`、`anthropic-com.ghost.io`、`anthropic.auth0.com`、`*.cdn.cloudflare.net`、`intercom-messenger.com`、`us5.datadoghq.com`、`usefathom.com`、精确推送域 `fcmtoken.googleapis.com`（多端口 `tunFailClosed` 豁免 `REJECT-DROP`）及 Anthropic 官方 IPv4 网段 `160.79.104.0/21`、`153.61.208.0/20`、`153.61.224.0/22`（后置 + `no-resolve`，剔除 Google Cloud 共享段 `34.8.0.0/16`），前后端 30 域 `NO_PROXY` 防绕行 1:1 对齐并解耦受控本地路径/哨兵守卫 Hook 误报 | [发布说明](docs/RELEASE_NOTES_0.4.15.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.15.md) |
| **`v0.4.14`** | 2026-12-22 | **根治大体积超长单行 `.jsonl` 下的 CLI 额度接力卡死与子代理/原生交接流式加固**：`claude-relay.ps1` 以自适应有界 `FileStream.Seek` 反向窗口（`512 KiB`/`256 KiB` → `4 MiB` 上限，含 `>4 MiB` 局部兜底）全面替代 `Get-Content -Tail` 与无上界 `$StartOffset` 扫描，消除含百 KB 单行工具输出的数 MB 会话/子代理文件 `SeekItemsBackward` 分钟级冻结；在 PS 5.1/7 全脱敏链引入 `MaxLen + 4096` 前置截断、`IndexOf` 快筛与词首锚定 `(?<=^\|...)` 路径正则消除二次方回溯；合并主会话与 `continued-in` 镜像子代理 `(Meta, Jsonl)` 去重分类、新增已核验原生检查点零 `.jsonl` 重扫快路径、为交互期 2s 轮询补齐 `(Length, Mtime, StartOffset)` 指纹缓存、精确排除 Claude Code `2.1.354` 三相位 UTF-16LE Base64 PowerShell AST 侧车防止 300s 误等待，并清理历史未引用 C# 注入函数；`claude-subagent.ps1` 将写副作用与会话检测升级为流式 `O(1)` 内存按需扫描并移除已废弃的 `Sanitize-TranscriptLines` 整文件重解析死代码；`handoff.rs` `read_bounded_head_tail` 同步升级 `256 KiB → 4 MiB` 自适应尾部倍增防超长尾行截断前序摘要 | [发布说明](docs/RELEASE_NOTES_0.4.14.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.14.md) |
| **`v0.4.13`** | 2026-12-21 | **Claude Code `2.1.354` 净室跨号防漏加固与 SmartRelay 模型别名 1:1 归一对齐**：`cleaner_config.rs` 与 `cleaner_identity.rs` 补齐 9 项新版账号/组织缓存键（`passesLastSeenByOrg`/`privacyCheckupCache`/`privacyCheckupShown`/`autoCompactOffer`/`lowerAutoWindowAskedOf`/`groveChoiceSeenAt`/`autoDefaultNoticeOnAccount`/`savedModelSuccessorShown`/`apiCreditLinkStatusCache`）按活跃账号/组织裁剪与退出全清，修复 `clientDataCacheSlots` 逐槽按内层 `org` 裁剪异组织项，无条件清除 `cachedGrowthBookFeaturesAt` 并兼容数组形态 `modelAccessCache`/`additionalModelOptionsCache` 异号过滤（严守 `s13` 设备与 `cachedExperimentData` 不变量）；`online.rs` 将 5 项提示键纳入 `REVISION_IGNORED_CONFIG_KEYS` 避免无效重扫；`orchestrator/config.rs` `canonicalize_default_cli_model` 与前端 `sanitizeRelayCliModel` 达成 1:1 别名归一 | [发布说明](docs/RELEASE_NOTES_0.4.13.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.13.md) |
| **`v0.4.12`** | 2026-12-21 | **Claude Opus 5.6（`claude-opus-5-6`）与 Sonnet 5.6（`claude-sonnet-5-6`）全栈同步**：智能接力弹窗、软件设置与原生 `--orchestrate` 编排器默认 CLI 模型升级至 `Opus 5.6` / `Sonnet 5.6`，并在前后端同步将存量 `claude-opus-5-5` / `claude-sonnet-5-5` 及 `opus` / `sonnet` 别名无缝升级归一至 `5.6`；前端用量分析/海报/导出、Rust 请求日志、Rust 本地会话估算与 Python 单写者额度采集器四端 1:1 补齐 `opus-5-6`（`$4/$20/$5/$8/$0.20`、`fast 2x`）与 `sonnet-5-6`（`$2/$10/$2.50/$4/$0.10`）精确计费（消除落入 `5.0` 旧档的费用高估并保留历史日志兼容）；请求日志 `compactModelLabel` 兼容剥离区域 `*.anthropic.claude-` 前缀；5h 自动续杯 `WAKEUP_MODELS` 末尾 Sonnet 兜底升级至 `claude-sonnet-5-6`，净室跨号 `*OrgPickMove*` 缓存清理扩展覆盖 `opus*`/`sonnet*` | [发布说明](docs/RELEASE_NOTES_0.4.12.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.12.md) |
| **`v0.4.11`** | 2026-12-07 | **CLI 接力实时 TUI 零覆写根治、分级单槽位防泄露断路器、跨工作区 `HandoffScope` 隔离与多端口多家宽/Mihomo 全栈升级**：新增 `Write-LiveRelayNotice` 消除交互期 `Write-Host` 覆写 CLI 输入框（改用控制台标题并在退出时还原），修复 `TurnEndPath` 未达切号条件前误触发 300s 外部进程延后、拆分 `$lastLedgerArmedEligible`/`$lastLedgerTurnEligible` 缓存、收紧 `Test-HasActiveExternalWorker`、移除双 `Esc` 误触 Rewind 并修复 `/exit` 后 429 复位；双 PS1 补全 8 键大小写代理锁与直连清零、`claude_quota.py` 改显式 UTF-8 二进制 `stdin`；统一 `evaluator.rs`/`smart-relay-model.ts` 代理回退、`reset_harvest` 排序与 `current_spent` 触发，修复 `slots.rs` 同身份 CLI+浏览器并发重复计数与 TUN 分桶，落地 `(session_id, cwd)` 隔离 `HandoffScope` 并在智能接力弹窗开放 `1–5` 同出口最大并发设置；将 `KillSwitchState` 升级为 `global_alert` + 分槽位 `slot_alerts` 与按 IP 粒度 `acknowledged_purity_ip`（支持一键撤销、TUN 全局急停、每轮清扫已自退残留槽位与全部 5 处启动点槽位隔离），修复 `warming.rs` 绕过撤销与受限国拦截、`browser_save` 更换代理超时清空陈旧基线、以及 `Browser.session` 有界多令牌（上限 16）根治多标签并发核验 `410 Gone`；浏览环境新增反向「同步到智能接力」，`risk_check/probe.rs` 支持回环凭据哈希去重、`socks5 → http` 回退与实测同 IP/`/24` 出口聚集告警，`mihomo.rs` 新增非回环暴露/UDP 开启/共享目标组/完整代理 `sub-rules`/`dns.ipv6`/`respect-rules+prefer-h3` 冲突审计，并抽出 `risk-clash-template.ts` 升级网络页 `2–12` 自定义端口导入与双跳骨架生成（`2,660` 键 1:1 双语对齐） | [发布说明](docs/RELEASE_NOTES_0.4.11.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.11.md) |
| **`v0.4.10`** | 2026-12-06 | **多源 IP 纯净度防伪住宅/广播段/Tier-1 骨干网共识、CLI 全路径高优先级多端口代理锁死、Mihomo `sub-rules:` 防串流与持久化出口基线守卫**：参考 `IPQuality` / `mihomo` / `sandbox-runtime` / `camoufox`，重构前后端 IP 纯净度引擎（收紧 `ntt`/`verizon`/`uunet`/`pccw` 住宅白名单、扩充 70 项 Tier-1 骨干与 IPXO/商业租赁段黑名单、取消仅凭单源 `hosting=false` 直接标绿，集成 `my.ippure.com` + `stat.ripe.net` + `proxycheck.io/v2` + `ipquery.io` 并发共识验纯，对广播 IP/非住宅/同网段代理密度/RIR 冲突一票标红）；`claude-relay.ps1` 与 `claude-subagent.ps1` 升级为高优先级临时 `--settings` 代理锁（修复换号切口必重写、非交互 `-p` 模式、PS 5.1/7 双大小写用户 `--settings` 合并与切回无代理端口回收），`store.rs` 统一 `sync_active_settings_proxy()` 补齐转正/同号/`policy.settings=false`/恢复 5 条对齐路径与顶层点分键清扫，`claude_cli.rs` 优先取活跃 CLI 槽位代理；先升级 `mihomo.rs` 支持 `sub-rules:` 与 `listeners[].rule` 解析（遇 `MATCH` 短路防死规则绕过），再升级多端口 Clash 模板内置 Fake-IP/QUIC/STUN 隔离与 TUN 逃逸 `REJECT-DROP`；槽位与养号卡持久化 `exit-baseline.json`（跨城/跨 ASN 或迁向脏出口强阻断确认，`kill_switch` 增 `exit_broadcast`/`exit_non_residential`/`exit_asn_drift`），风控页新增全景巡检（全槽位批量验纯、32 位 HTTPS EDNS 远端 DNS 防泄露核验与项目 `.claude/settings` 代理冲突扫描，`2,624` 键 1:1 双语对齐） | [发布说明](docs/RELEASE_NOTES_0.4.10.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.10.md) |
| **`v0.4.9`** | 2026-12-06 | **根治中文 Windows 下 CLI 接力哨兵误切、多账号多端口专属代理全栈架构升级与 Mihomo 多端口/`tun:` 缩进序列兼容**：`claude-relay.ps1` 为 `StopFailure`/`Stop`/`PostToolUse` 各自传入显式事件参数，双哨兵（`sentinel_hook.py`/`.ps1`）改用有界 `1 MiB` UTF-8 二进制流读取 `stdin`、`PostToolUse` 未武装零开销直退、JSON 解析失败 fail-safe 退出绝不扫描原始文本（彻底根除中文工具输出含 `429` 触发误切与错罚冷却），并补全 `attachment`/`file-history-delta` 等非响应记录过滤；后端统一以 `proxy_baseline` 作为全局回退源（阻断活跃槽位端口串号泄漏）、剥离临时 `slotProxies["current"]` 键、支持删号残留清理、首次保存/养号转正继承浏览器代理与修复 `browser_save` 自我回滚；智能接力弹窗新增双向 CLI ↔ 浏览器出口对齐、一键「按浏览器锁定代理」、直连基线胶囊及安全「立即生效到 CLI」；`mihomo.rs` 兼容 `tun:` 缩进序列并新增多端口专属监听识别（`dedicated_listener_ports`），`deploy-local.ps1` 升级宿主备份轮转清理 | [发布说明](docs/RELEASE_NOTES_0.4.9.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.9.md) |
| **`v0.4.8`** | 2026-12-02 | **根治老资料 Chromium 148 `ScriptCache` 冻结致网页额度同步 45s 超时、修复清理缓存自毁与 OAuth 零扩展登录安全加固**：将 MV3 扩展 Service Worker 升为版本化文件名 `background.v2.js`（`manifest.version = "2.0.0"`，严守原 `"key"` 与固定扩展 ID，零触碰用户资料/Cookie 首启即刷新旧缓存），并从 `profile.rs` `CACHE` 移除单删 `Default/Service Worker/ScriptCache` 杜绝 `DidStartWorkerFail`；新增 `LaunchRuntimeSnapshot.quota_bridge_revision` 内容摘要（fail-closed 防路径越界/符号链接）与 `protocolVersion = 2` 握手 + 零写权 `/bridge-diagnostic` 秒级快失败、合法源 `400` 快失败、可选接口超时放宽至 `5000ms` 及全阶段 `cf-mitigated: challenge` 有界复核；净化 `deploy-local.ps1` 将回滚备份移出扩展目录并自动清扫退役旧文件；强化 `LaunchPurpose::OAuth` 跨养号与普通入口严格零扩展隔离、精确白名单放行官方手动码回调 `https://platform.claude.com/oauth/code/callback`，并在「浏览环境」/「使用说明」新增旧槽位 `native_graphics: false` 风险提示一键切回（保留未保存草稿）与 `--host-resolver-rules` 黄色横幅说明 | [发布说明](docs/RELEASE_NOTES_0.4.8.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.8.md) |
| **`v0.4.7`** | 2026-12-01 | **伴生浏览器 `/duet` 与登录兼容修复、MV3 网页额度回传纠偏、主动重置次数手动校准及 CLI 切号接力全链路上下文去敏加固**：自愈 `Local State` 保留 TLS 1.3 ECH GREASE 并恢复 `HappyEyeballsV3`，兼容历史 `"legacy"` 槽位绑定，默认恢复 `native_graphics=true` 与 3 段式 `UniversalApiContract` / Chrome 148 稳定版本映射并移除失效屏幕/测试标志，放宽双跳出口预检超时（`3000/4000/6500ms`）并落地非对称 `drifted_from` 防乒乓重拉；MV3 桥接升级 `document_start` 与 `/new#settings/usage` SPA 兼容，修复 Cloudflare `jsd/main.js` 误判超时（改按 `cf-mitigated: challenge` 严格判定）并补齐 `claude.ai` v2 账户/用量回退；详情弹窗「可用主动重置次数」新增内联「设置」校准（`自动同步`、`0–4` 快捷胶囊、`0–100` 数值与可选到期日，持久化至 `manual_subscriptions.json`）；全链路中和 `PostToolUse`/`Stop` 钩子、`latest-handoff.md`、`copy_prompt`、`fork_resume` 与子代理错误输出，引入 `%TEMP%\ws-ctx-*` 中性检查点暂存、防 `MEMORY.md` 写入约束并将子代理模板更名为中性 `~/.claude/agents/local-task-worker.md` | [发布说明](docs/RELEASE_NOTES_0.4.7.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.7.md) |
| **`v0.4.6`** | 2026-11-28 | **卡片进入 `claude.ai` 亚秒级启动提速、身份详情弹窗双按钮精简重构与全站 10 页美化，以及多账号与伴生浏览器 6 大域深度安全加固**：将 `Cleaner` 拆分为按账号槽位分片并发（严格偏序 `Cleaner < SlotGate < Browser::gate`），引入 `CliProofCache`（配终态无缓存 TOCTOU 复核）、`ntdll!RtlGetVersion`、`1.1.1.1` 前置连接池预检与无变更跳过 `fsync`，补齐 Chromium 148 `--set-ipv6-probe-false`、TUN `--no-proxy-server`（防 WinHTTP/WPAD 卡死）与 DNS/HappyEyeballs 抑制开关；`QuotaDetailsModal` 重构为 5 层布局且底部仅保留「进入 Claude.ai」与「同步额度与重置」两按钮，统一全站 10 页排版与 `2,547` 键双语词条；新建槽位默认 `native_graphics=false` 激活全栈指纹噪声，新增 6 上下文 × 9 维防篡改探针、强制 32-hex 独占槽位与 `SingletonLock` 防联接逃逸、5 重校验 Kill-Switch 进程树强熔断、按需无 Hash MV3 桥接及 `cli-slots` 敏感环境与高危 `helper` 递归剥离 | [发布说明](docs/RELEASE_NOTES_0.4.6.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.6.md) |
| **`v0.4.5`** | 2026-11-26 | **「请求日志」全栈精修、解析器 v5/v6 耗时与断流链修复及 `Connection lost mid-response` 流式断流韧性加固**：补回 `.system-page` 间距容器与 Token 色令牌、重平衡 8 列宽并升级 `@container logs-detail` 弹窗，新增顶部快捷翻页 / 排序切换 / 底部页码直跳 / 零闪屏回顶、未归属计数胶囊与不可变原因横幅、逐条历史 `EDT`/`EST` 夏令时徽章与零系统改动时区切换器（北京 / 美东 / UTC）；`USAGE_PARSER_VERSION` 升至 `6`（修复祖先耗时异常峰值与 `<synthetic>` `uuid_nodes` 桥接断链）；`handoff.rs` 解耦普通 `isApiErrorMessage` 与 429 限流并准确归类非 429 断流子代理为 `incomplete`；`claude-relay.ps1` / `claude-subagent.ps1` 增加短非 429 错误抑制误标、`-ReadOnly` 1 次抖动重试（含 `-Resume` 变更守卫）及 `<synthetic>` 摘要净化；桌面端 Mihomo 防漏 YAML 默认开启 TCP Keep-Alive 并补充链式代理防抖动指引 | [发布说明](docs/RELEASE_NOTES_0.4.5.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.5.md) |
| **`v0.4.4`** | 2026-11-25 | **独立「请求日志」观测工作台与伴生浏览器防泄露 / 30 秒机房 IP 急停加固**：新增独立第 10 页「请求日志」（`usage_request_logs_read` + `RequestLogsPanel`，支持毫秒时间戳、耗时与 P95、有效输出 TPS、精确 USD 花费/缓存节省、筛选检索、请求详情弹窗与 TSV/JSON 导出，严守零原始提示词/路径/凭据泄露）；伴生浏览器同步落地四项加固——全部有效显式代理统一锁定远程 DNS（`--host-resolver-rules`）、受限宿主机新建/自愈自动关闭 `follow_machine` 并设为 `en-US` / `America/New_York`、禁用网络预测（`network_prediction_options=2`）与 `Local State` 内置 DoH（`off`），并将显式代理断路器缩至 30 秒且支持运行中同国跳变机房 IP 二次复核熔断（`exit_datacenter`） | [发布说明](docs/RELEASE_NOTES_0.4.4.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.4.md) |
| **`v0.4.3`** | 2026-11-23 | **五源高可用出口核验链、生产 CSP 零漂移校验与断路器零 GeoIP 配额消耗优化**：彻底根治 `ipwho.is` HTTP 429 与 `ipapi.co` Cloudflare 质询无 CORS（`Failed to fetch`）导致的伴生浏览器 17/20 出口核验失败；升级为 `api.ipquery.io/?format=json`（单次请求返回全量地理 + `risk.is_datacenter` 分类）→ `ipinfo.io/json` → `api.ip.sb/geoip` → `get.geojs.io/v1/ip/geo.json` → `ipwho.is/` 五源备援，补齐同源分类故障去重、受控双语网络错误归一与生产 `connect-src` 全源断言；`kill_switch.rs` 显式代理模式改走轻量 Cloudflare `/cdn-cgi/trace` 保护 GeoIP 限额，并同步补全 Mihomo 覆写 YAML/提示词分流与 `NOTICE.md` | [发布说明](docs/RELEASE_NOTES_0.4.3.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.3.md) |
| **`v0.4.2`** | 2026-11-22 | **全栈去冗余、Rust 零警告收敛与零行为变化模块化拆分**：消除全部 `7` 处 Rust `dead_code` 告警并收口 `9` 个仅测试会话清理辅助项、合并共享 `valid_fingerprint`；删除跨栈死函数、废弃嵌套弹窗 `TaskHandoff` 及其 `6` 份遗留文件、净减 `497` 行死 CSS 并精简 `743` 条零引用双语键（`3,165 → 2,422` 1:1 对齐、`en.yaml` `0` CJK）；将 `risk_check.rs` 拆为 `risk_check/`（`6` 模块）、`identities/profile.rs` 拆为 `identities/profile/`（`5` 模块）、`src/identities.tsx`（`5,443 → 3,018` 行）拆出 `src/identities/` `5` 组件，并递归升级 `i18n.test.ts` 子目录扫描 | [发布说明](docs/RELEASE_NOTES_0.4.2.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.2.md) |
| **`v0.4.1`** | 2026-11-22 | **CLI ↔ 浏览器出口同步、冷却单源收敛、只读多端口 Clash 生成器与全栈风控加固**：修复子代理 `rotation_tick` 冷却丢失、新增 `identities_orchestrator_clear_cooldown` 与 `wakeup` 被动 `429` 回写并移除冗余 `autoSwitchWhenIdle`；修复未绑定浏览器槽位被他号 `donor.proxy` 抢先继承、切号 `slotProxies` 跨号串流与 `[::1]` 回环归一，在智能接力弹窗提供出口失配徽章与 `identities_sync_browser_proxy` 一键对齐；网络页新增只读 Clash 多监听端口（`2–5` 口）YAML 生成弹窗；修复 `risk_check` 跨段规则泄漏并收紧 Sift+Hexagon/Telemetry 与防篡改探针、`/kyc_status` 归一及 `forced_stop` / `handoff` 误报与 `handoffReason` 提示 | [发布说明](docs/RELEASE_NOTES_0.4.1.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.1.md) |
| **`v0.4.0`** | 2026-11-22 | **两阶段主动阈值自动换号接力、智能接力单轴对齐与同出口聚集提示、Sift v122/Yoti/只读 `/kyc_status` 全链路风控升级**：阈值扩展至 `80%–100%` 并通过 `PostToolUse` 两阶段平滑收尾避免打满 5h、修复外部子代理 300s 超时与中途 5h 重置状态清理、收敛默认同出口并发为 `1`；弹窗 10 行统一对齐 `108px` 纵轴并新增 ≥3 号同出口聚集提醒；补全 Sift/Hexagon/Yoti 规则与 Rust `has_sift_rules` 审计、显式网页同步白名单 `/kyc_status`（去隐私字段）及 `native_graphics` 多号指纹指引 | [发布说明](docs/RELEASE_NOTES_0.4.0.md) · [交付核验](docs/RELEASE_VERIFICATION_0.4.0.md) |
| **`v0.3.7`** | 2026-11-20 | **Strategy A1 重置卡与 `reset_harvest`、模块化 `--orchestrate` CLI 接力与子代理槽位池、防封与后台静默资源优化及五项工作台 UI 精修**：逐份重置切片与不凭本地时钟清零、[`orchestrator/`](src-tauri/src/identities/orchestrator/mod.rs) 6 模块重构 + `claude-relay`/`claude-subagent`（`Opus 5.5 + max`、`daemon stop --any`、`clean_handoff` 脱敏交接、`api-request-blob`/raw 模式防误切）、机器常驻代理/每身份设备 ID/浏览器出口国家门禁/Scenario G 守卫、Tokio/WebView2 托盘深睡资源减负，以及移除侧栏搜索栏/CLI 冗余提示框/接力横幅、重设计 5 列零溢出用量账号表与紧致账号筛选器 | [发布说明](docs/RELEASE_NOTES_0.3.7.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.7.md) |
| **`v0.3.6`** | 2026-11-15 | **对标「快速配置」重构「浏览环境 / 电脑环境 / 网络环境 / 风控验证」并完成二次打磨**：共享 `env-pages.css` 四栏去重遥测条、`.settings-group-heading`、边到边发丝分隔矩阵与 `@container` 断点；清除顶卡留白与嵌套套娃边框、电脑定位已关去重、风控 4 模块重构与 3+2 边界徽章拆分，并对齐 33 组工作台双语文案 | [发布说明](docs/RELEASE_NOTES_0.3.6.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.6.md) |
| **`v0.3.5`** | 2026-11-15 | **桌面端全 9 页去 AI 样板化与高密度紧凑重构（统一 44px 页头、12px 圆角、28×28 图标与紧凑 `.settings-row`，保留 `166×286` 工牌与浏览器校验几何）**、**快速配置 4 栏状态条 + 8 入口网格、环境三页共享样式（双列核验 / 三行设置卡 / 三联代理）、风控 3 列 `.risk-grid-3` 与双列帮助网格**、**设置「恢复默认」归位外观/关于页、单行 `.backup-location`、中性 CLI `>_` 徽章与残留 CLI 代理明细校验，以及 286 键双语微文案精简** | [发布说明](docs/RELEASE_NOTES_0.3.5.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.5.md) |
| **`v0.3.3`** | 2026-11-14 | **内核句柄级 CLI 进程存活核验与分级状态徽章（过滤终止滞留僵尸句柄、`identities_live_sessions` 实时同步）**、**瞬态文件锁退避自愈、切号单故障零残留回滚与一键干净恢复**、**CLI 代理/遥测安全边界统一判定与防断流提示增强**、**用量分析 `单会话均耗` / `单次均耗` KPI 升级与 KPI/模型分布/2× 长图海报对齐精修** | [发布说明](docs/RELEASE_NOTES_0.3.3.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.3.md) |
| **`v0.3.2`** | 2026-11-12 | **五大核心域全量打磨与加固（身份卡片、账号隔离、风险规避、额度查询、用量分析）**、**额度/用量加载提速（损坏日志游标缓存、零读取快路径、无变更零写入、按内容判断身份变化）**、**额度详情弹窗重设计与主动重置次数真实到期**、**多账号并发网页同步与隔离浏览器并排打开官方用量页** | [发布说明](docs/RELEASE_NOTES_0.3.2.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.2.md) |
| **`v0.3.1`** | 2026-11-09 | **智能接力与自动续杯弹窗全链路防卡顿优化（去除全屏 `feTurbulence` 实时滤镜与双重毛玻璃合成、React 40 卡计算缓存与子树按需挂载、`quota_ledger.json`/`quota_web_metadata.json` 单次解析、Python 运行时探针缓存）**、**用量分析 2× 高清长图海报一键复制/保存与模型等高排版**、**净室切号设备指纹连续性（`s13` 保留 `userID`/`cachedGrowthBookFeatures`/`metricsStatusCacheByPrincipal`）** | [发布说明](docs/RELEASE_NOTES_0.3.1.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.1.md) |
| **`v0.3.0`** | 2026-11-07 | **Claude Code v2.1.309~2.1.318 净室隔离与三锁协议（7 凭据键 + 25 账号缓存键 + `1p_failed_events`/`statsig` 净室隔离 + 8 锁清理）**、**OAuth 授权 URL 零泄露直投伴生浏览器**、**CLI 遥测护盾与 MCP 供应链安全审计**、**智能接力 2.0（动态防乒乓、冷却监狱、单向不回跳、WeekLow 晋升、真实小数百分比）**、**悬浮窗 2.0（接力备选胶囊、时间消耗步调）** 及 **三段式净室切换管线与 5h 续杯锚点核验** | [发布说明](docs/RELEASE_NOTES_0.3.0.md) · [交付核验](docs/RELEASE_VERIFICATION_0.3.0.md) |
| **`v0.2.7`** | 2026-11-03 | CLI 遥测（`datadoghq.com`）与 Codex 协同域名同源家宽路由、同端口双协议（`socks5://` 浏览器 vs `http://` CLI）智能对齐、一键复制 CLI 防漏 `settings.json` 片段及 `GRPC_PROXY` 身份归档支持 | [发布说明](docs/RELEASE_NOTES_0.2.7.md) |
| **`v0.2.6`** | 2026-11-02 | 紧凑卡片拖拽/键盘调序、5 秒静默本地同步、转正幽灵卡修复、HUD 穿透与防遮挡、接力池容量与定向额度查询、单次用量指标及 Markdown/TSV 导出 | [发布说明](docs/RELEASE_NOTES_0.2.6.md) |
| **`v0.2.5`** | 2026-11-01 | **全链路抗风控与防关联环境加固（`--accept-lang` 子标签防泄露、禁 DNS 预取、双栈 `ipv6: false` 防旁路、Claude/Persona/Stripe/Sentry/WorkOS 全域名同源分流）**、**伴生浏览器实测结果跨页/关窗自动保留与 Canvas 2D FNV-1a 真实像素哈希**、**桌面额度小窗真实 5h 缓存命中率校准与用量分析仪表盘重构** | [发布说明](docs/RELEASE_NOTES_0.2.5.md) |
| **`v0.2.4`** | 2026-10-31 | Magpie 风格多账号智能接力与轮换（默认关闭，五大路由策略 + 首选号恢复回切）、伴生浏览器 WebRTC Network Limiter 三重防漏强锁 + 桌面端 Clash/Mihomo 一键防漏覆写 YAML、官方 API 美元等效花费（`$`）与缓存节省分析回归、小火箭双栏扫码桥接与养号一键返回 CLI 浏览器 | [发布说明](docs/RELEASE_NOTES_0.2.4_SMART_RELAY.md) |
| **`v0.2.3`** | 2026-10-30 | 伴生浏览器按需无阻断防泄露断路器（Kill-Switch）、Mihomo `strict-route` 分层闭环修复向导、养号卡片国家/时区锁定与打开前防漂移核验、阶段防封 SOP 指南、高负荷速率提示与全链路加密备份扩展 | [发布说明](docs/RELEASE_NOTES_0.2.3_SECURITY.md) · [交付核验](docs/RELEASE_VERIFICATION_0.2.3_SECURITY.md) |
| **`v0.2.2`** | 2026-10-29 | 身份卡片 `PRO`/`MAX` 右侧 `MM/DD` 订阅到期显示与手动充值补录、「风控验证」跨域出口与手机同住宅出口 KYC 桥接、统计身份独立登记与受控续聊归属、四类 Token 构成与共享账本 HUD | [发布说明](docs/RELEASE_NOTES_0.2.2_USAGE.md) |
| **`v0.2.0`** | 2026-10-26 | Token Monitor 风格多模态悬浮监控小窗（置顶/锁定/磁吸/贴边隐藏/透明度/主题联动）、勾选联动浏览器切号自动弹出验证页、全工作区界面减负与导航栏美化 | [更新说明](docs/UI_MONITOR_0.2.0.md) · [发布说明](docs/RELEASE_NOTES_0.2.0.md) · [交付核验](docs/RELEASE_VERIFICATION_0.2.0.md) |
| **`v0.1.0` – `v0.1.5`** | 2026-10-26 | 多身份加密保险库基线、存储加固、网页额度与 CLI 授权分离、分阶段无 STUN WebRTC 本地候选观察、同 IP 机房 CSP 闭环与 20 项浏览器核验 | [首发说明](docs/RELEASE_NOTES_0.1.0.md) · [界面精简说明](docs/UI_POLISH_0.1.5.md) |

---

## ⚙️ 运行前置条件与源码构建

### 运行环境要求

1. **操作系统**：Windows 10 / 11 64-bit (x64)。
2. **Microsoft Edge WebView2 Runtime**：Windows 10（更新版）与 Windows 11 默认内置。
3. **Python 3.10+ 与 `cryptography` 库**（用于外部额度采集、在线查询与口令备份加解密；CI 使用 Python 3.13 验证）：
   ```powershell
   python -m pip install cryptography
   ```

### 从源码编译与验证

详细开发规范请参阅 [开发说明](docs/DEVELOPMENT.md)。在准备好 Bun、Rust（MSVC）、Python 3 与 Visual Studio C++ Build Tools 后：

```powershell
# 1. 安装前端与测试依赖
bun install --frozen-lockfile
python -m pip install -r scripts/requirements-ci.txt

# 2. 运行前后端与 Windows 合成测试套件（绝不触碰真实账号数据）
bun test
cargo test --locked --manifest-path src-tauri/Cargo.toml --bin claude-local
python scripts/test-windows.py

# 3. 编译本地 Release 宿主或部署到本机安装目录
bun run build:local
bun run deploy:local

# 4. 构建经隐私探针审计的完整 Windows NSIS 安装包（需先准备固定版本浏览器内核与 7z.exe）
python scripts/fetch-browser.py
bun run build:windows
```

---

## 🛡️ 架构设计与数据安全边界

- **纯本地单机存储（Local-First）**：所有身份档案、养号卡片、手动订阅元数据、主密钥、SQLite 数据库与浏览器资料均保存在本机 `%APPDATA%\ai.local.claude-local`，无任何云端同步或遥测上传。
- **被动读取与单写者账本**：默认额度同步仅被动读取 CLI 本地文件，绝不向 `.claude.json` 写入任何字段；外部额度账本 `quota_ledger.json` 由 Python 独占写入（跨进程文件锁 + 原子替换），Rust 端只读并在内存中按账号指纹合并。
- **严格账号隔离优于新鲜度**：每次在线查询或自动续杯均冻结目标账号 `quota_identity` 指纹并核验 OAuth Profile 与组织 UUID；任何指纹不匹配或未验证响应均被拒绝，绝不跨账号串写或降级直连。
- **按需防泄露断路器与运行会话保护**：伴生浏览器断路器（Kill-Switch）仅在受管浏览器运行且确认 TUN 掉线或出口国家漂移时执行单次急停与醒目提醒，用户恢复网络后点击即可重开；无论是断路器触发、养号网页操作、切号、清理残留还是更新 CLI，**均绝不停止、中断或强杀正在运行的 `claude.exe` 会话**。
- **自动续杯的透明边界**：自动续杯与手动唤醒本质上是向目标账号发送极简请求以触发服务端新 5h 窗口计时，会产生少量正常 Token 消耗；它属于本地调度辅助工具，不提供凭空增加额度或规避官方服务条款的承诺。

---

## 🔧 已知局限与常见问题排障

- **平台范围**：当前仅构建并验证 **Windows 10 / 11 x64** 平台，暂不分发 macOS 或 Linux 安装包。
- **单身份便携包（bagapack）**：单账号独立便携导出尚在规划中；当前已提供完整的**全链路 `.clbackup` 口令加密备份（覆盖加密身份库、浏览器种子、养号卡片与手动订阅记录）、完整性预检与隔离恢复副本**。
- **未签名安装包提示**：安装包由维护者独立构建且未附加商业代码签名证书，首次运行若遇 Windows SmartScreen 提示，请核对上方 SHA-256 校验和后选择「仍要运行」。
- **常见排障文档**：
  - 🌱 [Free 养号身份卡与生命周期说明](docs/FEATURE_NOTES_WARMING_CARDS.md)
  - 🔗 [网页额度与 CLI 授权恢复说明](docs/CONNECTION_RECOVERY.md)
  - 📊 [Token 用量统计与时区口径说明](docs/USAGE_STATISTICS.md)
  - 🧭 [与 CCBaga 的定位与取舍对比](docs/CCBAGA_COMPARISON.md)
  - 📜 [分发与第三方许可边界](docs/DISTRIBUTION.md)

---

## 🤝 参与贡献、开源许可与致谢

欢迎通过 [GitHub Issues](https://github.com/yq04/Claude-Local/issues/new/choose) 报告问题或提出改进建议，或参阅 [参与贡献指南](CONTRIBUTING.md) 提交 Pull Request（请务必使用合成测试数据并确保信息已脱敏）。

### 致谢与第三方归属

- **[CCBaga](https://github.com/liseami/CCBaga)**：感谢项目作者 [@liseami](https://github.com/liseami) 及贡献者，本项目继承了其 MIT 授权的核心架构与身份归档协议。
- **[magpie](https://github.com/yetone/magpie) 与 [agent-route](https://github.com/ryuu-restart/agent-route)**：为多账号智能接力与轮换策略、首选号滞回回切，以及桌面端 Clash/Mihomo 防 WebRTC STUN 与双栈泄露分流规则提供了重要设计参考。
- **[ccusage](https://github.com/ccusage/ccusage)、[Claude-Code-Usage-Monitor](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor)、[CPA-Manager-Plus](https://github.com/seakee/CPA-Manager-Plus) 与 Token Monitor**：为本地 Token 账本聚合、官方 API 美元花费估算、用量分析界面排布与桌面悬浮监控小窗（HUD）提供了设计参考。
- **[Fingerprint Chromium](https://github.com/adryfish/fingerprint-chromium)**、**vendor/cromma-ui**、**[LobeHub lobe-icons](https://github.com/lobehub/lobe-icons)** 与 **[Unicode CLDR 48](https://github.com/unicode-org/cldr)**：各自遵循其原始许可证条款，完整声明请参阅 [LICENSE](LICENSE) 与 [NOTICE.md](NOTICE.md)。

> **免责声明**：Claude-Local 为独立开发的开源辅助工具，与 Anthropic 官方及 CCBaga 原作者均无商业合作、官方关联或背书关系。“Claude”、“Anthropic” 等名称与商标归其各自所有者所有。
