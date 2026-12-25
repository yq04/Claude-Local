<!--
[INPUT]: Fixed v0.4.17 source (fc96094ff3d02c458c33bb1394a63125b04c849a), neutral custom-protocol NSIS build, extracted-payload audit, GitHub server digests, local deployment/wrapper/collector sync, and verified Rust/Bun/Python regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.17 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.17)：`2026-12-25T05:16:52Z` 发布为 Latest，非草稿、非预发布。
- 带附注标签 `v0.4.17` 固定到源码提交 [`fc96094ff3d02c458c33bb1394a63125b04c849a`](https://github.com/yq04/Claude-Local/commit/fc96094ff3d02c458c33bb1394a63125b04c849a)（`53` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.17_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.17/Claude-Local_0.4.17_x64-setup.exe)：`141,901,391` 字节，约 `135.33 MiB`。
- SHA-256：`60bc478f79bca6e97a063f4c5e710846f48172252f4412e046eb535659bad795`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.17/SHA256SUMS.txt)：`100` 字节，SHA-256 `02f3fa39ccca5de0c615d74647d9831f2610f19dae3d89342ba2b6dbe59c7ca1`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、路径前缀重映射（`--remap-path-prefix`）、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`20,541,440` 字节，SHA-256 `82f7c847736b86acd5a903e28eadae8cc8995e13f17f545b6bde27b43e204c37`；NSIS 注入 `NSS` 哨兵后预期载荷 SHA-256 `f10193cf522f6f15788ac887ae642ec6f30d85f9aef1c39da092ba7f50ac713d`，偏移 `16619642`，改动 `3` 字节）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`468,557,291` 字节）、`7` 项外置路径/主机私有标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.17` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`53` 项阶段一已提交源码与文档严格保持编码契约（仅 `scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1` 保持 UTF-8 WITH BOM + 纯 LF，其余 `51` 项全部保持 UTF-8 无 BOM + 纯 LF），`0` CRLF、`0` BOM 失配、PowerShell 5.1 / PowerShell 7 双端 AST 解析 `0` 错误、`git diff --check` 零告警，工作站路径/主机名/真实邮箱/账号标识模式扫描 `0` 发现。
   - 前端构建、双语目录与单测：`bun test` **`256 pass`、`0 fail`**（`26` 个测试文件，`17,706` 项断言，含 `i18n.test.ts` `2,662` 键 1:1 双语对齐且英文值零 CJK，以及 `smart-relay-model.test.ts` 手动切号健康出站号免锁、`risk-model.test.ts` 单一真源域名/官方 CIDR/端口导入与 Rust/TS/PS1 三端 30 域 `NO_PROXY` 1:1 校验回归）；`bun run build`（`tsc --noEmit && vite build`，`672` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - 全部 6 套离线合成 Python 套件（**`159/159 OK`**）：[`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py)（**`43/43 OK`**，覆盖 PS 5.1/7 `/exit` 超时复位重试、`defer_forced_stop` 与 `background_tasks` 静默延后防 `hook_stopped_continuation` 报错刷屏、陈旧/已 429/主会话已收 `tool_result` 的 `subagents/*.meta.json` 过滤、`system` `turn_duration` 中断 `tool_use` 清理、`1000ms` WMI 快照缓存与全路径 `daemon` 清理、`<=2400` 字符内联 `Build-InlineCheckpointSummary` 预注入、`v2.1.358` 闩锁剥离与 `(srv)toolu_01*`/`uuid` 重映射的 `fork_resume` 2.0 加固及三端 30 域 `NO_PROXY` 对齐）、[`scripts/test-runtime-resources.py`](../scripts/test-runtime-resources.py)（`4/4 OK`）、[`scripts/test-audit-windows-package.py`](../scripts/test-audit-windows-package.py)（`9/9 OK`）、[`scripts/test-quota-archive.py`](../scripts/test-quota-archive.py)（`7/7 OK`）、[`scripts/test-claude-quota-local.py`](../scripts/test-claude-quota-local.py)（`53/53 OK`）与 [`scripts/test-claude-quota-online.py`](../scripts/test-claude-quota-online.py)（`43/43 OK`）。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`501 passed`、`0 failed`、`2 ignored`**（及升版后 `local_edition_tests`、`install_wrappers` 共 `503` 项编译内建单测校验通过），零源码编译警告（覆盖 `--ant-search-server`/`--ripgrep` 辅助进程分类与 `filter_non_slot_processes` 4 跳子孙豁免、`handoff.rs` `latest_request`/`prior_progress`/`20` 项改动文件提取与 `v2.1.358` 闩锁过滤、`relay_switch` 单次评估与 `preferred_recovered` 健康备号免锁、`slot_acquire` 去 SQLite N+1、`wakeup.rs` 自绑伴生浏览器免自锁、`read_risk_audit_vault_readonly` 全景碰撞审计以及 15s 合流 `PURITY_CACHE` + 无锁 `probe_fresh()` 直探分离）。
   - 本机无中断热更新与包装/采集同步：在桌面端未运行的前提下通过 [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 部署中性 `0.4.17` 宿主（`%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` SHA-256 与构建产物 100% 一致），经 `--orchestrate` `install_wrappers` 同步更新 `~/.local/bin/{claude-relay.ps1,claude-subagent.ps1}` 并双路径原子同步 `~/.local/bin/claude_quota.py`（均与仓库 `scripts/` 字节级 SHA-256 100% 一致），全程保持在线 `claude.exe` 会话零中断（`missingClaudeCount == 0`），未改写 `~/.claude/settings.json`。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.17.md)。数据与安全边界 100% 向下兼容：`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 参数、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.16`、`v0.4.15`、`v0.4.14`、`v0.4.13`、`v0.4.12`、`v0.4.11`、`v0.4.10`、`v0.4.9`、`v0.4.8`、`v0.4.7`、`v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
