<!--
[INPUT]: Fixed v0.4.18 source (5455705bc5593ecd36cc36455ca64646d9a93fe2), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, non-disruptive local wrapper sync, and verified Rust/Bun/Playwright/MV3/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.18 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.18)：`2026-12-28T07:27:22Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.18` 固定到源码提交 [`5455705bc5593ecd36cc36455ca64646d9a93fe2`](https://github.com/yq04/Claude-Local/commit/5455705bc5593ecd36cc36455ca64646d9a93fe2)（`76` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.18_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.18/Claude-Local_0.4.18_x64-setup.exe)：`141,927,391` 字节，约 `135.35 MiB`。
- SHA-256：`103c01c716f1bdba4947aade3c1552ef70a4a6c87a205785c2288da1593587ce`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.18/SHA256SUMS.txt)：`100` 字节，SHA-256 `3ffa60ff472da374754b954328f2f2daed2d1624751f63c0b05c72782256b988`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,636,672` 字节，SHA-256 `b2cbfa3c23858570e797ca61f5b5651e45779360035484cf416da764bf5f976e`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `6077fa5bbf69c35d483dd7dd80e7face9b8fd1de95320645724dde96cec26a69`，偏移 `16701426`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,688,649` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.18` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`76` 项阶段一已提交源码与文档严格保持编码契约（`scripts/claude-relay.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `75` 项含 `scripts/claude-cli.ps1` 全部保持 UTF-8 无 BOM + 纯 LF），`0` CRLF、`0` BOM 失配、Windows PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误、`git diff --check` 零告警，工作站路径/主机名/真实邮箱/账号标识模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`261 pass`、`0 fail`**（`26` 个测试文件，`18,333` 项断言，含 `i18n.test.ts` **`2,707` 键** 1:1 双语对齐且英文值零 CJK，以及封禁归档区硬排除、纯净度强熔断移除、`sing-box` v1.11–1.13+、Shadowrocket `always-real-ip` 收窄、Mihomo `modelcontextprotocol.io`/NCSI/NTP/`2607:6bc0::/48`、CVE-2025-59536 / CVE-2026-21852 供应链审计与 `global_ipv6_active` 回归）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - Playwright / MV3 UI 几何与交互回归：`test-identities-ui.ts`（`76` checks）、`--warming-only`（`29` checks）、`--online-only`（`10` checks）、`--wakeup-only`（`13` checks）、`test-usage-statistics.mjs`（`38` checks）、`--layout-only`（`120` checks，10 页 × 双语 × 双侧栏 × 3 视口）、`--usage-reliability-only`（`11` checks / `8` layouts）、`test-local-shell.mjs --monitor-only`（`12` HUD 组合 0 裁切）、`test-quota-browser-bridge.mjs`（MV3 `background.v2.js` + `protocolVersion=2`）全部通过；合成封禁归档区核验通过（默认折叠、展开后 `.identity-card` 严格 `166×286` 且零 `transform` transition、`1040×820` 下 `820 === 820` 零横滚、直开申诉浏览器与用量页「定位卡片」自动展开高亮）。
   - 全部 9 套离线合成 Python 套件（**`178/178 OK`**，本机不运行会改动系统设置的 `scripts/test-windows.py`）：核心 6 套 **`160/160 OK`**（[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) `44/44 OK`、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK`、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) `9/9 OK`、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py) `7/7 OK`、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py) `53/53 OK`、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py) `43/43 OK`）与附加 3 套 **`18/18 OK`**（`test-fetch-browser.py` `4/4 OK`、`test-migrate-local-data.py` `11/11 OK`、`test-quota-runtime.py` `3/3 OK`）。
   - 锁定 Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`511 passed`、`0 failed`、`2 ignored`**（及升版定稿后 `local_edition_tests` `2/2 passed`，全套 `513` 项编译内建单测零 Rust 源码警告，仅 MSVC `linker_messages`）。
   - 本机零中断包装同步与宿主部署状态：检测本机桌面端 `claude-local.exe` 正在运行，严格遵守不终止运行中桌面端与 CLI 会话红线（`desktop_hot_deploy=deferred_running_gui`，待托盘退出后通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 补落中性宿主 `.exe`）；使用刚构建的中性 `v0.4.18` 二进制执行 `--orchestrate` `install_wrappers` 无中断同步 `~/.local/bin/{claude-relay.ps1,claude-subagent.ps1}`（与仓库 `scripts/` 及 `~/.local/bin/claude_quota.py` 字节级 SHA-256 均 100% 一致），全程在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），未改写 `~/.claude/settings.json`。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.18.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.17`、`v0.4.16`、`v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
