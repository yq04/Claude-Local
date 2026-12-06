<!--
[INPUT]: Fixed v0.4.10 source (65f4ac9f79c95630a774db5dee238e442ec56524), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, live local deployment verification of the neutral v0.4.10 host & CLI wrappers, and verified Rust/Bun/Playwright/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.10 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.10)：`2026-12-06T17:07:34Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.10` 固定到源码提交 [`65f4ac9f79c95630a774db5dee238e442ec56524`](https://github.com/yq04/Claude-Local/commit/65f4ac9f79c95630a774db5dee238e442ec56524)（`52` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.10_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.10/Claude-Local_0.4.10_x64-setup.exe)：`141,813,419` 字节，约 `135.24 MiB`。
- SHA-256：`1f39f664f1db284045cc164cb8fe6e260f3d3b0b18c622d2fe6eb763a432bfa1`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.10/SHA256SUMS.txt)：`100` 字节，SHA-256 `18552ba58c6738e9201add21f99a2160cddaf893c0732ba71f5cb1b4033d1496`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,093,952` 字节，SHA-256 `284cdf24494a75d6c28dd3586db412a4b00b7911a1d8b073bee2201a74c88667`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `db7589fae9bd02ff060c7a5d5ec495981ee73bdb48c137ea256f2683bbcd3c5f`，偏移 `16241722`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,078,513` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.10` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`52` 项阶段一已提交源码与文档通过编码校验（`scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `50` 项全部保持 UTF-8 无 BOM + 纯 LF，`Encoding issues: []`）与工作站路径/真实邮箱/真实公网 IP 模式扫描（`Privacy issues: []`）。
   - 前端构建、双语目录与单测：`bun test` **`249 pass`、`0 fail`**（`26` 个测试文件，含 `i18n.test.ts` `2,624` 键 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`671` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - 合成 UI 与离线 Python 回归：
     - `bun run test:identities` **`76/76 passed`**、`node --experimental-strip-types scripts/test-browser-verification.ts`（`OK`）、`node scripts/test-local-shell.mjs` 与 `node scripts/test-usage-statistics.mjs --quick-only` 全部通过；明暗双主题 `760px`/`1040px` Playwright Mock IPC 面板验收（`RiskVerificationPanel` 全景巡检与 `BrowserPanel` 迁移确认门禁）全部通过；
     - 核心离线合成 Python 套件全部通过：[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、`test-claude-quota-local.py`、`test-claude-quota-online.py`、`test-quota-archive.py`、`test-fetch-browser.py`、`test-quota-runtime.py`、`test-migrate-local-data.py`（全部 `OK`），以及 [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`36/36 OK`**（覆盖 PowerShell 5.1/7 双引擎 AST、BOM/LF、双大小写用户 `--settings` 合并、接力换号切端口重写与代理→无代理槽位回收回归）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`475 passed`、`0 failed`、`2 ignored`**，零源码编译警告。

## 本机部署对账与零中断边界

- 在本机 `claude-local.exe` 与 `claude.exe` 均已正常退出后，已通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 直接部署本次中性构建产出的 `v0.4.10` 宿主，已安装 `%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` SHA-256（`284cdf24494a75d6c28dd3586db412a4b00b7911a1d8b073bee2201a74c88667`）与中性构建产物 100% 一致；根目录旧 `.backup-*` 为 `0`、过时 `dist/` 已清除、`browser-runtime\quota-bridge\` 保持干净 3 文件（`background.v2.js` / `content.js` / `manifest.json`）。
- 已通过已安装 `v0.4.10` 宿主执行 `--orchestrate` `install_wrappers`（`ok: true`）与 `status`（`ok: true`，`slotProxies` 中零 `"current"` 键），并核对已安装 `~/.local/bin/claude-relay.ps1`（SHA-256 前缀 `cab144c23835bca9`）与 `~/.local/bin/claude-subagent.ps1`（SHA-256 前缀 `a11b02cb1d4e71ae`）与仓库脚本 100% 一致；全程未修改 `~/.claude/settings.json` 或强杀运行中进程。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.10.md)。数据与安全边界 100% 向下兼容：`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
