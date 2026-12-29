<!--
[INPUT]: Fixed v0.4.20 source (9809eeb00a146af8e496b8bc2440c5be2837057c), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, zero-interruption local host/wrapper/collector full hot-deployment, and verified Rust/Bun/Playwright/Python/CI-guard regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.20 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.20)：`2026-12-29T03:44:33Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.20` 固定到源码提交 [`9809eeb00a146af8e496b8bc2440c5be2837057c`](https://github.com/yq04/Claude-Local/commit/9809eeb00a146af8e496b8bc2440c5be2837057c)（`103` 项经审计与隐私扫描的变更与新增文件，含 `docs/RELEASE_NOTES_0.4.20.md`、`docs/archive/HANDOFF_v0.1_v0.4.19.md` 与 `scripts/ci_guard.py`）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.20_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.20/Claude-Local_0.4.20_x64-setup.exe)：`141,964,304` 字节，约 `135.39 MiB`。
- SHA-256：`bc64b5990a7b42b5280b6e7ae980b1d8fb565c198e532365f78693d9f14a8409`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.20/SHA256SUMS.txt)：`100` 字节，SHA-256 `ef43be4a8daba7988c060f9f136bd5d58ac318c90f84a97e35ad250326f51e90`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,784,128` 字节，SHA-256 `cc50b368a71a9e85fd14ef2db8729759932c83e568f10df19284bee4a2a716a4`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `769bcdc9d54d65e5fc521c0d8157161bc314b2dc770a7532193d8c0a6f164508`，偏移 `16819706`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,867,408` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.20` 全部 Phase 0 加固、元数据与发布文档定稿后）实测通过**：
   - L2 静态护栏、编码与隐私扫描：`python scripts/ci_guard.py --eol-mode=index` **PASS**（`tracked=619`、`bom_allowlist=3`、`version-parity` 6 处一致、`arch-invariants` 与 `prose-rot-and-budget` 全绿）；暂存区非归档新增行隐私正则审计 `0` 发现；Windows PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误。
   - 前端构建、双语目录、单测与布局：`bun test` **`264 pass`、`0 fail`**（`26` 个测试文件，`18,471` 项断言，含 `i18n.test.ts` **`2,717` 键** 1:1 双语对齐且英文值零 CJK，新增 `relay.error.accountExcluded` 与 `relay.error.accountInCooldown`）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过；`test-usage-statistics.mjs --layout-only` **`120/120` 布局组合通过**。
   - 全部 9 套离线合成 Python 套件（**`195/195 OK`**，本机不运行会改动系统设置的 `scripts/test-windows.py`）：[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`46/46 OK`**、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py) **`61/61 OK`**、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py) **`48/48 OK`**、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py) **`9/9 OK`**、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK`、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) `9/9 OK`、`scripts/test-fetch-browser.py` `4/4 OK`、`scripts/test-migrate-local-data.py` `11/11 OK`、`scripts/test-quota-runtime.py` `3/3 OK`。
   - 严格 Clippy 与锁定 Release Rust 单测：`RUSTFLAGS="-D warnings" cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings` **EXIT 0（0 error / 0 warning）**；`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`533 passed`、`0 failed`、`2 ignored`**（及升版定稿后 `local_edition_tests` **`2/2 passed`**，仅 MSVC `linker_messages`）。
   - 本机零中断全量热部署验证：在桌面端 `claude-local.exe` 已退出（运行实例数为 `0`）的前提下执行 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1)、经 Python `subprocess.run` stdin 调用已部署中性 `v0.4.20` 二进制的 `--orchestrate` `install_wrappers`，并原子替换同步 `~/.local/bin/claude_quota.py` 与 `~/.local/bin/quota_archive.py`；**全路径 SHA-256 100% 一致**：
     - `claude-local.exe`（中性构建 == 安装目录）：`cc50b368a71a9e85fd14ef2db8729759932c83e568f10df19284bee4a2a716a4`
     - `claude_quota.py`（仓库 == 安装目录 == `~/.local/bin`）：`0e3f71d6d655f99c590cbc02f6aed112c7b8f1b02f464f0369f65c5ebb3d87a6`
     - `claude-relay.ps1`（仓库 == `~/.local/bin`）：`2c9a11fc2704a66ba70fc89ce0497cf723d47cb137f23e2bd7ca9c8a96faae66`
     - `claude-subagent.ps1`（仓库 == `~/.local/bin`）：`75ead08abb2be676c30432028408ccc7beb99b7453f0348d00c147da2586e06f`
     - `quota_archive.py`（仓库 == 安装目录 == `~/.local/bin`）：`a9b44c0e41316281756630d8d36f9233761bc9d45f24c719f884a01382fcff79`
     - 部署前后全部在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），且 `~/.claude/settings.json` SHA-256 零修改。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.20.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串、`banned_identities.json` 与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.19`、`v0.4.18`、`v0.4.17`、`v0.4.16`、`v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
