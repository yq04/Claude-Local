---
name: cl-release-gate
description: 执行 Claude-Local 发版前门禁检查：6 处版本号对齐、L2 严格静态护栏、隐私路径清零、HANDOFF.md 体积收敛及中性打包审计红线。
---

# `cl-release-gate` — 发版门禁、隐私红线与文档收敛

## 发版硬红线
1. **产品独立性**：绝不添加上游 remote、上游自动同步、官方更新器（`tauri_plugin_updater`）或发版密钥。
2. **禁止暂存私有文件**：`git diff --cached --name-only` 绝不得包含 `AGENTS.md`、`.local/`、凭据、`.baga`、`*.sqlite` 或机器私有笔记。
3. **版本 6 处原子对齐**（以 `spec/version.json` 清单为准）：
   - `package.json`
   - `src-tauri/Cargo.toml`（`[package]`）
   - `src-tauri/tauri.conf.json`
   - `src-tauri/Cargo.lock`（`name = "claude-local"`）
   - `docs/RELEASE_POLICY.md`（`当前最新发行标签为 \`vX.Y.Z\``）
   - `.github/ISSUE_TEMPLATE/bug_report.yml`（首项选项）

## 发版前核查流程
1. **严格模式 L2 静态门禁**（CI 等价全量检查）：
   ```powershell
   python scripts/ci_guard.py
   ```
   本地工作区存在历史 CRLF 时可先跑 `python scripts/ci_guard.py --eol-mode=index`，但所有本次改动文件必须 **UTF-8 no-BOM + 纯 LF**（仅 `claude-relay.ps1`/`claude-subagent.ps1`/`windows-region.ps1` 强制 UTF-8 WITH BOM + 纯 LF）。
2. **文档收敛与零断链**：
   - `HANDOFF.md` 必须 `<= 28 KiB`（目标 `<= 18 KiB`）；历史交付章节归档至 `docs/archive/`，绝不回潮膨胀；
   - 新增发布说明 `docs/RELEASE_NOTES_<ver>.md` 与验证记录 `docs/RELEASE_VERIFICATION_<ver>.md` 后，同步登记到 `CLAUDE.md`；
   - 确认 `README.md` / `README_EN.md` 版本描述一致且无真实用户名、真实邮箱、实机路径或代理凭据。
3. **中性发布构建与审计**（需显式获用户授权后再执行推送/打标/构建）：
   - Release 构建强制携带 `--features custom-protocol`；
   - 走 `bun run build:windows`（`scripts/build-windows-share.ps1` + `scripts/audit-windows-package.py`），核验资源白名单、相对路径 SHA-256 与 0 隐私命中；
   - 本地热更新（若执行）须保持运行中的 `claude.exe` 零中断并先完成滚动备份。
