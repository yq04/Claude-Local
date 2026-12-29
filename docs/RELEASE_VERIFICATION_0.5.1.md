<!--
[INPUT]: Fixed v0.5.1 source (a37dee4b87f58bea1c54f75b1b60874ed7ec0b3b), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, zero-interruption local host/wrapper/collector/MV3 v3 full hot-deployment, and verified Rust/Bun/Playwright/Python/CI-guard regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.5.1 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.5.1)：`2026-12-29T07:24:39Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.5.1` 固定到源码提交 [`a37dee4b87f58bea1c54f75b1b60874ed7ec0b3b`](https://github.com/yq04/Claude-Local/commit/a37dee4b87f58bea1c54f75b1b60874ed7ec0b3b)（`45` 项经审计与隐私扫描的变更与新增文件，涵盖界面 unlayered CSS 级联恢复、网络环境活跃 CLI 优先 fail-closed 连通性路由与通道展示、风控验证四大问题修复与只读目标切换器升级、6 处 `0.5.1` 版本同步与 `docs/RELEASE_NOTES_0.5.1.md`）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.5.1_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.5.1/Claude-Local_0.5.1_x64-setup.exe)：`142,120,991` 字节，约 `135.54 MiB`。
- SHA-256：`93093fbb01b7486b8912535be5fd611365e01beb73c0d4f8e7931d65c24334ad`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.5.1/SHA256SUMS.txt)：`99` 字节，SHA-256 `8239a1083c7cc9b57bc1c724958e2e8ef08cb390e4d4033db53b2275a812200b`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`21,324,288` 字节，SHA-256 `dee137e0b1fda9f89fdcf08d39459f0fcb67920b0b463bcf5437e71d47bbf269`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `7186276b2e977e6a1350e53fb6274bd66db3f2ecb020082c2ca87e4b3d6f3d0a`，偏移 `17269794`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`469,431,428` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.5.1` 全部修复、元数据与发布文档定稿后）实测通过**：
   - L2 静态护栏、代码生成零漂移与编码扫描：`python scripts/ci_guard.py --eol-mode=index` **6/6 PASS**（`encoding-and-eol`、`version-parity` 6 处对齐 `0.5.1`、`spec-codegen-drift` 3 套生成器零漂移、`arch-invariants`、`feature-map` 112/112 命令全覆盖、`prose-rot-and-budget` 全绿，`bom_allowlist=3`）。
   - 前端构建、双语目录、单测与视觉布局：`bun test` **`276 pass`、`0 fail`**（`30` 个测试文件，`18,754` 项断言，含新增 `src/vps.test.ts` 与 `src/risk-model.test.ts` 及 `i18n.test.ts` **`2,729` 键** 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`689` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过；Playwright `scripts/test-usage-statistics.mjs --layout-only` **`120/120` 布局组合通过**、`scripts/test-identities-ui.ts` **`76` 项检查全部通过**；合成夹具 `1280×860` 浅/深双主题目视复检覆盖用量分析、请求日志、浏览环境、身份管理、风控验证切换器与网络环境 4/4 连通性展示，零截断、零溢出、零排版瑕疵。
   - 全部 12 套离线合成与真后端 Python 套件（**`204/204 OK`**，`0 skipped`，本机不运行会改动系统设置的 `scripts/test-windows.py`）：[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py) **`62/62 OK`**、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py) **`48/48 OK`**、[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`46/46 OK`**、[`scripts/test-migrate-local-data.py`](../scripts/test-migrate-local-data.py) **`11/11 OK`**、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py) **`9/9 OK`**、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) **`9/9 OK`**、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK`、[`scripts/test-fetch-browser.py`](../scripts/test-fetch-browser.py) `4/4 OK`、[`scripts/test-quota-runtime.py`](../scripts/test-quota-runtime.py) `3/3 OK`、[`scripts/test-driver-e2e.py`](../scripts/test-driver-e2e.py) **`3/3 OK`**（无头 `--driver`/`--driver-http` 真后端零跳过）、[`scripts/test-relay-engine-differential.py`](../scripts/test-relay-engine-differential.py) **`3/3 OK`**（PS1↔Rust 差分零漂移）、[`scripts/test-multiprocess-ledger.py`](../scripts/test-multiprocess-ledger.py) **`2/2 OK`**（6 并发进程 792 次操作跨进程锁压测）。
   - 严格 Clippy 与锁定 Release Rust 单测：在不设置 `CARGO_LOCAL_SKIP_DIST_FRESHNESS`（实测 `build.rs` `dist/` 新鲜度门禁）前提下，`RUSTFLAGS="-D warnings" cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings` **EXIT 0（0 error / 0 warning）**；`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`590 passed`、`0 failed`、`2 ignored`**（共 `592` 项单测，含新增 7 项 `network_links` 与 3 项 `v0_5_1_*` 风控回归测试，仅 MSVC `linker_messages`）。
   - 本机零中断全量热部署验证：在桌面端 `claude-local.exe` 已退出（运行实例数为 `0`）的前提下执行 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1)、经 Python `subprocess.run` stdin 调用已部署中性 `v0.5.1` 二进制的 `--orchestrate` `install_wrappers`，并原子替换同步 `~/.local/bin/claude_quota.py` 与 `~/.local/bin/quota_archive.py`；已退役的 `background.v2.js` 确认不存在（`v2_present == false`）；**6 路核心文件 SHA-256 100% 字节一致**：
     - `claude-local.exe`（中性构建 == 安装目录）：`dee137e0b1fda9f89fdcf08d39459f0fcb67920b0b463bcf5437e71d47bbf269`
     - `claude_quota.py`（仓库 == 安装目录 == `~/.local/bin`）：`cd828af9318708edbf642cbaa9e75d98f7ec79010f79372d7085cda1b9577e66`
     - `quota_archive.py`（仓库 == 安装目录 == `~/.local/bin`）：`a9b44c0e41316281756630d8d36f9233761bc9d45f24c719f884a01382fcff79`
     - `claude-relay.ps1`（仓库 == `~/.local/bin`）：`c4cfb3baeec9e09e2b99dbf54a614280b3c0ea18e598801b81d4d0ad1d830d5f`
     - `claude-subagent.ps1`（仓库 == `~/.local/bin`）：`7f41d2cb35f36630c24d3e929de1754a220b193378e0d4c0af52f251733d371e`
     - `background.v3.js`（仓库 == 安装目录）：`be7b056b1eb1ce0df26b5c666f28640f6d812ba62ad626db3066aaa3cfb913f2`
     - 部署前后全部在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），且 `~/.claude/settings.json` SHA-256 零修改。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.5.1.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、Python 唯一账本写者、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串、`banned_identities.json` 与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.5.0`、`v0.4.20`、`v0.4.19` 及更早标签、安装包与校验文件保持不可变。
