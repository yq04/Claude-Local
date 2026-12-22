<!--
[INPUT]: Fixed v0.4.12 source (ed09cb6acd81651a00163d53d475919776672023), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, live local deployment verification of the neutral v0.4.12 host & CLI wrappers/statusLine collector, and verified Rust/Bun/Playwright/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.12 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.12)：`2026-12-22T01:48:41Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.12` 固定到源码提交 [`ed09cb6acd81651a00163d53d475919776672023`](https://github.com/yq04/Claude-Local/commit/ed09cb6acd81651a00163d53d475919776672023)（`37` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.12_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.12/Claude-Local_0.4.12_x64-setup.exe)：`141,929,087` 字节，约 `135.35 MiB`。
- SHA-256：`84ed93ba3822e57dbfbc5fd44df805796970e9b01411007c2faeb1adf781b018`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.12/SHA256SUMS.txt)：`100` 字节，SHA-256 `b8ab44e12ebe79012a1541691377d5ff11deec4a1b35901203ec340483f20b01`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,416,512` 字节，SHA-256 `17689cf75a5379aeaecd128cf3fa0b2a85ccaf1918aae4f06f1e3360fb2fbdc2`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `5dc61ea6f9d95c0d205d2c0a5540aa5eecf395603a4c6611e3c5870d1b8ab071`，偏移 `16503810`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,417,849` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.12` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`37` 项阶段一已提交源码与文档全部保持 UTF-8 无 BOM + 纯 LF（本版未改动 `scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1`，二者继续保持 UTF-8 WITH BOM + 纯 LF），`0` CRLF、`0` BOM 失配、`git diff --check` 零告警，工作站路径/真实邮箱模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`251 pass`、`0 fail`**（`26` 个测试文件，含 `i18n.test.ts` `2,660` 键 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - 合成 UI、MV3 与离线 Python 回归：
     - 串行 Playwright / MV3 套件：`node --experimental-strip-types scripts/test-identities-ui.ts` **`76/76 passed`**、`node scripts/test-usage-statistics.mjs --usage-reliability-only`（`11/11`，`8` 种布局）与 `--quick-only`（`16/16`）、`node scripts/test-local-shell.mjs`（`.identity-card` `166×286` 精确通过）、`node --experimental-strip-types scripts/test-browser-verification.ts` 与 `node scripts/test-quota-browser-bridge.mjs` 全部通过；
     - 核心离线合成 Python 套件（6 套件 **`152/152 OK`**）：[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py)（`7/7 OK`）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py)（`51/51 OK`，含 `opus-5-6` / `sonnet-5-6` 计费回归）、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py)（`43/43 OK`，含 `WAKEUP_MODELS` 回退链断言），以及 [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`38/38 OK`**（PowerShell 5.1/7 双引擎）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`485 passed`、`0 failed`、`2 ignored`**，零源码编译警告（新增 `opus-5-6` / `sonnet-5-6` 定价、`5.5 → 5.6` 默认模型归一与 `OrgPickMove` 缓存清理回归）。

## 本机部署对账与零中断边界

- 在本机 `claude-local.exe` 已正常退出、且无在线 `claude.exe` 会话被中断（`missingClaudeCount == 0`）的前提下，已通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 直接部署本次中性构建产出的 `v0.4.12` 宿主，已安装 `%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` SHA-256（`17689cf75a5379aeaecd128cf3fa0b2a85ccaf1918aae4f06f1e3360fb2fbdc2`）与中性构建产物 100% 一致；根目录与 `scripts/` 旧 `.backup-*` 为 `0`、过时 `dist/` 已清除、`browser-runtime\quota-bridge\` 保持干净 3 文件（`background.v2.js` / `content.js` / `manifest.json`）。
- 已通过已安装 `v0.4.12` 宿主执行 `--orchestrate` `install_wrappers`（`ok: true`）与 `status`（`ok: true`，`slotProxies` 中零 `"current"` 键，既有持久化默认 CLI 模型已自动归一为 `claude-opus-5-6`），并核对已安装 `~/.local/bin/claude-relay.ps1`（SHA-256 前缀 `abf598e7eaad359a`）、`~/.local/bin/claude-subagent.ps1`（SHA-256 前缀 `7086c1efa5ad3b23`）以及 `%LOCALAPPDATA%\Programs\Claude-Local\scripts\claude_quota.py` 与原子同步后的 `~/.local/bin/claude_quota.py`（SHA-256 前缀 `967f0bbda8479195`）均与仓库脚本 100% 一致；全程未修改 `~/.claude/settings.json` 或强杀运行中进程。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.12.md)。数据与安全边界 100% 向下兼容：`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
