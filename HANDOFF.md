<!--
[INPUT]: Immutable v0.4.20 Latest release (Stage-1 9809eeb00a146af8e496b8bc2440c5be2837057c, published 2026-12-29T03:44:33Z, local zero-interruption hot-deployment verified; see docs/RELEASE_NOTES_0.4.20.md and docs/RELEASE_VERIFICATION_0.4.20.md).
[OUTPUT]: Lean active session handoff (<= 18 KB) covering current baseline, product/persistence hard boundaries, active blockers, Phase 0->5 roadmap, release checklist and irreducible operational redlines.
[POS]: Root active handoff for zero-context sessions; historical v0.1.0-v0.4.19 log is archived verbatim at docs/archive/HANDOFF_v0.1_v0.4.19.md and workstation-private receipts stay strictly in gitignored .local/.
[PROTOCOL]: Keep HANDOFF.md <= 28 KB (target <= 18 KB) and UTF-8 no-BOM + pure LF; never append chronological changelogs here — convert recurring bugs into L1-L4 machine constraints (`scripts/ci_guard.py` / tests / specs) and verify with `python scripts/ci_guard.py`.
-->
# Claude-Local 活动会话交接（HANDOFF.md）

> **历史完整归档**：`v0.1.0` 至 `v0.4.19` 全部 58 个迭代章节、交付细节与历史文件清单已无损归档至 [`docs/archive/HANDOFF_v0.1_v0.4.19.md`](docs/archive/HANDOFF_v0.1_v0.4.19.md)（658.7 KB / 1,476 行）。
> **本机私有交接（Git 忽略）**：工作站绝对路径、本机代理节点/Clash 覆写、外置 Magpie/子代理工具链、移动端配置与本地部署备份路径一律保存在 `.local/tasks/20261112-session-handoff/HANDOFF.local.md`，**严禁写入任何受 Git 跟踪文件**。

---

## 1. 当前基线与本轮 Phase 0 进展

- **当前已发布不可变基线（`v0.4.20` Latest）**：`v0.4.20` 已于 `2026-12-29T03:44:33Z` 发布为 GitHub Release `Latest`（非草稿、非预发布），带附注标签固定于 [`9809eeb00a146af8e496b8bc2440c5be2837057c`](https://github.com/yq04/Claude-Local/commit/9809eeb00a146af8e496b8bc2440c5be2837057c)（`103` 文件），服务端两项资产摘要与本地 `111` 文件中性 NSIS 包 100% 一致，且已完成本机零中断全量热部署（详见 [`docs/RELEASE_NOTES_0.4.20.md`](docs/RELEASE_NOTES_0.4.20.md) 与 [`docs/RELEASE_VERIFICATION_0.4.20.md`](docs/RELEASE_VERIFICATION_0.4.20.md)）。历史标签 `v0.3.2`–`v0.4.19`（`v0.4.19` 固定于 `a4fe4340818f851317a3b089fb169a8828522dae`；`v0.3.4` 跳过未发）均不可移动或覆写。
- **接手首要命令**：任何新会话开始前先执行 `git status --short && git log -n 3 --oneline` 核对工作区；`AGENTS.md` 含本地未提交规则，**严禁**执行 `git add .`、`git commit -a`、`git reset --hard` 或暂存 `AGENTS.md` 与 `.local/`。
- **本轮 Phase 0 已落地护栏（Harness Engineering 起步）**：
  1. 新增纯标准库 L2 静态护栏 [`scripts/ci_guard.py`](scripts/ci_guard.py)（强制守卫 UTF-8 BOM 白名单、0 CRLF、6 处版本号对齐、防封/架构禁入符号与环境变量注入、锚定隐私路径、`HANDOFF.md <= 28 KB` 体积预算、核心文档相对路径断链与 Prose-Rot 回归）。
  2. 补齐 [`.github/workflows/checks.yml`](.github/workflows/checks.yml) CI 盲区：接入 `python scripts/ci_guard.py`、`python scripts/test-cli-orchestrator-scripts.py`、`RUSTFLAGS="-D warnings"` 以及 `cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings`（并安装 `clippy` 组件）。
  3. 归档旧版 `HANDOFF.md`（658.7 KB → 本文 ≤ 18 KB，瘦身 >97%），清除 `CLAUDE.md`（移除已删 `task-handoff.tsx`）与 `scripts/CLAUDE.md`（移除 `180×286` 旧尺寸与已废弃 `CLAUDE_LOCAL_RELAY_*` 活跃导出描述）的散文腐化，并同步推进跨端 P0/P1 安全与正确性加固。

---

## 2. 产品与持久化硬边界（以机器门禁与 `AGENTS.md` 为准）

1. **产品身份与零上游依赖**：独立 Windows x64 产品 `Claude-Local`（`claude-local.exe` / `ai.local.claude-local` / `Claude-Local-Browser`），保留原始 MIT 与第三方声明（[`LICENSE`](LICENSE)、[`NOTICE.md`](NOTICE.md)、[`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md)）；不添加上游同步、自动更新插件（`tauri_plugin_updater`/`tauri_plugin_process`）或外链编辑；已取消的单账号 `.bagapack`/`CLPACK01` 与已删 `TaskHandoff` 永不复建（由 [`src-tauri/src/local_edition_tests.rs`](src-tauri/src/local_edition_tests.rs) 与 [`scripts/ci_guard.py`](scripts/ci_guard.py) 静态守卫）。
2. **持久化格式兼容（永不破坏）**：保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version=3`（`%APPDATA%\ai.local.claude-local\identity-vault\identities.sqlite`）、账号 HMAC 规则、历史 `CCBaga` 浏览器种子域（`seed("0000...0001", 0) == 3857289292`）、7 项 [`scripts/runtime-resources.json`](scripts/runtime-resources.json) 清单与 `166×286` 身份卡片几何。
3. **`s13` 设备指纹连续性真实契约（已与源码/单测 1:1 对齐）**：
   - [`src-tauri/src/cleaner_config.rs`](src-tauri/src/cleaner_config.rs) 的 `ACCOUNT_KEYS` 清理账号与实验/特征缓存键（**包括** `cachedGrowthBookFeatures`、`cachedGrowthBookFeaturesAt`、`cachedGrowthBookFeaturesTimestamp`、`cachedStatsigGates`、`cachedDynamicConfigs`、`groveConfigCache`、`metricsStatusCacheByPrincipal`、`summonSidKey` 等），同时**严格保留**单机设备与客户端状态（`userID`、`machineID`、`anonymousId`、`remoteControlMachineId`、`numStartups`、`firstStartTime`、`tipsHistory`、`cachedExperimentData`、`projects`、`mcpServers`、`theme`），由 [`src-tauri/src/cleaner_tests.rs`](src-tauri/src/cleaner_tests.rs) `s13_account_cleanup_preserves_device_and_client_state` 直接锁定。
   - 跨号切换与切空（`Store::switch` / `empty` / `delete("current")`）经 [`src-tauri/src/cleaner_identity.rs`](src-tauri/src/cleaner_identity.rs) `maintain_account_caches` 执行异号 UUID 裁剪、无条件清理 `.claude/remote-settings.json` 与 `1p_failed_events.*.json`，并按 `record_id` 派生 1:1 确定性 HMAC 设备标识；历史 `LEGACY_SETTINGS_ARCHIVE_KEYS` 保留在 `allowed()` 验签白名单并在 `writable_source()` 投影剔除。
4. **单写者账本与静默安全边界**：Python（[`scripts/claude_quota.py`](scripts/claude_quota.py) / [`scripts/claude_quota_online.py`](scripts/claude_quota_online.py)）是 `quota_ledger.json` 与 `identity_summaries` 唯一写者（跨进程锁、原子替换、新锚点优先、Scenario G 活跃身份一致性校验）；禁止后台轮询 `/api/oauth/usage` 或在额度路径写 `.claude.json`；[`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) 中 `monitor` 悬浮窗保持 `create: false`。
5. **防封、零自曝与熔断收敛（`v0.4.18`–`v0.4.19` 现行策略）**：
   - **Kill-Switch 仅保留致命防线**：`tun_dropped`（TUN 掉线直连）、`country_drift` 与受限国家/地区；**严禁恢复**家宽/广播/机房/ASN 纯净度强熔断或「放行纯净度熔断」顶部横幅（纯净度/ASN 仅作只读观测诊断）。
   - **封禁/归档账号隔离**：状态存于 `identity-vault/banned_identities.json` 侧车（不改 SQLite `user_version=3`），硬阻断 CLI 切入/接力/续杯/查额，同时 100% 保留历史用量/日志并允许直开「申诉浏览器」。
   - **零自曝环境变量与默认交接**：严禁向 `claude.exe` 注入 `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` 或 `CLAUDE_LOCAL_RELAY_*`（接力状态经 `%APPDATA%\ai.local.claude-local\relay-live\relay-<pid>.json` + Win32 祖先 PID 链传递）；10 键 CLI 护盾默认注入 `DISABLE_TELEMETRY`/`DISABLE_ERROR_REPORTING`/`DO_NOT_TRACK`/`CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY`/`DISABLE_FEEDBACK_COMMAND`；跨号接力默认 `clean_handoff` 3.0，同出口或 `auth_failure`（5h 隔离）硬阻断 `fork_resume`。
   - **伴生浏览器 Chromium 148 & MV3 红线**：默认 `native_graphics: true`；严禁 `PROCESS_VM_READ`/`ReadProcessMemory`、严禁设置 `ssl.ech_enabled = false`、严禁禁用 `HappyEyeballsV3`、严禁 `--test-type`、严禁把 `Default/Service Worker/ScriptCache` 放回 `profile.rs::CACHE`、严禁 MV3 使用 `document_idle` 或匹配 `/cdn-cgi/challenge-platform/`；`LaunchPurpose::OAuth` 严格零扩展隔离。

---

## 3. 当前卡在哪

- **无技术阻塞**：`v0.4.20`（Phase 0 全栈排雷、防封加固与 L2 护栏）已正式发布为 `Latest` 并完成本机零中断热部署（`bun test` 264/264、`clippy -D warnings` 0 告警、Release Rust 533/533 + `local_edition_tests` 2/2、9 套离线 Python 195/195、`120/120` 布局、`111` 文件中性 NSIS 包 0 隐私发现、`missingClaudeCount == 0`、`~/.claude/settings.json` 零改动）。下一阶段进入 **Phase 1（L3 跨语言 Spec + Codegen、工具链与 `LockRank<R>`）**。
- **遗留工作区行尾提示**：Git 索引 `i/crlf = 0`，但本机旧工作树仍有若干未触碰的历史跟踪文件在磁盘为 CRLF；CI 干净检出为纯 LF，`scripts/ci_guard.py` 默认严格检测磁盘与索引（本机排查未改文件时可配合 `--eol-mode=index` 复核索引洁净度）。

---

## 4. 下一步演进路线（Phase 0 → Phase 5 行为保持重构与发版指引）

遵循「**先固底、再叠 P1 功能**」原则（避免继续向 6,316 行 `scripts/claude-relay.ps1` 堆叠业务逻辑或给并发缺陷打表面提醒补丁）：

| 阶段 | 核心目标 | 关键交付 |
| :---: | :--- | :--- |
| **Phase 0（已发 `v0.4.20`）** | 安全止血 + L2 CI 门禁 + 消除 Prose Rot | 跨端 P0/P1 安全加固；`scripts/ci_guard.py`；补齐 `checks.yml`（`test-cli-orchestrator-scripts.py` + `clippy` + `-D warnings`）；`HANDOFF.md` 归档瘦身至 ≤ 18 KB |
| **Phase 1** | L3 跨语言单一真源（Spec + Codegen）+ 工具链 | 建立 `spec/{models,routing,cli-shield,cleanroom-keys,ipc-errors,mv3-bridge}.json` + `codegen --check`；接入 Biome / Stylelint / Ruff / PSScriptAnalyzer；`build.rs` 校验 `dist/` 新鲜度；`LockRank<R>` 运行期锁序守卫 |
| **Phase 2** | 可执行 Feature Map + 无头 `--driver` + PS 瘦身 | `feature-map.json` 覆盖 112 命令与 10 页 `data-testid`；`--driver` / `--driver-http` 沙箱真后端桥消灭纯源码 grep E2E 与假 `mockIPC`；将 `claude-relay.ps1` JSONL/脱敏/状态/限流迁入 Rust `--orchestrate`（PS 缩为 `<600` 行薄壳） |
| **Phase 3** | L4 属性/形式化验证 + 零摩擦落地 P1 | `proptest`/`fast-check`/`hypothesis` + 4 个 TLA+ 状态机 + 真实多进程写账本压测、Failpoint 崩溃注入与 ConPTY 回归；随后低风险落地 P1（DPAPI 只读计数、SMHNR 注册表体检、Rust 版 `-Status`、仅走临时 `--settings` 的时区对齐） |
| **Phase 4–5** | 前端契约自动化与样式分层 | `tauri-specta` 生成类型安全 IPC 绑定；启用 React Compiler 与 `identities.tsx` 壳层拆解；CSS `@layer` 治理 `!important` 与类型安全 i18n |

### `v0.4.20+` 标准验证与发版速查（严禁并发跑 Vite / Cargo Release）

1. **升版 6 文件同步**：递增 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.lock`（**仅改 `name = "claude-local"` 条目**）、`docs/RELEASE_POLICY.md`、`.github/ISSUE_TEMPLATE/bug_report.yml`，并新增 `docs/RELEASE_NOTES_<ver>.md`；运行 `python scripts/ci_guard.py` 校验 0 漂移。
2. **串行验证顺序**（子 Shell 若缺全局 `bun` 可临时前置 `.local/build-tools/bun-portable` 至 `$env:PATH`；**本机严禁运行 `scripts/test-windows.py`**）：
   - `python scripts/ci_guard.py`
   - `bun test && bun run build && python scripts/browser_ui.py dist`（**必须先构建前端再编译 Rust `--features custom-protocol`**）
   - `cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings`
   - `RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1`
   - 离线 Python 套件：`test-runtime-resources.py`、`test-quota-runtime.py`、`test-quota-archive.py`、`test-audit-windows-package.py`、`test-claude-quota-local.py`、`test-claude-quota-online.py`、`test-cli-orchestrator-scripts.py`、`test-fetch-browser.py`、`test-migrate-local-data.py`（均以 `python scripts/<file>.py` 运行；`test-quota-ledger-integration.py` 为 `test-quota-integration.mjs` 子进程夹具，不可裸跑）
   - 串行 Playwright / E2E（当前子进程清代理并设 `NO_PROXY="127.0.0.1,localhost"`）：`node --experimental-strip-types scripts/test-identities-ui.ts`、`node scripts/test-usage-statistics.mjs --layout-only`、`bun run scripts/e2e/run.ts --mode target --json`
3. **中性打包、零中断热部署与两段式发布**：调用 [`scripts/build-windows-share.ps1`](scripts/build-windows-share.ps1)（`-PrivateMarkersFile` 放仓库外 JSON 对象且勿用通用英文词）；热部署前确认桌面端已从托盘退出且全程保持 `missingClaudeCount == 0`，经 `.NET ProcessStartInfo` / Python `subprocess.run` 向 `claude-local.exe --orchestrate` 的 `stdin` 传 `{"schema":1,"op":"install_wrappers"}` 并同步 `~/.local/bin/claude_quota.py`；Stage-1 提交打不可变 tag 并发 Release，Stage-2 另起提交写入 `docs/RELEASE_VERIFICATION_<ver>.md`。

---

## 5. 不可编译的极简操作红线（机器护栏之外的人工边界）

1. **活体 `claude.exe` 与伴生浏览器零中断**：测试、构建、热部署均绝不终止运行中 `claude.exe`；部署前后必须比对 `(Id, StartTime)` 断言 `missingClaudeCount == 0`；**严禁**代理直接改写用户 `~/.claude/settings.json`。
2. **UTF-8 BOM 与 PS 5.1 编码纪律**：受跟踪文本仅 `{scripts/claude-relay.ps1, scripts/claude-subagent.ps1, scripts/windows-region.ps1}` 保留 **UTF-8 WITH BOM + 纯 LF**（因三者均含中文且被 Windows PowerShell 5.1 直接按文件执行；`windows.rs` 已剥离 BOM），其余全部跟踪文本保持 **UTF-8 no-BOM + 纯 LF**；修改 `claude-{relay,subagent}.ps1` 后必须重编 Release `claude-local.exe`（刷新 `tooling.rs` `include_str!`）并执行 `install_wrappers`。
3. **全局锁偏序与零阻塞**：涉及多锁时严守 `Cleaner < SlotGate(字典序) < Browser::gate < LeafMutexes / .orchestrate.lock`，绝不持锁跨越网络或 45s 网页同步 `.await`。
4. **MV3 Service Worker 版本化**：每次修改 `browser-runtime/quota-bridge/background.v*.js` 协议或投影逻辑，必须递增文件名（`background.v2.js -> background.v3.js`）并严禁改动 `manifest.json` `"key"`（保持固定扩展 ID），同步更新 7 项 `runtime-resources.json` 与 Tauri 配置。
5. **模型侧零自曝与构建序**：严禁在 `~/.claude/CLAUDE.md`、项目记忆或任何进入 API 上下文的 Hook/检查点文本中写入产品名、切号或代理端口；`claude-local.exe --orchestrate` 为 GUI 子系统二进制，务必经 Python `subprocess.run` 或 `.NET ProcessStartInfo` 重定向 `stdin`/`stdout` 传 JSON（勿用 `pwsh` 裸管道）；工作区有未提交改动时启用 `/swarm` 须用 `workspace: "inherit"` 并保持写入文件正交。
6. **Self-Mutating Constraints 铁律**：今后每修一类 Bug，优先将其编译为 L1 类型、L2 `ci_guard.py`/单测断言、L3 Spec 或 L4 属性测试——**严禁把长篇排障流水账堆回 `HANDOFF.md`**。

---

## 6. 核心入口快速导航

- **规则与架构地图**：[`AGENTS.md`](AGENTS.md)（本地禁提）、[`CLAUDE.md`](CLAUDE.md)、[`docs/RELEASE_POLICY.md`](docs/RELEASE_POLICY.md)、[`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md)、[`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md)、[`docs/archive/HANDOFF_v0.1_v0.4.19.md`](docs/archive/HANDOFF_v0.1_v0.4.19.md)
- **CI 与静态/E2E 护栏**：[`.github/workflows/checks.yml`](.github/workflows/checks.yml)、[`.github/workflows/share-windows.yml`](.github/workflows/share-windows.yml)、[`scripts/ci_guard.py`](scripts/ci_guard.py)、[`scripts/runtime-resources.json`](scripts/runtime-resources.json)、[`scripts/e2e/run.ts`](scripts/e2e/run.ts)、[`src/i18n.test.ts`](src/i18n.test.ts)、[`src-tauri/src/local_edition_tests.rs`](src-tauri/src/local_edition_tests.rs)
- **Rust 原生核心**：[`src-tauri/src/main.rs`](src-tauri/src/main.rs)、[`src-tauri/src/cleaner.rs`](src-tauri/src/cleaner.rs)、[`src-tauri/src/cleaner_config.rs`](src-tauri/src/cleaner_config.rs)、[`src-tauri/src/cleaner_identity.rs`](src-tauri/src/cleaner_identity.rs)、[`src-tauri/src/windows_process.rs`](src-tauri/src/windows_process.rs)、[`src-tauri/src/quota_core.rs`](src-tauri/src/quota_core.rs)、[`src-tauri/src/identities/store.rs`](src-tauri/src/identities/store.rs)、[`src-tauri/src/identities/orchestrator/mod.rs`](src-tauri/src/identities/orchestrator/mod.rs)、[`src-tauri/src/browser/mod.rs`](src-tauri/src/browser/mod.rs)、[`src-tauri/src/browser/kill_switch.rs`](src-tauri/src/browser/kill_switch.rs)、[`src-tauri/src/risk_check/mod.rs`](src-tauri/src/risk_check/mod.rs)
- **前端与双语**：[`src/main.tsx`](src/main.tsx)、[`src/identities.tsx`](src/identities.tsx)、[`src/smart-relay-model.ts`](src/smart-relay-model.ts)、[`src/risk-model.ts`](src/risk-model.ts)、[`src/usage-model.ts`](src/usage-model.ts)、[`src/locales/zh.yaml`](src/locales/zh.yaml)、[`src/locales/en.yaml`](src/locales/en.yaml)
- **CLI / 额度采集 / MV3**：[`scripts/claude-relay.ps1`](scripts/claude-relay.ps1)、[`scripts/claude-subagent.ps1`](scripts/claude-subagent.ps1)、[`scripts/claude_quota.py`](scripts/claude_quota.py)、[`scripts/claude_quota_online.py`](scripts/claude_quota_online.py)、[`browser-runtime/quota-bridge/manifest.json`](browser-runtime/quota-bridge/manifest.json)、[`browser-runtime/quota-bridge/background.v2.js`](browser-runtime/quota-bridge/background.v2.js)、[`browser-runtime/quota-bridge/content.js`](browser-runtime/quota-bridge/content.js)
