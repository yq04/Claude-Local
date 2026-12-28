<!--
[INPUT]: Fixed v0.4.19 source (a4fe4340818f851317a3b089fb169a8828522dae), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, zero-interruption local host/wrapper/collector full hot-deployment, and verified Rust/Bun/Playwright/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.19 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.19)：`2026-12-28T08:27:56Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.19` 固定到源码提交 [`a4fe4340818f851317a3b089fb169a8828522dae`](https://github.com/yq04/Claude-Local/commit/a4fe4340818f851317a3b089fb169a8828522dae)（`32` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.19_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.19/Claude-Local_0.4.19_x64-setup.exe)：`141,966,545` 字节，约 `135.39 MiB`。
- SHA-256：`90e03e5ae42f03ec08b43f9935d7f41fb503492f00d9a8e04228cb3b1f756e8c`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.19/SHA256SUMS.txt)：`100` 字节，SHA-256 `85fd7c06fdefddd609bc9a58aa27f22a331b37c1a49019890d9d3f59b33783a7`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,657,152` 字节，SHA-256 `e02906f96196a83e593d80d7c57ed8f8a3851fb2c5f35673788fb638d74e6983`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `e7c63c2e1a4f3bc7adf258ea3822ac28213911de3ad3e849e249ed75dc741333`，偏移 `16718218`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,719,619` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.19` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`32` 项阶段一已提交源码与文档严格保持编码契约（`scripts/claude-relay.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `31` 项全部保持 UTF-8 无 BOM + 纯 LF），`0` CRLF、`0` BOM 失配、Windows PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误、`git diff --check` 零告警，工作站路径/主机名/真实邮箱/账号标识模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`262 pass`、`0 fail`**（`26` 个测试文件，`18,424` 项断言，含 `i18n.test.ts` **`2,715` 键** 1:1 双语对齐且英文值零 CJK，以及 10 键 CLI 防护加固、Clash 默认端口 `7890`、Claude Desktop / `umber_finch` 与 OTel / 1P 遥测暴露审计单测）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过；`test-usage-statistics.mjs --layout-only` **`120/120` 布局组合通过**（10 页 × 双语 × 双侧栏 × 3 视口）。
   - 全部 6 套核心离线合成 Python 套件（**`162/162 OK`**，本机不运行会改动系统设置的 `scripts/test-windows.py`）：[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py) **`45/45 OK`**（含零 `CLAUDE_LOCAL_RELAY_*` 环境变量与 `relay-live/relay-<pid>.json` 生命周期及双端反馈抑制回归）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py) **`54/54 OK`**（含 Win32 `CreateToolhelp32Snapshot` 祖先 PID 链反查、`relay-<pid>.json` 解析与 `CLAUDE_LOCAL_RELAY_STATE_PATH` 边界校验回归）、[`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py) `43/43 OK`、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py) `7/7 OK`、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py) `4/4 OK`、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py) `9/9 OK`。
   - 锁定 Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`512 passed`、`0 failed`、`2 ignored`**（及升版定稿后 `local_edition_tests` `2/2 passed`，全套 `514` 项编译内建单测零 Rust 源码警告，仅 MSVC `linker_messages`）。
   - 本机零中断全量热部署验证：在桌面端 `claude-local.exe` 已退出（运行实例数为 `0`）的前提下执行 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1)、使用已部署中性 `v0.4.19` 二进制执行 `--orchestrate` `install_wrappers`，并原子替换同步 `~/.local/bin/claude_quota.py`；五路字节级 SHA-256 100% 对齐——已安装 `claude-local.exe`（`e02906f96196a83e593d80d7c57ed8f8a3851fb2c5f35673788fb638d74e6983`）、安装目录 `scripts/claude_quota.py` 与 `~/.local/bin/claude_quota.py`（`8d6cc02986c732043d0c50e260849a6998554e12567f1d2a7bde38653ac1e7c0`）、`~/.local/bin/claude-relay.ps1`（`9929a66c3f6b7b2618e6b9da4ac9d964584e71d31719039d3b3b53afbbee8229`）及 `~/.local/bin/claude-subagent.ps1`（`76aef9d4d847dd76109e47f1fba91ff92d1ad38a47e89b0e97e4ee05ddbfd18a`）；部署前后全部在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），且 `~/.claude/settings.json` 零修改。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.19.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.18`、`v0.4.17`、`v0.4.16`、`v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
