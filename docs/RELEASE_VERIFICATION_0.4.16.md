<!--
[INPUT]: Fixed v0.4.16 source (b37e3c37aee5075764a554ac77a674e8096d5d85), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, local deployment/wrapper sync, and verified Rust/Bun/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.16 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.16)：`2026-12-23T09:08:31Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.16` 固定到源码提交 [`b37e3c37aee5075764a554ac77a674e8096d5d85`](https://github.com/yq04/Claude-Local/commit/b37e3c37aee5075764a554ac77a674e8096d5d85)（`30` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.16_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.16/Claude-Local_0.4.16_x64-setup.exe)：`141,946,117` 字节，约 `135.37 MiB`。
- SHA-256：`828a11229a1ffcf1d4dc757b4a29a998f677a0b8ad0de8d0ac1073efa46dd5ec`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.16/SHA256SUMS.txt)：`100` 字节，SHA-256 `8695d24376770e65e5e9a4be628776c59ebce781ae387acb62c0b4d784ecfe2d`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,483,584` 字节，SHA-256 `01d3bf027b4fb54c751766b16d610c574d272d5fe3bbf580d29a6e606ba3c9df`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `285259a8e48e0e50680eb54239041edf3624480be567d8ca4160cb069c188ca9`，偏移 `16567970`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,489,727` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.16` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`30` 项阶段一已提交源码与文档严格保持编码契约（仅 `scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `28` 项全部保持 UTF-8 无 BOM + 纯 LF），`0` CRLF、`0` BOM 失配、PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误、`git diff --check` 零告警，工作站路径/真实邮箱/账号标识模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`251 pass`、`0 fail`**（`26` 个测试文件，含 `i18n.test.ts` `2,660` 键 1:1 双语对齐且英文值零 CJK，以及 `risk-model.test.ts` 新增命令拼接守卫阻断、父域/裸 IPv6 `NO_PROXY`、`Clash Mi` `proxy-server-nameserver` 与四端手机规则/非法客户端回归）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过；四端手机 `Clash Mi` / `Stash` 配置经真实 `mihomo -t` 语法核验通过。
   - 全部 6 套离线合成 Python 套件（**`154/154 OK`**）：[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py)（**`40/40 OK`**，覆盖 PS 5.1/7 `JavaScriptSerializer` 字典解析与 `skipDangerousModePermissionPrompt` 严格解耦、`-ReadOnly` `--tools Read,Grep,Glob --strict-mcp-config` 外部 MCP 写隔离、主 `~/.claude` 无归属 `-Resume` 阻断、`claude-relay.ps1` 30 域 + 父域 + 裸 IPv6 `::1` `NO_PROXY` 校验、预启动跨号切号剥离 `--resume`/`--fork-session` 及 `.cmd` 垫片无尖括号内联提示）、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py)（`7/7 OK`）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py)（`51/51 OK`）与 [`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py)（`43/43 OK`）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`489 passed`、`0 failed`、`2 ignored`**（及升版后 `local_edition_tests`、`install_wrappers` 共 `491` 项编译内建单测校验通过），零源码编译警告（覆盖槽位 `bypassPermissions` 严格解耦、`permissions`/`hooks` 深度合并、18 项良性 `CLAUDE_CODE_*` 取值校验、`awsCredentialExport`/`gcpAuthRefresh` 剥离与审计、`acct:` 复合键裁剪、受控本地守卫零元字符词法分词及 `store.rs` `NO_PROXY`-only/父域/裸 IPv6 归一化）。
   - 本机无中断热更新与包装同步：在桌面端未运行的前提下通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 部署中性 `0.4.16` 宿主（`%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` SHA-256 与构建产物 100% 一致），并经 `--orchestrate` `install_wrappers` 同步更新 `~/.local/bin/{claude-relay.ps1,claude-subagent.ps1}`（与仓库 `scripts/` 字节级 SHA-256 100% 一致），全程保持在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），未改写 `~/.claude/settings.json`。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.16.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
