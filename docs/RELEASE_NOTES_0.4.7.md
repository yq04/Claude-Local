<!-- [INPUT]: Verified v0.4.7 companion browser /duet & login attestation fixes, MV3 web quota bridge recovery, manual reset-card calibration, and full-chain CLI relay/handoff/subagent context desensitization atop v0.4.6. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.7 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.7 and SHA256SUMS.txt. -->

# Claude-Local v0.4.7

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-01` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.7` 聚焦 **伴生浏览器 `/duet` 加载与登录兼容修复**、**网页额度与重置回传可靠性修复**、**主动重置次数手动校准** 以及 **CLI 切号接力全链路上下文去敏防泄漏加固** 四大方向：

1. **伴生浏览器 `/duet` 加载、登录兼容与双跳稳定性升级（[`src-tauri/src/browser/`](../src-tauri/src/browser/mod.rs) / [`src/browser-model.ts`](../src/browser-model.ts) / [`src/risk-model.ts`](../src/risk-model.ts)）**
   - **`/duet` 加载与历史槽位兼容**：自愈 `Local State` 以保留 TLS 1.3 ECH GREASE（`ssl.ech_enabled`）并恢复 `HappyEyeballsV3`，修复新版 `claude.ai/duet` 页面卡顿与加载失败；兼容 `v0.4.6` 前既有卡片遗留的 `"legacy"` 槽位绑定，避免老用户升级后丢失既有会话。
   - **登录/注册抗风控校准**：将新建槽位默认 `Config::default().native_graphics` 恢复为 `true`（规避 Chromium 图形/音频/字体伪装在登录验证环节触发异常检测信号），支持 `--disable-spoofing=gpu,audio,font`，升级 3 段式 `UniversalApiContract` `windows_ua_platform_version` 与 Chrome 148 稳定版本映射，移除无效的 `--fingerprint-screen-*` 与 `--test-type` 标志，并补充邮箱 OTP 登录指引与 Clash 质询域名覆盖。
   - **双跳网络预检与防乒乓重启**：放宽出口预检超时（连接 `3000ms` / 单源 `4000ms` / 总计 `6500ms`）以适配晚高峰双跳住宅代理；在全部 5 处浏览器启动入口落地非对称 `LaunchRuntimeSnapshot::drifted_from` 漂移检测，防止旧快照触发反复重拉。

2. **网页额度与主动重置次数同步纠偏（[`browser-runtime/quota-bridge/`](../browser-runtime/quota-bridge/manifest.json) / [`src-tauri/src/browser/quota_bridge.rs`](../src-tauri/src/browser/quota_bridge.rs)）**
   - **SPA 路由与冷启动注入修复**：MV3 扩展升级至 `document_start` 提前注入并增强冷启动 Service Worker 重试，原生兼容新版 `claude.ai/new#settings/usage` 路由；详情弹窗状态条改为常驻展示最新同步反馈。
   - **消除 Cloudflare 误判超时与补齐 v2 接口回退**：修正 `isCloudflareChallengePage()` 严格依据 `cf-mitigated: challenge` 响应头及真实质询页特征判定，彻底消除正常 `200 OK` 页面加载 `jsd/main.js` 造成的 45 秒误判超时；新增 `/api/account?parts=identity`、`memberships[].organization` UUID、`/usage?cedar_ember=1&skip_spend=1` 回退及可选 `paused` / `starts_at` / `ends_at` 字段解析。

3. **主动重置次数原生手动校准（[`src-tauri/src/identities/subscription.rs`](../src-tauri/src/identities/subscription.rs) / [`src/identities/QuotaDetailsModal.tsx`](../src/identities/QuotaDetailsModal.tsx) / [`src/identities/IdentityActionDialogs.tsx`](../src/identities/IdentityActionDialogs.tsx)）**
   - 在身份详情弹窗「可用主动重置次数」行新增内联「设置」入口，支持 **自动同步**、`0–4` 快捷胶囊、`0–100` 数值输入及可选到期日（锚定 UTC 正午）。
   - 校准结果持久化至 `manual_subscriptions.json`（跳过 24 小时陈旧告警），自动同步至身份卡片、智能接力与悬浮小窗（HUD）；当后续网页同步获取到更新鲜的服务端重置数据时，自动按服务端快照更新。

4. **CLI 切号接力与子代理全链路上下文去敏加固（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src-tauri/src/identities/orchestrator/tooling.rs`](../src-tauri/src/identities/orchestrator/tooling.rs)）**
   - **模型可见文本全面中和与防记忆泄漏**：将 `PostToolUse`/`Stop` 钩子提示、`latest-handoff.md`（`# Local Workspace Checkpoint`）、`copy_prompt` 及子代理恢复摘要统一改为中性工作区表述，彻底剥离工具名称、多账号、配额阈值及槽位别名，并显式约束模型勿复述检查点通知、勿写入项目文档或自动记忆（`MEMORY.md` / `memory/`）。
   - **中性暂存、旧记录清洗与模板重命名**：脱敏检查点打包发布至中性 `%TEMP%\ws-ctx-<12hex>\checkpoint.md`（不暴露 `ai.local.claude-local` 路径）；加固 `Remove-HandoffSensitiveText`、读取期旧 JSON 中和、`touched_files` 清理与 `fork_resume` 对话清洗；将子代理模板更名为中性 `~/.claude/agents/local-task-worker.md`（同步安装时自动清理旧生成模板 `pro-pool-worker.md`），并为 `claude-subagent.ps1` 增加中性 `[task-runner]` 顶层错误收敛边界。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS` 以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.6` 直接升级至 `v0.4.7`，不破坏已有身份、密钥与已保存浏览器配置，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.7_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.7`** delivers **Companion Browser `/duet` & login attestation compatibility fixes**, **MV3 web quota bridge recovery**, **first-class manual reset-card calibration**, and **full-chain CLI relay/handoff/subagent context desensitization**:

1. **Companion Browser `/duet`, Login Attestation & Dual-Hop Stability ([`src-tauri/src/browser/`](../src-tauri/src/browser/mod.rs) / [`src/browser-model.ts`](../src/browser-model.ts) / [`src/risk-model.ts`](../src/risk-model.ts))**
   - **`/duet` Load Fix & Legacy Slot Compatibility**: Self-heals `Local State` to preserve TLS 1.3 ECH GREASE (`ssl.ech_enabled`) and restores `HappyEyeballsV3`, resolving `claude.ai/duet` hangs while retaining compatibility with pre-`v0.4.6` `"legacy"` card bindings.
   - **Login/Signup Attestation Alignment**: Restores `Config::default().native_graphics = true` for newly created slots to avoid false-positive spoof-detector triggers during login, adds `--disable-spoofing=gpu,audio,font`, aligns 3-part `UniversalApiContract` `windows_ua_platform_version` and Chrome 148 stable patch mapping, removes dead `--fingerprint-screen-*` / `--test-type` flags, and expands email-OTP login guidance and Clash challenge domain rules.
   - **Dual-Hop Preflight & Anti-Ping-Pong Drift**: Relaxes exit preflight timeouts (`3000ms` connect / `4000ms` per-URL / `6500ms` total) for peak-hour dual-hop residential proxies and applies asymmetric `LaunchRuntimeSnapshot::drifted_from` checks across all 5 launch entrypoints.

2. **Web Quota & Limit-Reset Sync Reliability ([`browser-runtime/quota-bridge/`](../browser-runtime/quota-bridge/manifest.json) / [`src-tauri/src/browser/quota_bridge.rs`](../src-tauri/src/browser/quota_bridge.rs))**
   - **MV3 `document_start` & SPA Routing**: Injects at `document_start` with bounded cold-worker retries, supports the new `claude.ai/new#settings/usage` SPA route, and keeps `.quota-details-feedback` visible in the dialog footer.
   - **Accurate Cloudflare Detection & v2 Fallbacks**: Restricts `isCloudflareChallengePage()` to explicit `cf-mitigated: challenge` headers and real interstitial markers (eliminating 45s timeouts triggered by `jsd/main.js` on normal `200 OK` pages) and adds fallbacks for `/api/account?parts=identity`, `memberships[].organization` UUIDs, `/usage?cedar_ember=1&skip_spend=1`, and optional `paused` / `starts_at` / `ends_at` fields.

3. **First-Class Manual Reset-Card Calibration ([`src-tauri/src/identities/subscription.rs`](../src-tauri/src/identities/subscription.rs) / [`src/identities/QuotaDetailsModal.tsx`](../src/identities/QuotaDetailsModal.tsx) / [`src/identities/IdentityActionDialogs.tsx`](../src/identities/IdentityActionDialogs.tsx))**
   - Adds an inline **Set** button on the **Available Manual Resets** row in `QuotaDetailsModal` supporting **Auto sync**, `0–4` quick chips, `0–100` manual input, and an optional UTC-noon expiry date.
   - Persists overrides cleanly in `manual_subscriptions.json` (exempt from 24h staleness warnings), propagates counts to identity cards, Smart Relay, and HUD, and automatically yields to newer web sync snapshots.

4. **Full-Chain CLI Relay, Handoff & Subagent Context Desensitization ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`src-tauri/src/identities/orchestrator/tooling.rs`](../src-tauri/src/identities/orchestrator/tooling.rs))**
   - **Neutral Model-Facing Boundaries & Anti-Memory-Leak Rules**: Neutralizes `PostToolUse`/`Stop` hook prompts, `latest-handoff.md` (`# Local Workspace Checkpoint`), `copy_prompt`, and interrupted-subtask recovery summaries—removing tool branding, multi-account references, quota percentages, and slot aliases while explicitly forbidding models from echoing checkpoint notices or writing pause notes into project files or auto-memory (`MEMORY.md` / `memory/`).
   - **Neutral Staging, Legacy Scrubbing & Worker Rename**: Publishes scrubbed checkpoints to neutral `%TEMP%\ws-ctx-<12hex>\checkpoint.md` (hiding `ai.local.claude-local` paths), hardens `Remove-HandoffSensitiveText`, read-time legacy JSON neutralization, `touched_files` scrubbing, and `fork_resume` transcript cleaning, renames `~/.claude/agents/pro-pool-worker.md` to `~/.claude/agents/local-task-worker.md` (safely removing legacy generated files on install), and maps `claude-subagent.ps1` errors to clean `[task-runner]` lines.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.6` to `v0.4.7` without re-creating identities or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.7_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.7_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
