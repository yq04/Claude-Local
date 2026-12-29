---
name: cl-feature-verify
description: 在不中断真实 claude.exe、不读写用户真实数据的前提下，按修改面选择 Claude-Local 的离线合成沙箱与 Feature Map 验收套件。
---

# `cl-feature-verify` — 零中断离线 Feature Map 验收

## 安全红线
- **绝不中断**运行中的 `claude.exe`、`claude-local.exe` 或受管 `chrome.exe`；
- **绝不在开发者本机运行 `scripts/test-windows.py`**（含改写系统配置的用例，仅限 CI 临时运行器）；
- 所有测试仅使用合成身份、临时目录与拦截/本地回环网络，严禁触碰真实 `%APPDATA%`、`~/.claude/settings.json` 或发起真实账号请求。

## 改动面 → 必跑离线验收矩阵
| 改动范围 | 必跑命令（工作目录为仓库根） |
| :--- | :--- |
| 任意改动（必跑） | `python scripts/ci_guard.py --eol-mode=index` |
| `spec/*` / `scripts/gen_*.py` | `python scripts/gen_specs.py --check && python scripts/gen_ipc_bindings.py --check && python scripts/gen_i18n_types.py --check` |
| `src-tauri/**` | `cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings`；`cargo test --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol -- --test-threads=1` |
| `src/**` / `src/locales/**` | `bun test`；`bun run build`；`python scripts/browser_ui.py dist` |
| UI 布局 / 养号 / 配额 / 监控浮窗 | `node scripts/test-usage-statistics.mjs <tmp> --layout-only`；`node --experimental-strip-types scripts/test-identities-ui.ts --warming-only` / `--online-only` / `--quota-reset-only`；`node scripts/test-local-shell.mjs <tmp> --monitor-only` |
| `scripts/claude_quota*.py` / `quota_archive.py` | `python scripts/test-claude-quota-local.py`；`python scripts/test-claude-quota-online.py`；`python scripts/test-quota-archive.py`；`python scripts/test-quota-runtime.py` |
| `scripts/claude-{relay,subagent}.ps1` | `python scripts/test-cli-orchestrator-scripts.py`（核查 PS 5.1+7 AST、UTF-8 BOM + LF） |
| `browser-runtime/quota-bridge/*` | `python scripts/test-runtime-resources.py`；`node scripts/test-quota-browser-bridge.mjs` |
| 打包 / 迁移脚本 | `python scripts/test-audit-windows-package.py`；`python scripts/test-migrate-local-data.py`；`python scripts/test-fetch-browser.py` |

## 汇报规范
- 明确区分**已实测离线合成证据**与**未执行的真机安装/实号边界**，严禁虚报或省略失败项；
- 便携工具说明：若本机无全局 `bun`，使用 `.local/build-tools/bun-portable/bun.exe`（仅本地调用，不写入仓库文件）。
