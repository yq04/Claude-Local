<!--
[INPUT]: Fixed v0.4.7 source (65ffb4d97eb789821ad89b4dc984a9bc2b21ab89), neutral custom-protocol NSIS build, extracted-payload audit, GitHub digests, backed-up local desktop update + CLI wrapper sync, and verified 143-case black-box E2E + offline/UI/CLI/Rust regression results.
[OUTPUT]: Public release verification receipt without account identifiers, process IDs, private probes or workstation paths.
[POS]: Delivery receipt; product tags/assets remain immutable and real installer execution/live account switching remains outside this check.
[PROTOCOL]: Documentation follow-ups do not rebuild or replace release artifacts.
-->
# v0.4.7 交付核验

Claude-Local 基于 CCBaga 二次开发并独立维护，保留原贡献者版权与 [MIT 许可](../LICENSE)。第三方边界由 [NOTICE](../NOTICE.md) 和[分发说明](DISTRIBUTION.md) 管理。

## 发布与源码

- [GitHub Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.7)：`2026-12-01T10:49:30Z` 发布为 Latest，非草稿、非预发布。
- 标签 `v0.4.7` 固定到源码提交 [`65ffb4d97eb789821ad89b4dc984a9bc2b21ab89`](https://github.com/yq04/Claude-Local/commit/65ffb4d97eb789821ad89b4dc984a9bc2b21ab89)（`71` 项经审计与隐私扫描的变更与新增文件）。后续核验文档提交不移动该标签。

## 安装包与服务端摘要核对

- [Claude-Local_0.4.7_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.7/Claude-Local_0.4.7_x64-setup.exe)：`141,722,705` 字节，约 `135.16 MiB`。
- SHA-256：`80eb6696e2b328b3332bae9deeaf56c712f822d7f66c5ec0354ee794f8dfc9f1`。
- [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.7/SHA256SUMS.txt)：`99` 字节，SHA-256 `5406a780bea51f7cd936828a75bab2494e62997168cda065493427b0703fe64c`；两项资产在 GitHub 服务端的字节大小与 SHA-256 `digest` 均与本地产物 100% 一致。

本次使用中性 Cargo home/target、锁定依赖、固定浏览器引擎与 `custom-protocol`（`src-tauri/target/release/claude-local.exe`：`19,542,528` 字节，SHA-256 `0c972ca7497f38ea8edefcfc13d5615ad1c32c9d67b11fdc924e653408c85aa6`）。NSIS 只读解包（`extracted-payload` 模式）后的精确资源白名单与隐私审计通过：`111` 个文件（`467,487,575` 字节）、`7` 项外置私有路径标记、`0` 项发现。实际 NSIS 安装向导执行与真实账号登录/切号动作仍在本次核验范围之外。

## 验证范围

1. **发版定稿（`0.4.7` 全部代码、元数据与发布文档定稿后）实测通过**：
   - 源码编码与隐私扫描：`71` 项阶段一已提交源码与文档通过编码校验（`scripts/claude-relay.ps1` 与 `scripts/claude-subagent.ps1` 保持 UTF-8 BOM + 纯 LF，其余已提交文件保持 UTF-8 无 BOM + 纯 LF，`BAD_ENC=[]`）与工作站路径/凭据模式扫描（`LEAKS=[]`）。
   - 前端构建、双语目录与单测：`bun test` **`239 pass`、`0 fail`**（`26` 个测试文件、`16,496` 次 `expect()` 断言，包含 `i18n.test.ts` `2,556` 键 1:1 双语对齐且英文零 CJK）；`bun run build`（`tsc --noEmit && vite build`，`671` 个模块，exit `0`）与 `python scripts/browser_ui.py dist`（exit `0`）通过。
   - MV3、合成 UI、离线 Python 与 4+1 层独立沙盒黑盒端到端回归：`node scripts/test-quota-browser-bridge.mjs` 与 `node scripts/test-quota-integration.mjs` 通过；`bun run test:identities` **`76/76 passed`**；`node scripts/test-usage-statistics.mjs`（全 `4` 模式）与 `node scripts/test-local-shell.mjs`（`.identity-card` `166×286`、`errors: []`）通过；`9` 套离线合成 Python 测试 **`162/162 OK`**（含 `test-cli-orchestrator-scripts.py` `33/33 OK`）；面向中性 `0.4.7` 宿主的黑盒端到端回归 `bun run scripts/e2e/run.ts --mode target --json` 全量运行 `143` 项（`0 baseline_gap`、`coverageOk: true`；其中 `T2-E2E09-05` 功能断言通过但因本机活跃 `claude.exe` 同步写盘触发宿主机 `.claude.json` `mtime` 哨兵、`T2-E2E11-03` 补齐去敏后 `[task-runner]` 断言），随后定向复跑 `--feature E2E-09,E2E-11` 取得 **`29/29 pass`、`0 fail`、`hostSafety.ok: true`、`coverageOk: true`**，全套 `143` 项黑盒功能断言全部通过。
   - Release Rust 编译与单元测试：`RUSTFLAGS="-D warnings" cargo test --release --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- --test-threads=1` **`449 passed`、`0 failed`、`2 ignored`**，零源码编译警告。

## 本机部署与 CLI 包装同步

- 用户主动退出桌面端 `claude-local.exe` 后，执行 `bun run deploy:local` 完成带备份升级：`%LOCALAPPDATA%\Programs\Claude-Local\claude-local.exe` 版本为 `0.4.7`，SHA-256（`0c972ca7497f38ea8edefcfc13d5615ad1c32c9d67b11fdc924e653408c85aa6`）与中性 Release 宿主 100% 一致，内置 `scripts/claude_quota.py` 哈希 100% 一致。
- 通过 `claude-local.exe --orchestrate`（`install_wrappers`）同步 `~/.local/bin` 与 `~/.claude/agents` 全部 `6` 项 CLI 包装脚本与子代理模板：`claude-relay.ps1`（SHA-256 `955e602f818e11d7ce1b3ecbc4d4fb008ca0d4e7f4aa939ce3591697bec49218`）与 `claude-subagent.ps1`（SHA-256 `62a070fb3bcef3d66016a03f456faf54ad45ea1fa05840ff785e556f1897f14c`）与仓库源码 100% 一致；中性 `~/.claude/agents/local-task-worker.md` 已就位且旧版生成模板 `pro-pool-worker.md` 已安全清理；只读 `--orchestrate status` 冒烟返回 exit `0`。
- 升级后安全拉起桌面端 `claude-local.exe`，全程未中断任何运行中的 `claude.exe` 进程（`missingClaudeCount == 0`），未修改 `~/.claude/settings.json` 或任何系统/代理规则。

## 范围与兼容

本版交付详见 [发布说明](RELEASE_NOTES_0.4.7.md)。数据与安全边界 100% 向下兼容：`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、既有已保存浏览器 `config.json` 配置（新建槽位默认恢复 `native_graphics: true`）、`BAGAID01` 魔数、`.baga` 归档、SQLite `user_version = 3`、账号 HMAC 规则、既有浏览器种子字符串与 `%APPDATA%\ai.local.claude-local` 目录均保持不变。此前 `v0.4.6`、`v0.4.5`、`v0.4.4`、`v0.4.3`、`v0.4.2`、`v0.4.1`、`v0.4.0`、`v0.3.7` 及更早标签、安装包与校验文件保持不可变。
