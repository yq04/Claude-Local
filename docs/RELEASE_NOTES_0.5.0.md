<!-- [INPUT]: Verified v0.5.0 full-stack Phase 1-5 architectural leap atop v0.4.20: 7 single-source spec/*.json manifests + 3 zero-dependency generators (Rust/TS/PS1/Python, 112 IPC commands, 2,717 bilingual keys) + single frontend IPC gateway src/ipc/client.ts + build.rs dist freshness + dual-lane lock_rank.rs; pure-Rust YAML 1.2 AST mihomo.rs + Win32 GetAdaptersAddresses (<1ms) + SMHNR/DPAPI read-only audits + SwitchTx<S> Typestate + ImmediateWriteTx + VaultUnitOfWork + browser/network/ 4-module split + pure KillSwitchFsm + BrowserLauncher/PendingLaunchGuard + unified RFC 9112 loopback_http.rs + MV3 v3.0.0 background.v3.js; native CLI --sentinel-hook (~5ms) & --relay-engine (6 ops + cr -Status 5m Prompt Cache HOT/WARM/COLD) + O(1)-memory streaming usage.rs + SQLite-pushed usage_logs.rs; 4 god-TSX component decompositions + full CSS @layer hierarchy (!important 84 -> 3); executable feature-map.json (112/112) + headless --driver/--driver-http sandbox E2E + 6-process concurrent ledger stress test + 4 TLA+ formal models + 5 pstack project skills. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.5.0 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.5.0 and SHA256SUMS.txt. -->

# Claude-Local v0.5.0

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-29` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心架构跃升摘要

`v0.5.0` 是在 `v0.4.20` 基础上完成的 **Phase 1–5 全栈架构重构、防封引擎重构、原生接力加速与工程护栏（Harness Engineering）里程碑版本**，在保持 100% 持久化数据与格式兼容的前提下，落地五大体系级升级：

1. **单一真源（SSOT）与全栈编译期类型契约底座（[`spec/`](../spec/) / [`scripts/gen_specs.py`](../scripts/gen_specs.py) / [`scripts/gen_ipc_bindings.py`](../scripts/gen_ipc_bindings.py) / [`scripts/gen_i18n_types.py`](../scripts/gen_i18n_types.py) / [`src/ipc/client.ts`](../src/ipc/client.ts) / [`src-tauri/build.rs`](../src-tauri/build.rs) / [`src-tauri/src/lock_rank.rs`](../src-tauri/src/lock_rank.rs)）**
   - **7 份跨语言单一真源清单 + 3 套零依赖生成器**：建立 `spec/{models,routing,cli-shield,cleanroom-keys,limits,version,mv3-bridge-schema}.json`，通过纯标准库 Python 生成器同步编译至 Rust（[`src-tauri/src/generated_specs.rs`](../src-tauri/src/generated_specs.rs)，精确 IEEE-754 浮点字面量）、TypeScript（[`src/generated/specs.ts`](../src/generated/specs.ts)）以及 PowerShell/Python 的 12 处原地围栏（零新增运行时打包文件）；自动提取 `112` 项 Tauri 命令契约至 [`src/ipc/generated/bindings.ts`](../src/ipc/generated/bindings.ts) 与 `2,717` 项双语参数类型至 [`src/locales/generated-keys.d.ts`](../src/locales/generated-keys.d.ts)，全部由 `scripts/ci_guard.py` 默认 `--check` 零漂移守卫。
   - **前端唯一 IPC 网关与零模板拼键**：全仓 `26` 个生产前端模块全面迁至唯一传输网关 [`src/ipc/client.ts`](../src/ipc/client.ts)（全仓仅此一处导入 `@tauri-apps/api/*`，零裸 `invoke`，零直接静默 `.catch(() => null/{})`，统一走 `safeIgnoreIpc`）；[`src/i18n.ts`](../src/i18n.ts) 与 [`src/shared/i18n-maps.ts`](../src/shared/i18n-maps.ts) 收口 33+ 处模板拼键为详尽类型映射，顺带捕获并修复缺失插值占位符与提示联合边界。
   - **构建期新鲜度与双车道锁序守卫**：[`src-tauri/build.rs`](../src-tauri/build.rs) 在 `--features custom-protocol` 构建时强制校验 `dist/{index,browser}.html` 不旧于 `src/` 源码；新增 `!Send`/`!Sync` 零发布开销双车道锁序守卫 [`src-tauri/src/lock_rank.rs`](../src-tauri/src/lock_rank.rs)（`L0` `CleanerWrite`/`CleanerQuota`、浏览器车道 `SlotGate -> BrowserGate -> Leaf`、编排车道 `OrchestrateLock -> ImmediateDbTx`，debug/test 强拦截逆序与跨车道嵌套）。

2. **防封引擎、核心事务可靠性与 MV3 `v3.0.0` 安全升级（[`src-tauri/src/risk_check/yaml_ast.rs`](../src-tauri/src/risk_check/yaml_ast.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/system_net.rs`](../src-tauri/src/risk_check/system_net.rs) / [`src-tauri/src/identities/switch_tx.rs`](../src-tauri/src/identities/switch_tx.rs) / [`src-tauri/src/identities/unit_of_work.rs`](../src-tauri/src/identities/unit_of_work.rs) / [`src-tauri/src/browser/kill_switch_fsm.rs`](../src-tauri/src/browser/kill_switch_fsm.rs) / [`src-tauri/src/browser/launcher.rs`](../src-tauri/src/browser/launcher.rs) / [`src-tauri/src/browser/loopback_http.rs`](../src-tauri/src/browser/loopback_http.rs) / [`browser-runtime/quota-bridge/background.v3.js`](../browser-runtime/quota-bridge/background.v3.js)）**
   - **纯 Rust YAML 1.2 AST 与 Win32 原生网卡/SMHNR/DPAPI 体检**：新建零外部依赖 YAML 1.2 AST 解析器 `yaml_ast.rs` 全面重写 `mihomo.rs`（完整支持 `&anchor`/`*alias`/`<<:` 合并键、块/流式集合、引号转义与块标量，敏感凭据段零分配跳过，强制防 Billion Laughs 深度/别名/节点/8 MiB 配额）；`system_net.rs` 切至原生 `iphlpapi.dll` `GetAdaptersAddresses` FFI（`<1ms` 零 `ipconfig` 子进程开销，保留虚拟网卡先于 TUN 排除与 `fe80::`/ULA IPv6 DNS 检测），并新增只读 **SMHNR** 注册表检查与零明文 **DPAPI** `CredEnumerateW` 残余计数体检。
   - **Typestate 切号事务与统一工作单元**：将切号五阶段协议升级为编译期 Typestate 状态机 `SwitchTx<'a, S>`（`PreflightChecked -> BaselinePersisted -> OutgoingArchived -> WorkspaceMutated -> Committed`），令「未先落盘 `proxy_baseline` 就改写实时工作区」在类型层不可表达；全库 `database.rs`/`browser_link.rs` 统一走 `ImmediateWriteTx`（生产代码零裸 `.transaction()`）；新建 `VaultUnitOfWork` 原子联动清理删卡/封禁涉及的全部侧车文件并支持失败自动回滚。
   - **伴生浏览器模块化、纯函数断路器与零忙轮询回环协议**：`browser/network.rs` 拆分为 `network/{mod,trace,purity,report}.rs` 正交四模块；抽离无 I/O 纯函数 `KillSwitchFsm`（彻底清除已废弃非家宽/ASN 僵尸路径，保留 `TunDropped`/`RestrictedCountry`/`CrossCountry` 三类致命触发、3s 残余槽位重杀收敛与显式代理无阻断恢复）；全 7 条启动入口收口至统一 `BrowserLauncher::preflight` 与 RAII `PendingLaunchGuard`；新建严格 RFC 9112 `loopback_http.rs` 并消除 `server.rs` 持双锁阻塞写与 40ms 忙轮询，同时在 `quota_existing.rs` 保护用户活跃未挂扩展窗口免误关。
   - **MV3 扩展安全升级至 `v3.0.0` / `background.v3.js`**：保持固定扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）与 7 项 `runtime-resources.json` 不变；新增 `https://claude.ai/login*` 毫秒级快失败回报 `web_auth_required`、投递前同步占位 + `chrome.storage.session` 持久化 nonce 防重放（根治 SW 休眠丢失与双投递窗口）、API 级 `cf-mitigated` 有界重试快失败与集合去重排序 `sameIdentity`（消除数组序变误报）。

3. **原生 CLI 接力加速与流式用量引擎（[`src-tauri/src/identities/orchestrator/sentinel_hook.rs`](../src-tauri/src/identities/orchestrator/sentinel_hook.rs) / [`src-tauri/src/identities/orchestrator/relay_engine.rs`](../src-tauri/src/identities/orchestrator/relay_engine.rs) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/identities/usage.rs`](../src-tauri/src/identities/usage.rs) / [`src-tauri/src/identities/usage_logs.rs`](../src-tauri/src/identities/usage_logs.rs)）**
   - **原生 `--sentinel-hook` 与 `--relay-engine` 加速路径**：在 `claude-local.exe` 新增无头 `--sentinel-hook`（~5ms 冷启动替代外挂脚本开销）与 `--relay-engine`（6 项原生算子：`classify_tail`、`build_settings`、`scrub_fork`、`write_live_ipc`、`sweep_live_ipc`、`rich_status`）；`claude-relay.ps1` 自动探测并优先接入原生哨兵快路径（保留内嵌回退），`cr -Status` 升级输出纯本地 **5 分钟 Prompt Cache 窗口（`HOT`/`WARM`/`COLD` + 剩余秒数）**、最近切换归因与各号冷却倒计时。
   - **流式 `O(1)` 内存解析与全 SQLite 分页下推**：`usage.rs` 升级为 `O(1)` 内存流式逐行解析，`>2 MiB` 超长 `.jsonl` 单行零丢数；`usage_logs.rs` 接入单源 `MODEL_PRICING_TIERS` / `SPEED_MULTIPLIERS` 并将筛选/排序/分页/KPI 聚合下推至 SQLite（复杂度由 `O(N)` 降至 `O(page_size)`）。

4. **前端架构大扫除与 CSS `@layer` 治理（[`src/index.css`](../src/index.css) / [`src/styles/tokens.css`](../src/styles/tokens.css) / [`src/identities.tsx`](../src/identities.tsx) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/request-logs.tsx`](../src/request-logs.tsx)）**
   - 100% 行为与视觉保持拆解四大上帝组件（`identities.tsx`、`SmartRelayModal.tsx`、`risk-verification.tsx`、`request-logs.tsx` 合计瘦身 **-2,944 行**），抽出共享 `<RelayStrategyForm />`（复用至 `settings.tsx`）、`useMonitorWindowState` 及清晰领域子组件。
   - 全仓样式规范纳入 `src/index.css` 顶层 `@layer reset, tokens, cromma, base, utilities, layout, features, overrides;` 并去重令牌，将全仓 `!important` 从 `84` 处压降至 **`3` 处（`-96.4%`）**（仅保留无障碍减动效硬保护）。

5. **Harness Engineering 与形式化验证体系（[`feature-map.json`](../feature-map.json) / [`src-tauri/src/driver.rs`](../src-tauri/src/driver.rs) / [`scripts/test-driver-e2e.py`](../scripts/test-driver-e2e.py) / [`scripts/test-multiprocess-ledger.py`](../scripts/test-multiprocess-ledger.py) / [`scripts/test-relay-engine-differential.py`](../scripts/test-relay-engine-differential.py) / [`docs/formal/README.md`](../docs/formal/README.md) / [`skills/`](../skills/) / [`scripts/ci_guard.py`](../scripts/ci_guard.py)）**
   - 建立可执行功能总地图 [`feature-map.json`](../feature-map.json)（16 域、112/112 命令全覆盖含 `FM-LEGACY-COMPAT` 孤儿登记），由 `ci_guard.py` 强制校验 0 漏登/0 幽灵命令/0 断链并新增 4 项架构门禁。
   - 新增带硬件级宿主防误伤门禁的无头沙箱驱动 `--driver` / `--driver-http` 及真后端 E2E（`test-driver-e2e.py`）、PS1↔Rust 双端差分回归（`test-relay-engine-differential.py`）、6 并发进程真实写锁压测与 `.corrupt.*` 隔离测试（`test-multiprocess-ledger.py`）、4 份核心 TLA+ 形式化状态机规范（`docs/formal/*.tla`）与 5 个 `<80` 行 `pstack`/`poteto-mode` 项目技能模板（`skills/cl-*/SKILL.md`）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、Python 唯一配额账本写入方、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`banned_identities.json` 侧车及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.20` 直接升级至 `v0.5.0`，无需清除浏览器资料或重新登录，绝不中断正在运行的 `claude.exe` 会话。升级后请通过智能接力弹窗或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力脚本与 `claude_quota.py`（自动激活原生 `--sentinel-hook` 与富化 `cr -Status` 看板）。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.5.0_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Major Architectural Highlights

**`v0.5.0`** is a **full-stack Phase 1–5 architecture, anti-ban engine, native CLI relay, and engineering-harness milestone release** built atop `v0.4.20` with 100% persistence and format backward compatibility:

1. **Single Source of Truth (SSOT) & Compile-Time Type Contracts ([`spec/`](../spec/) / [`scripts/gen_specs.py`](../scripts/gen_specs.py) / [`scripts/gen_ipc_bindings.py`](../scripts/gen_ipc_bindings.py) / [`scripts/gen_i18n_types.py`](../scripts/gen_i18n_types.py) / [`src/ipc/client.ts`](../src/ipc/client.ts) / [`src-tauri/build.rs`](../src-tauri/build.rs) / [`src-tauri/src/lock_rank.rs`](../src-tauri/src/lock_rank.rs))**
   - **7 Cross-Language Specs + 3 Zero-Dependency Generators**: Consolidates models/pricing, routing/NO_PROXY/ASNs/CIDRs, CLI shield, cleanroom partitions, limits, version targets, and MV3 schemas under `spec/*.json`, compiled into Rust (`generated_specs.rs` with exact IEEE-754 float literals), TypeScript (`src/generated/specs.ts`), and 12 inline fenced blocks in PowerShell/Python (zero added runtime files); auto-generates `112` typed IPC command bindings (`src/ipc/generated/bindings.ts`) and `2,717` typed bilingual i18n keys (`src/locales/generated-keys.d.ts`), verified drift-free by `scripts/ci_guard.py`.
   - **Single Frontend IPC Gateway & Typed i18n**: Migrates all `26` production frontend modules onto [`src/ipc/client.ts`](../src/ipc/client.ts) (sole `@tauri-apps/api/*` importer across production `src/`, zero raw `invoke`, zero silent `invokeCommand(...).catch(() => null/{})`, unified `safeIgnoreIpc`); upgrades [`src/i18n.ts`](../src/i18n.ts) and [`src/shared/i18n-maps.ts`](../src/shared/i18n-maps.ts) to compile-time `I18nKey` maps across 33+ dynamic call sites.
   - **Build Freshness & Dual-Lane Lock Hierarchy**: [`src-tauri/build.rs`](../src-tauri/build.rs) enforces fresh `dist/{index,browser}.html` on `--features custom-protocol` builds; [`src-tauri/src/lock_rank.rs`](../src-tauri/src/lock_rank.rs) adds a zero-release-cost `!Send`/`!Sync` dual-lane lock-rank guard preventing lock inversions and cross-lane Browser↔Orchestrator nesting.

2. **Anti-Ban Engine, Vault Reliability & MV3 `v3.0.0` Security Upgrade ([`src-tauri/src/risk_check/yaml_ast.rs`](../src-tauri/src/risk_check/yaml_ast.rs) / [`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src-tauri/src/risk_check/system_net.rs`](../src-tauri/src/risk_check/system_net.rs) / [`src-tauri/src/identities/switch_tx.rs`](../src-tauri/src/identities/switch_tx.rs) / [`src-tauri/src/identities/unit_of_work.rs`](../src-tauri/src/identities/unit_of_work.rs) / [`src-tauri/src/browser/kill_switch_fsm.rs`](../src-tauri/src/browser/kill_switch_fsm.rs) / [`src-tauri/src/browser/launcher.rs`](../src-tauri/src/browser/launcher.rs) / [`src-tauri/src/browser/loopback_http.rs`](../src-tauri/src/browser/loopback_http.rs) / [`browser-runtime/quota-bridge/background.v3.js`](../browser-runtime/quota-bridge/background.v3.js))**
   - **Pure-Rust YAML 1.2 AST & Native Win32 Network/SMHNR/DPAPI Audits**: Replaces ad-hoc YAML parsing in `mihomo.rs` with a zero-dependency YAML 1.2 AST (`yaml_ast.rs`) supporting `&anchor`/`*alias`/`<<:` merge keys, flow collections, block scalars, zero-allocation sensitive-section skipping, and Billion Laughs quotas; replaces `ipconfig /all` subprocess calls in `system_net.rs` with native `<1ms` Win32 `GetAdaptersAddresses` FFI plus read-only **SMHNR** registry checks and zero-plaintext **DPAPI** `CredEnumerateW` counts.
   - **Typestate Switching & Atomic Vault Unit of Work**: Encodes the 5-stage identity switch as compile-time Typestate `SwitchTx<'a, S>` (making workspace mutation before `proxy_baseline` persistence unrepresentable), unifies all SQLite writes behind `ImmediateWriteTx` (zero bare `.transaction()` calls), and centralizes cascading delete/ban sidecar maintenance with rollback in `VaultUnitOfWork`.
   - **Modular Companion Browser, Pure Kill-Switch FSM & Event-Driven RFC 9112 Loopback**: Splits `browser/network.rs` into `network/{mod,trace,purity,report}.rs`; extracts pure I/O-free `KillSwitchFsm` (retaining strictly fatal `TunDropped`/`RestrictedCountry`/`CrossCountry` trips, 3s residual rekill convergence, and explicit-proxy recovery); routes all 7 launch paths through `BrowserLauncher::preflight` and RAII `PendingLaunchGuard`; unifies RFC 9112 parsing in `loopback_http.rs`, eliminating lock-held socket writes and 40ms busy polling while preserving active non-bridge user browser windows in `quota_existing.rs`.
   - **MV3 Extension `v3.0.0` (`background.v3.js`)**: Preserves the fixed extension ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`) and 7-entry `runtime-resources.json`, adding fast-fail `/login*` detection (`web_auth_required`), synchronous pre-`await` delivery latching with `chrome.storage.session` nonce replay persistence, bounded API-level `cf-mitigated` retry fast-fail, and order-insensitive set equality in `sameIdentity`.

3. **Native CLI Relay Acceleration & Streaming Usage Engine ([`src-tauri/src/identities/orchestrator/sentinel_hook.rs`](../src-tauri/src/identities/orchestrator/sentinel_hook.rs) / [`src-tauri/src/identities/orchestrator/relay_engine.rs`](../src-tauri/src/identities/orchestrator/relay_engine.rs) / [`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`src-tauri/src/identities/usage.rs`](../src-tauri/src/identities/usage.rs) / [`src-tauri/src/identities/usage_logs.rs`](../src-tauri/src/identities/usage_logs.rs))**
   - Adds headless `--sentinel-hook` (~5ms native fast path) and `--relay-engine` (6 native ops + enriched local `cr -Status` 5-minute Prompt Cache `HOT`/`WARM`/`COLD` window, switch attribution, and cooldown countdowns) wired seamlessly into `claude-relay.ps1` with fallback parity.
   - Upgrades `usage.rs` to `O(1)`-memory streaming JSONL parsing for `>2 MiB` oversized lines without drops, and pushes filtering, sorting, pagination, and KPI aggregation in `usage_logs.rs` down to SQLite (`O(N) -> O(page_size)`) using single-source `MODEL_PRICING_TIERS`.

4. **Frontend Decomposition & CSS `@layer` Architecture ([`src/index.css`](../src/index.css) / [`src/styles/tokens.css`](../src/styles/tokens.css) / [`src/identities.tsx`](../src/identities.tsx) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`src/request-logs.tsx`](../src/request-logs.tsx))**
   - Behavior-preserving decomposition of all four god TSX components (`-2,944` lines across `identities`, `SmartRelayModal`, `risk-verification`, and `request-logs`) with shared `<RelayStrategyForm />` and `useMonitorWindowState`.
   - Organizes all stylesheets into explicit `@layer reset, tokens, cromma, base, utilities, layout, features, overrides;`, reducing `!important` declarations from `84` to **`3` (`-96.4%`)** with zero visual regression.

5. **Harness Engineering & Formal Verification ([`feature-map.json`](../feature-map.json) / [`src-tauri/src/driver.rs`](../src-tauri/src/driver.rs) / [`scripts/test-driver-e2e.py`](../scripts/test-driver-e2e.py) / [`scripts/test-multiprocess-ledger.py`](../scripts/test-multiprocess-ledger.py) / [`scripts/test-relay-engine-differential.py`](../scripts/test-relay-engine-differential.py) / [`docs/formal/README.md`](../docs/formal/README.md) / [`skills/`](../skills/) / [`scripts/ci_guard.py`](../scripts/ci_guard.py))**
   - Adds executable [`feature-map.json`](../feature-map.json) mapping all 16 domains and `112/112` IPC commands (CI-verified by `scripts/ci_guard.py`), headless host-protected sandbox driver `--driver` / `--driver-http` with real-backend E2E (`test-driver-e2e.py`), PS1↔Rust differential tests (`test-relay-engine-differential.py`), real 6-process concurrent ledger stress tests (`test-multiprocess-ledger.py`), 4 offline TLA+ state-machine specs (`docs/formal/*.tla`), and 5 tracked `pstack`/`poteto-mode` project skill templates (`skills/cl-*/SKILL.md`).

### Compatibility & Non-Disruptive Upgrade

- **100% Backward Compatible**: Preserves `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, Python sole quota-ledger writer, 7-entry `runtime-resources.json`, fixed MV3 extension ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), `banned_identities.json`, and `%APPDATA%\ai.local.claude-local` paths.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.20` to `v0.5.0` without clearing profiles or interrupting running `claude.exe` sessions. Refresh `~/.local/bin` wrappers and `claude_quota.py` via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.5.0_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.5.0_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
