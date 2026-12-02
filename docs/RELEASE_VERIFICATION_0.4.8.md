<!--
[INPUT]: Fixed v0.4.8 source (da304ccfe532deb66cd70bc6074cab1815d6ef76), neutral custom-protocol NSIS build, extracted-payload audit, GitHub digests, live-verified pre-bump local deployment & purified quota-bridge directory, and verified Rust/Bun/MV3/Playwright/Python/E2E regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.8 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.8)：`2026-12-02T04:23:44Z` 发布为 Latest，非草稿、非预发布。
- 标签 `v0.4.8` 固定到源码提交 [`da304ccfe532deb66cd70bc6074cab1815d6ef76`](https://github.com/yq04/Claude-Local/commit/da304ccfe532deb66cd70bc6074cab1815d6ef76)（`41` 项经审计与隐私扫描的变更、重命名与新增文件，含 `background.js -> background.v2.js` 重命名）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.8_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.8/Claude-Local_0.4.8_x64-setup.exe)：`141,687,280` 字节，约 `135.12 MiB`。
- SHA-256：`39bd6f561cc0cc8b580c505b4069eb8c91967f6cd0a665d6980a61cc57387ffe`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.8/SHA256SUMS.txt)：`99` 字节，SHA-256 `ac719cb8de14a348b9758fbfc90350c58e4b7f7ab04753b86346c1d72e90d1cd`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`19,574,784` 字节，SHA-256 `59c3675a01dd7d92ed6943637382bcbfda14b158d4320a55a11c2b371724cdda`）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`467,525,775` 字节）、`7` 项外置私有路径标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.8` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`41` 项阶段一已提交源码与文档通过编码校验（全部保持 UTF-8 无 BOM + 纯 LF，`BAD_ENC=[]`）与工作站路径/凭据模式扫描（`LEAKS=[]`）。
   - 前端构建、双语目录与单测：`bun test` **`239 pass`、`0 fail`**（`26` 个测试文件、`16,547` 次 `expect()` 断言，包含 `i18n.test.ts` `2,561` 键 1:1 双语对齐且英文零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`671` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - MV3 原地升级、合成 UI、离线 Python 与黑盒端到端回归：
     - `node scripts/test-quota-browser-bridge.mjs` 与 `node scripts/test-quota-integration.mjs` 通过（覆盖真实 Chromium 148 下模拟 `v0.2.0` 旧扩展预热非空 `ScriptCache` 后原地升级首次激活 `background.v2.js`、单删 `ScriptCache` 首启自愈、`/bridge-diagnostic` 零写权快失败与全阶段 `cf-mitigated: challenge` 有界复核）；
     - `bun run test:identities` **`76/76 passed`**、`node scripts/test-local-shell.mjs`（`.identity-card` `166×286`、`errors: []`）与 `node scripts/test-usage-statistics.mjs`（默认与 `--quick-only`）通过；
     - `8` 套核心离线合成 Python 测试 **`131/131 OK`**（含 [`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK` 真实 `pwsh` 沙盒清理与故障自动回滚、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) `9/9 OK`、`test-claude-quota-local.py` `50/50 OK`、`test-claude-quota-online.py` `43/43 OK`、`test-quota-archive.py` `7/7 OK`、`test-fetch-browser.py` `4/4 OK`、`test-quota-runtime.py` `3/3 OK`、`test-migrate-local-data.py` `11/11 OK`；`scripts/claude-{relay,subagent}.ps1` 自 `v0.4.7` 零变更）；
     - 面向最终中性 `0.4.8` 宿主的定向黑盒 E2E `bun run scripts/e2e/run.ts --mode target --feature E2E-07,E2E-09 --json` **`27/27 pass`、`0 fail`、`0 baseline_gap`、`coverageOk: true`、`hostSafety.ok: true`**。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`455 passed`、`0 failed`、`2 ignored`**，零源码编译警告。

## 本机运行对账与零中断边界

- 本版全部功能代码（P0+P1+P2）已于发版前完成实机热更新部署（`%LOCALAPPDATA%\Programs\Claude-Local\browser-runtime\quota-bridge\` 已净化为干净 3 文件 `background.v2.js` / `content.js` / `manifest.json`，全部历史 `.backup-*` 与旧 `background.js` 已自动清扫），并经所有者实机确认网页额度与重置同步恢复正常。
- 升版 `0.4.8` 中性打包与发布全程在独立隔离构建目录执行，未强杀运行中的桌面端 `claude-local.exe` 与在线 `claude.exe` 会话，未修改 `~/.claude/settings.json` 或任何系统/代理规则（CLI 包装脚本自 `v0.4.7` 无改动）。如需刷新本机桌面端左下角显示版本号至 `v0.4.8`，退出托盘后执行 `bun run deploy:local` 即可一键替换中性 `0.4.8` 宿主。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.8.md)。数据与安全边界 100% 向下兼容：`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
