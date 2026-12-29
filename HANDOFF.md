<!--
[INPUT]: v0.5.1 regression-fix & UX upgrade patch staged atop immutable v0.5.0 Latest (5366d6614e5ba1df18bd1626d94582147bc177b2, 2026-12-29T05:56:36Z); see docs/RELEASE_NOTES_0.5.1.md and docs/RELEASE_VERIFICATION_0.5.0.md.
[OUTPUT]: Lean active session handoff (<= 18 KB) covering current baseline, product/persistence hard boundaries, active status, completed Phase 0->5 architecture summary, release checklist and irreducible operational redlines.
[POS]: Root active handoff for zero-context sessions; historical v0.1.0-v0.4.19 log is archived verbatim at docs/archive/HANDOFF_v0.1_v0.4.19.md and workstation-private receipts stay strictly in gitignored .local/.
[PROTOCOL]: Keep HANDOFF.md <= 28 KB (target <= 18 KB) and UTF-8 no-BOM + pure LF; never append chronological changelogs here — convert recurring bugs into L1-L4 machine constraints (`scripts/ci_guard.py` / tests / specs) and verify with `python scripts/ci_guard.py`.
-->
# Claude-Local 活动会话交接（HANDOFF.md）

> **历史完整归档**：`v0.1.0` 至 `v0.4.19` 全部 58 个迭代章节与历史文件清单已无损归档至 [`docs/archive/HANDOFF_v0.1_v0.4.19.md`](docs/archive/HANDOFF_v0.1_v0.4.19.md)（658.7 KB / 1,476 行）。
> **本机私有交接（Git 忽略）**：工作站绝对路径、本机代理节点/Clash 覆写、外置工具链与部署备份路径一律保存在 `.local/tasks/20261112-session-handoff/HANDOFF.local.md`，**严禁写入任何受 Git 跟踪文件**。

---

## 1. 当前基线与 `v0.5.1` 候选进展

- **上一个已发布不可变基线（`v0.5.0`）**：`v0.5.0` 固定于 [`5366d6614e5ba1df18bd1626d94582147bc177b2`](https://github.com/yq04/Claude-Local/commit/5366d6614e5ba1df18bd1626d94582147bc177b2)（详见 [`docs/RELEASE_NOTES_0.5.0.md`](docs/RELEASE_NOTES_0.5.0.md) 与 [`docs/RELEASE_VERIFICATION_0.5.0.md`](docs/RELEASE_VERIFICATION_0.5.0.md)），所有历史标签 `v0.1.0`–`v0.5.0` 保持不可变。
- **当前候选版本（`v0.5.1`，三大修复板块已落盘待发布）**：恢复 unlayered CSS 级联根治 Tailwind v4 `@layer theme` 触发的 `--font-sans`/`--font-mono`/`--shadow-*` 循环失效（`IACVT`）；网络环境连通性升级为「活跃 CLI → 浏览器槽位 → 系统代理 → 直连」fail-closed 路由 + `10s/15s` 重试与通道透明展示；风控验证修复 Mihomo `dns:` 锚点别名与 `rcode://`/`dhcp://`、新增右上角只读目标切换器、加固 `withpersona.com` 回退透错并净化聚集告警噪声（`2,729` 双语键，详见 [`docs/RELEASE_NOTES_0.5.1.md`](docs/RELEASE_NOTES_0.5.1.md)）。
- **接手首要命令**：任何新会话开始前先执行 `git status --short && git log -n 3 --oneline` 核对工作区；`AGENTS.md` 含本地未提交规则，**严禁**执行 `git add .`、`git commit -a`、`git reset --hard` 或暂存 `AGENTS.md` 与 `.local/`。

---

## 2. 产品与持久化硬边界（以机器门禁与 `AGENTS.md` 为准）

1. **产品身份与零上游依赖**：独立 Windows x64 产品 `Claude-Local`（`claude-local.exe` / `ai.local.claude-local` / `Claude-Local-Browser`），保留原始 MIT 与第三方声明（[`LICENSE`](LICENSE)、[`NOTICE.md`](NOTICE.md)、[`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md)）；不添加上游同步、自动更新插件（`tauri_plugin_updater`/`tauri_plugin_process`）或外链编辑；已取消的单账号 `.bagapack`/`CLPACK01` 与已删 `TaskHandoff` 永不复建（由 [`src-tauri/src/local_edition_tests.rs`](src-tauri/src/local_edition_tests.rs) 与 [`scripts/ci_guard.py`](scripts/ci_guard.py) 守卫）。
2. **持久化格式兼容（永不破坏）**：保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version=3`（`%APPDATA%\ai.local.claude-local\identity-vault\identities.sqlite`）、账号 HMAC 规则、历史 `CCBaga` 浏览器种子域（`seed("0000...0001", 0) == 3857289292`）、7 项 [`scripts/runtime-resources.json`](scripts/runtime-resources.json) 清单与 `166×286` 身份卡片几何。
3. **`s13` 设备指纹连续性契约（单一真源 [`spec/cleanroom-keys.json`](spec/cleanroom-keys.json)）**：
   - [`src-tauri/src/cleaner_config.rs`](src-tauri/src/cleaner_config.rs) 的 `ACCOUNT_KEYS` 清理账号与实验/特征缓存键（含 `cachedGrowthBookFeatures*`、`cachedStatsigGates`、`cachedDynamicConfigs`、`groveConfigCache`、`metricsStatusCacheByPrincipal`、`summonSidKey` 等），严格保留单机设备与客户端状态（`userID`、`machineID`、`anonymousId`、`remoteControlMachineId`、`numStartups`、`firstStartTime`、`tipsHistory`、`cachedExperimentData`、`projects`、`mcpServers`、`theme`），由 [`src-tauri/src/cleaner_tests.rs`](src-tauri/src/cleaner_tests.rs) 直接锁定。
   - 跨号切换与切空经 [`src-tauri/src/identities/switch_tx.rs`](src-tauri/src/identities/switch_tx.rs)（`SwitchTx<'a, S>` 五阶段 Typestate 强约束 `proxy_baseline` 前置）与 [`src-tauri/src/cleaner_identity.rs`](src-tauri/src/cleaner_identity.rs) 执行异号裁剪、清理 `.claude/remote-settings.json` 与 `1p_failed_events.*.json`，并按 `record_id` 派生 1:1 确定性 HMAC 设备标识。
4. **单写者账本与静默安全边界**：Python（[`scripts/claude_quota.py`](scripts/claude_quota.py) / [`scripts/claude_quota_online.py`](scripts/claude_quota_online.py)）是 `quota_ledger.json` 与 `identity_summaries` 唯一写者（跨进程 `.quota-writer.lock`、原子替换、损坏 fail-closed `.corrupt.<ts>` 隔离、新锚点优先、Scenario G 守卫）；禁止后台轮询 `/api/oauth/usage` 或在额度路径写 `.claude.json`；[`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) 中 `monitor` 保持 `create: false`。
5. **防封、零自曝与熔断收敛（现行策略）**：
   - **Kill-Switch 仅保留致命防线**：[`src-tauri/src/browser/kill_switch_fsm.rs`](src-tauri/src/browser/kill_switch_fsm.rs) 仅允许 `TunDropped`、`RestrictedCountry`、`CrossCountry` 三类致命原因熔断；**严禁恢复**家宽/广播/机房/ASN 纯净度强熔断或「放行纯净度熔断」横幅。
   - **封禁/归档账号隔离**：状态存于 `identity-vault/banned_identities.json` 侧车，由 [`src-tauri/src/identities/unit_of_work.rs`](src-tauri/src/identities/unit_of_work.rs) 原子联动全部侧车（失败自动回滚），硬阻断 CLI 切入/接力/续杯/查额，100% 保留历史用量与日志。
   - **零自曝环境变量与默认交接**：严禁向 `claude.exe` 注入 `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` 或 `CLAUDE_LOCAL_RELAY_*`（接力状态经 `relay-live/relay-<pid>.json` v2 + Win32 祖先 PID + `FILETIME` 传递）；跨号接力默认 `clean_handoff` 3.0，同出口或 `auth_failure`（5h 隔离）硬阻断 `fork_resume`，跨号 `fork_resume` 自动登记 `fork-ignore-sessions.json` 防用量双计。
   - **伴生浏览器 Chromium 148 & MV3 `v3.0.0` 红线**：默认 `native_graphics: true`；生产 Rust 全仓零 `PROCESS_VM_READ`/`ReadProcessMemory`；严禁 `ssl.ech_enabled = false`、禁 `HappyEyeballsV3`、`--test-type`、把 `ScriptCache` 放回 `profile.rs::CACHE`、MV3 `document_idle` 或匹配 `/cdn-cgi/challenge-platform/`；`LaunchPurpose::OAuth` 严格零扩展隔离；扩展固定 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）与 [`browser-runtime/quota-bridge/background.v3.js`](browser-runtime/quota-bridge/background.v3.js)。

---

## 3. 当前状态与待办

- **待发布收官（无技术阻塞）**：`v0.5.1` Track 1（CSS 排版恢复与 10 图目视核验）、Track 2（网络连通性 14 项 Rust + `vps.test.ts`）与 Track 3（风控验证 41 项 Rust + 34 项 Bun）均已单域通过并完成 `0.5.1` 6 处版本同步与发布说明定稿，待全量串行回归、中性 NSIS 打包审计、用户授权后两段式发布与热部署。
- **遗留工作区行尾提示**：Git 索引 `i/crlf = 0`，本机旧工作树部分未触碰历史文件磁盘为 CRLF；CI 干净检出跑严格 `python scripts/ci_guard.py`，本机排查未改文件时使用 `python scripts/ci_guard.py --eol-mode=index`。

---

## 4. Phase 0 → Phase 5 架构总览与发版速查

| 阶段 | 状态 | 核心交付 |
| :---: | :---: | :--- |
| **Phase 0** | 已发 `v0.4.20` | 全栈安全并发加固；`scripts/ci_guard.py`；CI `clippy -D warnings`；`HANDOFF.md` 归档瘦身 |
| **Phase 1** | 已发 `v0.5.0` | 7 份 `spec/*.json` + 3 套生成器（`gen_specs`/`gen_ipc_bindings`/`gen_i18n_types`）+ `src/ipc/client.ts` 唯一网关 + `build.rs` 新鲜度 + `lock_rank.rs` 双车道锁序 |
| **Phase 2** | 已发 `v0.5.0` | YAML 1.2 AST `mihomo.rs` + Win32 `GetAdaptersAddresses` + SMHNR/DPAPI 只读体检；`SwitchTx<S>` / `ImmediateWriteTx` / `VaultUnitOfWork`；`browser/network/` + `KillSwitchFsm` + `BrowserLauncher` + `loopback_http.rs` + MV3 `v3.0.0` |
| **Phase 3** | 已发 `v0.5.0` | 原生 `--sentinel-hook`（~5ms）& `--relay-engine`（6 算子 + `cr -Status` 5m Prompt Cache）；`usage.rs` O(1) 流式解析；`usage_logs.rs` 全 SQLite 分页下推 |
| **Phase 4** | 已发 `v0.5.0` / `v0.5.1` 修复 | 四大上帝 TSX 拆解（`-2,944` 行）+ 共享 `<RelayStrategyForm />`/`useMonitorWindowState`；单源 `tokens.css` 与 unlayered 级联模型（`!important` `84 -> 13`，消除 Tailwind `theme` 层 `IACVT` 失效） |
| **Phase 5** | 已发 `v0.5.0` | `feature-map.json`（112/112）+ 无头 `--driver`/`--driver-http` E2E + 6 进程写锁压测 + PS1↔Rust 差分测试 + 4 份 TLA+ 规范（`docs/formal/*.tla`）+ 5 个 `pstack` 技能（`skills/cl-*/SKILL.md`） |

### 标准串行验证与发版速查（严禁并发跑 Vite / Cargo Release）

1. **升版 6 文件同步**：递增 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.lock`（**仅改 `name = "claude-local"`**）、`docs/RELEASE_POLICY.md`、`.github/ISSUE_TEMPLATE/bug_report.yml`，新增 `docs/RELEASE_NOTES_<ver>.md`；运行 `python scripts/ci_guard.py --eol-mode=index` 验证 6/6 全绿。
2. **串行验证顺序**（子 Shell 缺全局 `bun` 时可临时前置 `.local/build-tools/bun-portable` 至 `$env:PATH`；**本机严禁运行 `scripts/test-windows.py`**）：
   - `python scripts/ci_guard.py --eol-mode=index`（含 3 套生成器 `--check`、4 项架构门禁、`feature-map` 112/112）
   - `bun test && bun run build && python scripts/browser_ui.py dist`（**必须先构建前端再编 Rust `--features custom-protocol`**）
   - `cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings`
   - `RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1`
   - 离线 Python + 真后端套件：`test-runtime-resources.py`、`test-quota-runtime.py`、`test-quota-archive.py`、`test-audit-windows-package.py`、`test-claude-quota-local.py`、`test-claude-quota-online.py`、`test-cli-orchestrator-scripts.py`、`test-multiprocess-ledger.py`、`test-driver-e2e.py`、`test-relay-engine-differential.py`、`test-fetch-browser.py`、`test-migrate-local-data.py`
   - 串行 Playwright / E2E（当前子进程清代理并设 `NO_PROXY="127.0.0.1,localhost"`）：`node --experimental-strip-types scripts/test-identities-ui.ts`、`node scripts/test-usage-statistics.mjs --layout-only`、`bun run scripts/e2e/run.ts --mode target --json`
3. **中性打包、零中断热部署与两段式发布**：调用 [`scripts/build-windows-share.ps1`](scripts/build-windows-share.ps1)（`-PrivateMarkersFile` 放仓库外 JSON）；热部署前确认桌面端已退出托盘且全程 `missingClaudeCount == 0`，经 `.NET ProcessStartInfo` / Python `subprocess.run` 向 `claude-local.exe --orchestrate` 传 `{"schema":1,"op":"install_wrappers"}` 并同步 `~/.local/bin/claude_quota.py`；Stage-1 提交打不可变 tag 并发 Release，Stage-2 另起提交写入 `docs/RELEASE_VERIFICATION_<ver>.md`。

---

## 5. 不可编译的极简操作红线（机器护栏之外的人工边界）

1. **活体 `claude.exe` 与伴生浏览器零中断**：测试、构建、热部署绝不终止运行中 `claude.exe`；部署前后比对 `(Id, StartTime)` 断言 `missingClaudeCount == 0`；**严禁**代理直接改写用户 `~/.claude/settings.json`。
2. **UTF-8 BOM 与 PS 5.1 编码纪律**：受跟踪文本仅 `{scripts/claude-relay.ps1, scripts/claude-subagent.ps1, scripts/windows-region.ps1}` 保留 **UTF-8 WITH BOM + 纯 LF**，其余全部保持 **UTF-8 no-BOM + 纯 LF**；改动 PS1 包装脚本后必须重编 Release `claude-local.exe` 并执行 `install_wrappers`。
3. **双车道锁序与零阻塞**：严守 `lock_rank.rs` 偏序（`L0` → 浏览器车道 `SlotGate < BrowserGate < Leaf` 或 编排车道 `OrchestrateLock < ImmediateDbTx`，两车道禁交叉嵌套），绝不持锁跨越网络或 45s 网页同步 `.await`。
4. **MV3 Service Worker 版本化**：每次修改 `browser-runtime/quota-bridge/background.v*.js` 必须递增文件名（当前为 `background.v3.js`）且严禁改动 `manifest.json` `"key"`，同步更新 7 项 `runtime-resources.json`、`spec/mv3-bridge-schema.json`、`deploy-local.ps1` 与 Tauri 配置。
5. **模型侧零自曝与构建序**：严禁向进入 API 上下文的任何文本写入产品名、切号或代理端口；向 GUI 子系统二进制 `claude-local.exe --orchestrate` / `--relay-engine` / `--driver` 传 JSON 须用 Python `subprocess.run` 或 `.NET ProcessStartInfo` 重定向标准流（勿用 `pwsh` 裸管道）。
6. **Self-Mutating Constraints 铁律**：每修一类 Bug 优先编译为 L1–L4 机器护栏（见 [`skills/cl-constraint-mutate/SKILL.md`](skills/cl-constraint-mutate/SKILL.md)），**严禁把流水账堆回 `HANDOFF.md`**。

---

## 6. 核心入口快速导航

- **规则、真源与形式化地图**：[`AGENTS.md`](AGENTS.md)（本地禁提）、[`CLAUDE.md`](CLAUDE.md)、[`feature-map.json`](feature-map.json)、[`spec/version.json`](spec/version.json)、[`docs/formal/README.md`](docs/formal/README.md)、[`skills/cl-spec-sync/SKILL.md`](skills/cl-spec-sync/SKILL.md)、[`docs/RELEASE_POLICY.md`](docs/RELEASE_POLICY.md)、[`docs/RELEASE_NOTES_0.5.1.md`](docs/RELEASE_NOTES_0.5.1.md)、[`docs/RELEASE_VERIFICATION_0.5.0.md`](docs/RELEASE_VERIFICATION_0.5.0.md)
- **CI 与护栏套件**：[`.github/workflows/checks.yml`](.github/workflows/checks.yml)、[`scripts/ci_guard.py`](scripts/ci_guard.py)、[`scripts/gen_specs.py`](scripts/gen_specs.py)、[`scripts/gen_ipc_bindings.py`](scripts/gen_ipc_bindings.py)、[`scripts/gen_i18n_types.py`](scripts/gen_i18n_types.py)、[`scripts/test-driver-e2e.py`](scripts/test-driver-e2e.py)、[`scripts/test-multiprocess-ledger.py`](scripts/test-multiprocess-ledger.py)、[`scripts/test-relay-engine-differential.py`](scripts/test-relay-engine-differential.py)
- **Rust 原生核心**：[`src-tauri/src/main.rs`](src-tauri/src/main.rs)、[`src-tauri/src/driver.rs`](src-tauri/src/driver.rs)、[`src-tauri/src/lock_rank.rs`](src-tauri/src/lock_rank.rs)、[`src-tauri/src/identities/switch_tx.rs`](src-tauri/src/identities/switch_tx.rs)、[`src-tauri/src/identities/unit_of_work.rs`](src-tauri/src/identities/unit_of_work.rs)、[`src-tauri/src/identities/orchestrator/relay_engine.rs`](src-tauri/src/identities/orchestrator/relay_engine.rs)、[`src-tauri/src/browser/kill_switch_fsm.rs`](src-tauri/src/browser/kill_switch_fsm.rs)、[`src-tauri/src/browser/loopback_http.rs`](src-tauri/src/browser/loopback_http.rs)、[`src-tauri/src/risk_check/yaml_ast.rs`](src-tauri/src/risk_check/yaml_ast.rs)
- **前端与双语**：[`src/main.tsx`](src/main.tsx)、[`src/ipc/client.ts`](src/ipc/client.ts)、[`src/i18n.ts`](src/i18n.ts)、[`src/identities.tsx`](src/identities.tsx)、[`src/index.css`](src/index.css)、[`src/locales/zh.yaml`](src/locales/zh.yaml)、[`src/locales/en.yaml`](src/locales/en.yaml)
- **CLI / 额度 / MV3**：[`scripts/claude-relay.ps1`](scripts/claude-relay.ps1)、[`scripts/claude-subagent.ps1`](scripts/claude-subagent.ps1)、[`scripts/claude_quota.py`](scripts/claude_quota.py)、[`scripts/claude_quota_online.py`](scripts/claude_quota_online.py)、[`browser-runtime/quota-bridge/manifest.json`](browser-runtime/quota-bridge/manifest.json)、[`browser-runtime/quota-bridge/background.v3.js`](browser-runtime/quota-bridge/background.v3.js)、[`browser-runtime/quota-bridge/content.js`](browser-runtime/quota-bridge/content.js)
