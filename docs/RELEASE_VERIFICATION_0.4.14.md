<!--
[INPUT]: Fixed v0.4.14 source (30b899c8bbaf5fde12f7ee884e87517cb1c4a920), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, local deployment/wrapper sync, and verified Rust/Bun/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.14 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.14)：`2026-12-22T12:14:31Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.14` 固定到源码提交 [`30b899c8bbaf5fde12f7ee884e87517cb1c4a920`](https://github.com/yq04/Claude-Local/commit/30b899c8bbaf5fde12f7ee884e87517cb1c4a920)（`18` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.14_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.14/Claude-Local_0.4.14_x64-setup.exe)：`141,862,303` 字节，约 `135.29 MiB`。
- SHA-256：`0dfe427e367206b5f70acc3dc7d3a16ed8c34ffbbd3732c668c43096b06db935`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.14/SHA256SUMS.txt)：`100` 字节，SHA-256 `ae1e3aefb1be16aba90d7f2b92728a8afdaf61f50a359b45b0aefa81a65a0176`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,432,384` 字节，SHA-256 `374354f95ccd7c3d2c84f6f24c4a5367f9535ba5d7545bcbe9370d75662d5165`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `e83f8ad4e1c0160849ecc3f33228a3056626c4f03b48ee649062a6aad7d22b64`，偏移 `16519490`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,433,721` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.14` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`18` 项阶段一已提交源码与文档严格保持编码契约（仅 `scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `16` 项全部保持 UTF-8 无 BOM + 纯 LF），`0` CRLF、`0` BOM 失配、PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误、`git diff --check` 零告警，工作站路径/真实邮箱/账号标识模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`251 pass`、`0 fail`**（`26` 个测试文件，`17,207` 项断言，含 `i18n.test.ts` `2,660` 键 1:1 双语对齐且英文值零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - 全部 6 套离线合成 Python 套件（**`153/153 OK`**）：[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py)（**`39/39 OK`**，新增 `test_oversized_multiline_jsonl_tail_seek_subagent_dedup_native_fastpath_and_ast_sidecar` 覆盖 `900 KiB` 超长单行多 MB 日志毫秒级寻址、`continued-in` 镜像子代理去重、原生检查点零重扫快路径、Claude Code `2.1.354` 三相位 UTF-16LE Base64 AST 侧车排除、PS 5.1/7 线性脱敏与死代码清理断言）、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py)（`7/7 OK`）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py)（`51/51 OK`）与 [`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py)（`43/43 OK`）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`488 passed`、`0 failed`、`2 ignored`**，零源码编译警告（新增 `identities::handoff::tests::bounded_head_tail_expands_for_oversized_trailing_jsonl_lines` 验证 `256 KiB → 4 MiB` 自适应尾部扩容）。
   - 本机无中断热更新与包装同步：在用户退出桌面端的前提下通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 部署中性 `0.4.14` 宿主（`%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` SHA-256 与构建产物 100% 一致），并经 `--orchestrate install_wrappers` 同步更新 `~/.local/bin/{claude-relay.ps1,claude-subagent.ps1}`（与仓库 `scripts/` SHA-256 100% 一致），全程保持在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），未改写 `~/.claude/settings.json`。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.14.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
