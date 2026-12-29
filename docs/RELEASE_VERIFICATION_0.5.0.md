<!--
[INPUT]: Fixed v0.5.0 source (5366d6614e5ba1df18bd1626d94582147bc177b2), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, zero-interruption local host/wrapper/collector/MV3 v3 full hot-deployment, and verified Rust/Bun/Playwright/Python/CI-guard regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.5.0 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.5.0)：`2026-12-29T05:56:36Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.5.0` 固定到源码提交 [`5366d6614e5ba1df18bd1626d94582147bc177b2`](https://github.com/yq04/Claude-Local/commit/5366d6614e5ba1df18bd1626d94582147bc177b2)（`188` 项经审计与隐私扫描的变更与新增文件，涵盖 Phase 1–5 全部架构改造、`spec/*.json`、3 套零依赖代码生成器、`feature-map.json`、`docs/formal/*.tla`、`skills/cl-*/SKILL.md` 与 `docs/RELEASE_NOTES_0.5.0.md`）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.5.0_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.5.0/Claude-Local_0.5.0_x64-setup.exe)：`142,182,415` 字节，约 `135.60 MiB`。
- SHA-256：`4b91593fe7f7adea1c77a3d953c9e29270401282ebce4aa9b4542720cc19b807`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.5.0/SHA256SUMS.txt)：`99` 字节，SHA-256 `2125f3da4e94f147ca46525ca174eb3cfe3d139f1078cc7b99acbe68613b9c0e`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`21,246,976` 字节，SHA-256 `3fd62c876b07594f7a58e2789560ca89bb94f5521da3df82fc5bfe66be91d5ba`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `30ab4617ea20f2cbfa05f24b4f4426e7b4ad05a828e57ab032fc164bfa632ce5`，偏移 `17203522`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`469,348,884` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.5.0` 全部 Phase 1–5 改造、元数据与发布文档定稿后）实测通过**：
   - L2 静态护栏、代码生成零漂移与编码扫描：`python scripts/ci_guard.py --eol-mode=index` **6/6 PASS**（`encoding-and-eol` `tracked=684`、`bom_allowlist=3`、`version-parity` 6 处一致、`spec-codegen-drift` 3 套生成器零漂移、`arch-invariants`、`feature-map` 112/112 命令全覆盖、`prose-rot-and-budget` 全绿）。
   - 前端构建、双语目录、单测与布局：`bun test` **`273 pass`、`0 fail`**（`29` 个测试文件，`18,597` 项断言，含 `i18n.test.ts` **`2,717` 键** 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`689` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过；Playwright `scripts/test-usage-statistics.mjs --layout-only` **`120/120` 布局组合通过**、`scripts/test-identities-ui.ts` **`76` 项检查全部通过**。
   - 全部 12 套离线合成与真后端 Python 套件（**`204/204 OK`**，`0 skipped`，本机不运行会改动系统设置的 `scripts/test-windows.py`）：[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py) **`62/62 OK`**、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py) **`48/48 OK`**、[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`46/46 OK`**（含 30 域 `NO_PROXY` 跨端一致性验证）、[`scripts/test-migrate-local-data.py`](../scripts/test-migrate-local-data.py) **`11/11 OK`**、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py) **`9/9 OK`**、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) **`9/9 OK`**、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK`、[`scripts/test-fetch-browser.py`](../scripts/test-fetch-browser.py) `4/4 OK`、[`scripts/test-quota-runtime.py`](../scripts/test-quota-runtime.py) `3/3 OK`、[`scripts/test-driver-e2e.py`](../scripts/test-driver-e2e.py) **`3/3 OK`**（无头 `--driver`/`--driver-http` 真后端零跳过）、[`scripts/test-relay-engine-differential.py`](../scripts/test-relay-engine-differential.py) **`3/3 OK`**（PS1↔Rust 差分零漂移）、[`scripts/test-multiprocess-ledger.py`](../scripts/test-multiprocess-ledger.py) **`2/2 OK`**（6 并发进程跨进程锁压测）。
   - 严格 Clippy 与锁定 Release Rust 单测：在不设置 `CARGO_LOCAL_SKIP_DIST_FRESHNESS`（实测 `build.rs` `dist/` 新鲜度门禁）前提下，`RUSTFLAGS="-D warnings" cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings` **EXIT 0（0 error / 0 warning）**；`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`580 passed`、`0 failed`、`2 ignored`**（共 `582` 项单测，仅 MSVC `linker_messages`）。
   - 本机零中断全量热部署验证：在桌面端 `claude-local.exe` 已退出（运行实例数为 `0`）的前提下执行 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1)、经 Python `subprocess.run` stdin 调用已部署中性 `v0.5.0` 二进制的 `--orchestrate` `install_wrappers`，并原子替换同步 `~/.local/bin/claude_quota.py` 与 `~/.local/bin/quota_archive.py`；已退役的 `background.v2.js` 确认清理移除（`v2_present == false`）；**6 路核心文件 SHA-256 100% 字节一致**：
     - `claude-local.exe`（中性构建 == 安装目录）：`3fd62c876b07594f7a58e2789560ca89bb94f5521da3df82fc5bfe66be91d5ba`
     - `claude_quota.py`（仓库 == 安装目录 == `~/.local/bin`）：`cd828af9318708edbf642cbaa9e75d98f7ec79010f79372d7085cda1b9577e66`
     - `quota_archive.py`（仓库 == 安装目录 == `~/.local/bin`）：`a9b44c0e41316281756630d8d36f9233761bc9d45f24c719f884a01382fcff79`
     - `claude-relay.ps1`（仓库 == `~/.local/bin`）：`c4cfb3baeec9e09e2b99dbf54a614280b3c0ea18e598801b81d4d0ad1d830d5f`
     - `claude-subagent.ps1`（仓库 == `~/.local/bin`）：`7f41d2cb35f36630c24d3e929de1754a220b193378e0d4c0af52f251733d371e`
     - `background.v3.js`（仓库 == 安装目录）：`be7b056b1eb1ce0df26b5c666f28640f6d812ba62ad626db3066aaa3cfb913f2`
     - 部署前后全部在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），且 `~/.claude/settings.json` SHA-256 零修改。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.5.0.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、Python 唯一账本写者、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串、`banned_identities.json` 与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.20`、`v0.4.19`、`v0.4.18`、`v0.4.17`、`v0.4.16`、`v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
