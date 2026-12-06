<!-- [INPUT]: Verified v0.4.9 CLI relay sentinel UTF-8 binary stdin / explicit hook-event isolation / fail-safe JSON parse fix, P0+P1 multi-port per-account proxy architecture (unified proxy_baseline fallback, stripped slotProxies["current"], browser-to-CLI inheritance & bidirectional sync, active CLI apply, delete cleanup), Mihomo YAML multi-port dedicated listener & tun indented-sequence support, and deploy-local.ps1 rotating host backup cleanup atop v0.4.8. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.9 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.9 and SHA256SUMS.txt. -->

# Claude-Local v0.4.9

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-06` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.9` 根治了中文 Windows 环境下 CLI 接力哨兵误把工具输出中的字面量 `429` 判成限流导致提前切号的缺陷，完成了多账号多端口专属代理全栈架构升级，并补齐 Mihomo YAML 多端口专属监听、`tun:` 缩进序列与本地部署备份轮转清理：

1. **根治 CLI 接力哨兵中文管道误切与事件穿透（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py)）**
   - **显式按钩子事件隔离**：`Write-EphemeralHookSettings` 为 `StopFailure`、`Stop`、`PostToolUse` 各自传入显式第 5 参数事件标签（向下兼容 4 参数旧调用），`PostToolUse` 未武装 `threshold_armed.json` 时零开销直退不读 `stdin`，架构上永不落入限流检测分支。
   - **显式 UTF-8 二进制 `stdin` 与 `1 MiB` 上限**：修复 `sentinel_hook.py` 在 `python -E -s` 忽略 `PYTHONUTF8=1` 且未设 `stdin` UTF-8 时被 Windows `cp936/gbk` 解码破坏中文 JSON 分隔符、`64 KiB` 截断，以及异常分支将原始文本塞入 `details` 穿透匹配宽泛 `429` 正则的缺陷；同步修复 `sentinel_hook.ps1` 同款隐患，JSON 解析失败一律 fail-safe 静默退出，仅允许显式 `StopFailure` / `Stop` 写入 `trigger.json`。
   - **非响应记录类型补全**：将 `attachment`、`file-history-delta`、`api-request-shape`、`api-request-route` 纳入 `RelayNonResponseRecordTypes` 与 `RelayPartialSkipTypePattern`，进一步防 transcript 轮询误报。

2. **多账号多端口专属代理全链路优化（[`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/config.rs) / [`src-tauri/src/browser/workspaces.rs`](../src-tauri/src/browser/workspaces.rs) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/identities/IdentityActionDialogs.tsx`](../src/identities/IdentityActionDialogs.tsx)）**
   - **统一 `proxy_baseline` 全局基线回退**：暴露只读 `effective_global_proxy` / `effective_global_proxy_with_db`（优先 SQLite `state.proxy_baseline`，仅无有效基线时回退实时 `~/.claude/settings(.local).json`）并统一接入 `orchestrator/evaluator.rs`、`slots.rs` 与 `browser/workspaces.rs`，阻断活跃槽位专属端口串流污染其他未配置专属代理的账号。
   - **收敛临时键 `"current"` 与全生命周期继承/清理**：`config.rs` 严格拒绝并宽容剥离 `slot_proxies` 中的 `"current"` 键；删号时 `remove_account_entries` 同步清扫 `smart_relay_v1.json` 残留；首次保存新身份与养号转正自动从绑定浏览器槽位继承专属代理；修复 `browser_save` 自我回滚（保留 `proxy.direct` 显式直连语义）。
   - **智能接力弹窗双向对齐与活跃 CLI 安全生效**：新增「采用浏览器出口」、仅显式有效代理可点的「同步到浏览器」、参与轮换区一键「按浏览器锁定代理」、直连基线胶囊，以及活跃正式账号在无运行中 `claude.exe` 时安全落盘的「立即生效到 CLI」（`identities_apply_active_slot_proxy`）；切换/转正/恢复确认弹窗按 `slotProxies` 与 `proxy_baseline` 精确展示实际生效出口。

3. **Mihomo 多端口专属监听、`tun:` 缩进序列识别与部署目录净化（[`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1)）**
   - **多端口监听与 `tun:` 序列兼容**：`mihomo.rs` 支持 `tun:` 下标准缩进序列列表（`dns-hijack`、`inet4-route-exclude-address` 等），新增 `dedicated_listener_ports: Vec<u16>`（兼容旧单端口字段），同时识别带 `proxy:` 的监听口与经 `IN-NAME`/`AND`/`OR` 路由至非 `DIRECT`/`REJECT` 代理组的监听口（支持嵌套否定栈过滤），前端风控核验页同步展示多端口状态。
   - **本地部署备份轮转与历史残留清扫**：[`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) 将宿主 `.exe` 回滚备份迁入 `.deploy-backups/host/`（滚动保留最近 3 份），并在 SHA-256 校验通过后自动清理旧 `dist/` 与根目录/`scripts/` 历史 `.backup-*` 文件。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json` 以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.8` 直接升级至 `v0.4.9`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.9_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.9`** fixes a critical false-positive CLI relay switch on Chinese Windows (`cp936/gbk`) where literal `429` inside tool output triggered rate-limit handoffs, delivers full-stack P0+P1 multi-port per-account proxy architecture, and extends Mihomo YAML multi-port listener & `tun:` indented-sequence parsing alongside clean rolling local deployment backups:

1. **Root-Cause Fix for CLI Relay Sentinel UTF-8 `stdin` Corruption & Event Fallthrough ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py))**
   - **Explicit Per-Hook Event Isolation**: `Write-EphemeralHookSettings` now appends an explicit 5th event argument (`StopFailure`, `Stop`, `PostToolUse`, backward-compatible with legacy 4-arg callers). Unarmed `PostToolUse` exits `0` immediately without reading `stdin` and can never fall through into rate-limit matching.
   - **Explicit UTF-8 Binary `stdin` & Fail-Safe JSON Parsing**: Replaces locale-dependent `sys.stdin.read(65536)` under `python -E -s` (which ignored `PYTHONUTF8=1` and corrupted UTF-8 Chinese JSON via `cp936/gbk`, then dumped raw tool output into `details` where `(?<!\d)429(?!\d)` matched ordinary text) with bounded `1 MiB` UTF-8 binary stream reads across both `sentinel_hook.py` and `sentinel_hook.ps1`. Malformed/truncated JSON fails safe with `exit 0` and only explicit `StopFailure`/`Stop` events may write `trigger.json`.
   - **Expanded Non-Response JSONL Filtering**: Adds `attachment`, `file-history-delta`, `api-request-shape`, and `api-request-route` to `RelayNonResponseRecordTypes` and `RelayPartialSkipTypePattern`.

2. **Full-Stack Multi-Port Per-Account Proxy Architecture ([`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`src-tauri/src/identities/orchestrator/`](../src-tauri/src/identities/orchestrator/config.rs) / [`src-tauri/src/browser/workspaces.rs`](../src-tauri/src/browser/workspaces.rs) / [`src/identities/SmartRelayModal.tsx`](../src/identities/SmartRelayModal.tsx) / [`src/identities/IdentityActionDialogs.tsx`](../src/identities/IdentityActionDialogs.tsx))**
   - **Unified `proxy_baseline` Global Fallback**: Exposes read-only `effective_global_proxy` / `effective_global_proxy_with_db` (preferring SQLite `state.proxy_baseline` before falling back to live `~/.claude/settings(.local).json`) across `orchestrator/evaluator.rs`, `slots.rs`, and `browser/workspaces.rs`, preventing an active slot's dedicated port from bleeding into unrelated accounts.
   - **Eliminated `"current"` Key & Lifecycle Inheritance/Cleanup**: Strictly rejects and leniently strips temporary `"current"` keys from `slot_proxies`, purges deleted accounts via `remove_account_entries`, automatically inherits bound browser slot proxies on initial save and warming promotion, and fixes `browser_save` self-rollback while preserving explicit `proxy.direct` overrides.
   - **Bidirectional Smart Relay Alignment & Safe Active-CLI Apply**: Adds **Adopt browser exit**, explicit-only **Sync to browser**, one-click **Lock proxies from browser**, direct-baseline pills, and **Apply to CLI now** (`identities_apply_active_slot_proxy`, guarded against live `claude.exe` processes), plus accurate effective-proxy display across switch/promote/restore confirmation dialogs (`2,577` 1:1 bilingual locale keys).

3. **Mihomo Multi-Port Dedicated Listener & `tun:` Sequence Support + Clean Rolling Local Deploys ([`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-model.ts`](../src/risk-model.ts) / [`src/risk-verification.tsx`](../src/risk-verification.tsx) / [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1))**
   - **Multi-Port Listeners & Indented `tun:` Sequences**: Supports indented YAML sequence lists under `tun:` (`dns-hijack`, `inet4-route-exclude-address`, etc.) and parses multiple dedicated listener ports (`dedicated_listener_ports: Vec<u16>`, retaining single-port compat) across both inline `proxy:` listeners and `IN-NAME`/`AND`/`OR` rules targeting non-`DIRECT`/`REJECT` groups (with nested negation handling), surfaced in Risk Verification UI.
   - **Rolling Host Backups & Clutter Cleanup**: Moves host `.exe` rollback backups in [`scripts/deploy-local.ps1`](../scripts/deploy-local.ps1) into `.deploy-backups/host/` (retaining the latest 3) and prunes retired `dist/` and legacy `.backup-*` files after SHA-256 verification.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.8` to `v0.4.9` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.9_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.9_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
