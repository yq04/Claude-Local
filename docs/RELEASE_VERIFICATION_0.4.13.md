<!--
[INPUT]: Fixed v0.4.13 source (15ac4339ad8aaee6eda548cba1a815fe3c30d8e3), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, and verified Rust/Bun/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.13 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.13)：`2026-12-22T02:52:32Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.13` 固定到源码提交 [`15ac4339ad8aaee6eda548cba1a815fe3c30d8e3`](https://github.com/yq04/Claude-Local/commit/15ac4339ad8aaee6eda548cba1a815fe3c30d8e3)（`19` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.13_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.13/Claude-Local_0.4.13_x64-setup.exe)：`141,864,344` 字节，约 `135.29 MiB`。
- SHA-256：`bc3478394a301fbed3e54125bce155781ba7a84decf6f06f1895889277c8ce79`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.13/SHA256SUMS.txt)：`100` 字节，SHA-256 `89f0197013f2ccba2bc45368a66ae837f8e9cf052d6ec8500cfe322725f24fb3`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,421,632` 字节，SHA-256 `a837c4dc9ab0fa726c423b9056188b6b53686cf263ad260e984a6d25b5ae17e8`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `0037ba0eb280079913acca9b913d9a2d01b4691bbb7796fd538be017d1862e41`，偏移 `16508402`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,422,969` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.13` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`19` 项阶段一已提交源码与文档全部保持 UTF-8 无 BOM + 纯 LF，`0` CRLF、`0` BOM 失配、`git diff --check` 零告警，工作站路径/真实邮箱模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`251 pass`、`0 fail`**（`26` 个测试文件，含 `i18n.test.ts` `2,660` 键 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - 核心离线合成 Python 套件（5 项核心套件 `114/114 OK`；本版未改动 `scripts/claude-relay.ps1` / `scripts/claude-subagent.ps1`，其 `38/38 OK` 基线继承自同日 `v0.4.12`）：[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py)（`7/7 OK`）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py)（`51/51 OK`）与 [`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py)（`43/43 OK`）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`487 passed`、`0 failed`、`2 ignored`**，零源码编译警告（新增 `account_cleanup_removes_v2_1_354_privacy_passes_and_window_keys`、`maintain_account_caches_scrubs_v2_1_354_foreign_uuids_and_client_data_slots` 与 12 组模型别名 1:1 归一回归）。
   - 本机零中断边界：打包发布全程保持运行中桌面端 `claude-local.exe` 与终端 `claude.exe` 零中断（同等净室与别名代码已于发布前完成本机热更新验证，`missingClaudeCount == 0`），全程未改写 `~/.claude/settings.json`。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.13.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
