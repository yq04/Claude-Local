<!-- [INPUT]: Verified v0.4.10 multi-source IP purity consensus engine (my.ippure.com/RIPEstat/proxycheck.io/ipquery.io, broadcast/Tier-1/IPXO lease/subnet proxy detection, tightened residential allowlists), high-priority ephemeral `--settings` CLI proxy lock across claude-relay.ps1/claude-subagent.ps1 + unified store.rs/claude_cli.rs alignment, Mihomo `sub-rules:` & `listeners[].rule` parser + multi-port fail-closed TUN `REJECT-DROP` template, persistent `exit-baseline.json` migration guard & Kill-Switch drift alerts, and panoramic Risk Verification (multi-slot batch purity, 32-hex HTTPS EDNS leak check, project `.claude/settings` conflict scan) atop v0.4.9. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.10 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.10 and SHA256SUMS.txt. -->

# Claude-Local v0.4.10

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-06` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.10` 围绕多端口住宅代理防封与出口纯净度防误放，参考 `IPQuality`、`mihomo`、`sandbox-runtime` 与 `camoufox` 等优质开源工程设计，落地四大全栈安全加固：

1. **多源 IP 纯净度共识引擎与白名单收紧（[`src-tauri/src/browser/network.rs`](../src-tauri/src/browser/network.rs) / [`src/browser-model.ts`](../src/browser-model.ts) / [`src/browser-network.ts`](../src/browser-network.ts)）**
   - **消除假住宅/骨干网/商业租赁段误放**：收紧前后端 1:1 住宅白名单——`ntt` 仅精确匹配 `ntt communications/docomo/ocn`；移除过宽裸词 `verizon` / `uunet` / `pccw`（`AS701` 拦截裸 `VERIZON-BUSINESS` 且不再对非 FiOS 商业段错贴 `"Fios"` 别名）；扩充 70 项 `HOSTING_ASNS` 纳入 Tier-1 骨干网（`AS2914`/`AS3356`/`AS1299`/`AS6453`/`AS3257`/`AS6762`/`AS3491`/`AS9002`）与 `ipxo`/`netutils`/`internet utilities`/`abuseradar` 关键词。
   - **取消单源宽松降级，接入四源并发共识验纯**：不再仅凭单源 `hosting == false` 直接判绿灯；经目标代理并发查询 `my.ippure.com/v1/info`（`isResidential`/`isBroadcast`/`fraudScore`）、`stat.ripe.net`（`rir` 与 BGP `network-info`）、`proxycheck.io/v2`（`devices.subnet` 代理密度）及 `api.ipquery.io`（含 15s 有界内存缓存与短超时优雅降级），同步扩展 `Exit` 结构体与 `Report::valid()` 校验，对广播 IP、非住宅段、RIR/GeoIP 区域冲突与 `devices.subnet > 0` 一票标红阻断。

2. **CLI 全路径高优先级多端口代理锁死（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`src-tauri/src/claude_cli.rs`](../src-tauri/src/claude_cli.rs)）**
   - **高优先级临时 `--settings` 压制本地与项目覆盖**：`claude-relay.ps1` 与 `claude-subagent.ps1` 通过优先级高于 `~/.claude/settings.json` 及工作区 `.claude/settings(.local).json` 的临时 `--settings` 注入全套 8 项大小写代理与完整 RFC1918/`.local` `NO_PROXY`；修复接力换号循环按端口变化必重写、覆盖非交互 `-p` 模式、支持 PowerShell 5.1/7 双引擎合并混合大小写用户 `--settings` 及代理槽位切回无代理时的临时文件回收，并同步加固 `Stop-ClaudeDaemonIfAlive`。
   - **统一 `store.rs` 与 `claude_cli.rs` 对齐**：抽取 `sync_active_settings_proxy()` 覆盖 `save_current()` 转正、`switch()` 同号快路径、`switch()` `policy.settings == false`（不再回退旧全局基线）、`recover()` 与 `recover_clean()` 全部 5 条路径，同时剥离顶层点分代理键（`env.HTTP_PROXY` 等）并补全安全 `NO_PROXY`；`claude_cli.rs` 优先读取活跃 CLI 账号代理。

3. **Mihomo `sub-rules:` 解析优先升级与多端口防串流模板（[`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-model.ts`](../src/risk-model.ts)）**
   - **原生解析 `sub-rules:` 与 `listeners[].rule`**：`mihomo.rs` 新增 `Section::SubRules`、引号感知流式数组解析与 `listeners[].rule` 专属端口识别，遇终结符 `MATCH` 立即短路防止不可达死规则绕过 `198.18.0.0/15,REJECT` Fake-IP 防漏核验，同时 100% 向下兼容既有 `proxy:` 与 `IN-NAME`。
   - **多端口 Clash 覆写模板升级**：`buildMultiPortClashYaml` 改为每监听口绑定独立 `sub-rules:`（内置 Fake-IP/QUIC/STUN/私网防漏 + `MATCH,<槽位组>`），补齐 `segment.com`、`a-cdn.claude.ai`、`anthropic-api.com`，并提供多端口 TUN 逃逸 fail-closed `REJECT-DROP` 选项。

4. **持久化出口基线迁移守卫与全景风控体检（[`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src/risk-verification.tsx`](../src/risk-verification.tsx)）**
   - **持久化 `exit-baseline.json` 与迁移强阻断**：槽位与养号卡仅允许已确认的纯净非受限国住宅出口写入持久化基线；`browser_save` 更换代理若检测到跨城/跨 ASN 迁移或目标为广播/非住宅/脏代理子网时弹窗强阻断确认（含乐观并发 `(slot, prev_proxy)` TOCTOU 复核与检查期禁用输入）；`kill_switch.rs` 持久化基线并新增 `exit_broadcast`、`exit_non_residential` 与 `exit_asn_drift` 告警。
   - **风控全景巡检工作区**：支持批量巡检 `smart_relay_v1.json` 全部 `slotProxies` 与绑定槽位出口纯净度、通过 32 位随机子域 HTTPS `edns.ip-api.com` 实测远端 DNS 解析器归属（消除子串误报与失败降级误绿）、以及大小写无关扫描工作区 `.claude/settings(.local).json` 代理冲突（双语词库同步扩至 `2,624` 键 1:1 对齐）。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、显式代理模式 `/duet` 兼容参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.9` 直接升级至 `v0.4.10`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.10_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.10`** delivers four full-stack anti-ban & multi-port isolation upgrades inspired by `IPQuality`, `mihomo`, `sandbox-runtime`, and `camoufox`:

1. **Multi-Source IP Purity Consensus & Tightened Residential Allowlists ([`src-tauri/src/browser/network.rs`](../src-tauri/src/browser/network.rs) / [`src/browser-model.ts`](../src/browser-model.ts) / [`src/browser-network.ts`](../src/browser-network.ts))**
   - **Stops False-Green Broadcast, Tier-1 & Commercial Lease Exits**: Tightens 1:1 Rust/TypeScript residential allowlists (`ntt` restricted to `ntt communications/docomo/ocn`; removes overly broad `verizon`/`uunet`/`pccw`, rejecting bare `VERIZON-BUSINESS` even on `AS701` and preventing `"Fios"` mislabeling on blocked/commercial ranges); expands 70 `HOSTING_ASNS` to include Tier-1 transit ASNs (`AS2914`, `AS3356`, `AS1299`, `AS6453`, `AS3257`, `AS6762`, `AS3491`, `AS9002`) and `ipxo`/`netutils`/`internet utilities`/`abuseradar` markers.
   - **Four-Source Concurrent Purity Consensus**: Removes bare `hosting == false` green-light fallback; concurrently queries `my.ippure.com/v1/info` (`isResidential`/`isBroadcast`/`fraudScore`), `stat.ripe.net` (`rir` & BGP `network-info`), `proxycheck.io/v2` (`devices.subnet` proxy density), and `api.ipquery.io` through the target proxy (with bounded 15s caching and graceful fallback), updating `Exit` and `Report::valid()` to flag broadcast, non-residential, RIR-conflict, or dirty-subnet (`subnet > 0`) exits.

2. **High-Priority Ephemeral `--settings` CLI Proxy Lock & Unified `store.rs` Alignment ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1) / [`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/store.rs`](../src-tauri/src/identities/store.rs) / [`src-tauri/src/claude_cli.rs`](../src-tauri/src/claude_cli.rs))**
   - **Overrides `~/.claude/settings.json` & Project `.claude/settings(.local).json`**: Injects all 8 upper/lower proxy variables plus full RFC1918/`.local` `NO_PROXY` via high-priority ephemeral `--settings` in both `claude-relay.ps1` and `claude-subagent.ps1`, rewriting on every relay port switch, covering non-interactive `-p` mode, merging mixed-case user `--settings` cleanly across PS 5.1 and pwsh 7, cleaning up ephemeral settings on proxy-to-direct handoffs, and hardening `Stop-ClaudeDaemonIfAlive`.
   - **Closes All 5 `store.rs` Alignment Paths + `claude_cli.rs`**: Unifies `sync_active_settings_proxy()` across `save_current()` promotion, same-identity `switch()`, `policy.settings == false` switches (no longer reverting explicit slot proxies to old global baselines), `recover()`, and `recover_clean()`, while stripping top-level dotted proxy keys (`env.HTTP_PROXY`, etc.) and aligning `claude_cli.rs` to the active CLI slot proxy.

3. **Mihomo `sub-rules:` / `listeners[].rule` Parser & Anti-Bleed Multi-Port Template ([`src-tauri/src/risk_check/mihomo.rs`](../src-tauri/src/risk_check/mihomo.rs) / [`src/risk-model.ts`](../src/risk-model.ts))**
   - **Parser-First `sub-rules:` Support**: Adds `Section::SubRules`, quote-aware flow-sequence parsing, `listeners[].rule` dedicated-port recognition, and `MATCH` short-circuiting for `198.18.0.0/15,REJECT` Fake-IP verification while preserving 100% compatibility with `proxy:` and `IN-NAME`.
   - **Hardened Multi-Port Clash Template**: Upgrades `buildMultiPortClashYaml` to bind each listener to an isolated `sub-rules:` table (Fake-IP/QUIC/STUN/private guards + `MATCH,<group>`), adds `segment.com`, `a-cdn.claude.ai`, and `anthropic-api.com`, and offers fail-closed `REJECT-DROP` TUN escape rules.

4. **Persistent Exit Baseline Guard & Panoramic Risk Verification ([`src-tauri/src/browser/mod.rs`](../src-tauri/src/browser/mod.rs) / [`src-tauri/src/browser/kill_switch.rs`](../src-tauri/src/browser/kill_switch.rs) / [`src-tauri/src/identities/warming.rs`](../src-tauri/src/identities/warming.rs) / [`src-tauri/src/risk_check/probe.rs`](../src-tauri/src/risk_check/probe.rs) / [`src/risk-verification.tsx`](../src/risk-verification.tsx))**
   - **Persistent `exit-baseline.json` & Migration Gate**: Persists verified clean non-restricted residential baselines per browser slot and warming card; `browser_save` blocks cross-city/ASN or dirty-exit proxy migrations pending explicit user confirmation (with `(slot, prev_proxy)` TOCTOU recheck); `kill_switch.rs` persists baselines and detects `exit_broadcast`, `exit_non_residential`, and `exit_asn_drift`.
   - **Panoramic Risk Audit Panel**: Batch-audits all `slotProxies` and bound browser slots, runs 32-hex HTTPS `edns.ip-api.com` remote DNS leak checks (with word-boundary country matching and honest `warn` fallback presentation), and scans workspace `.claude/settings(.local).json` for proxy conflicts (`2,624` 1:1 bilingual keys).

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.9` to `v0.4.10` without clearing profiles or interrupting active `claude.exe` sessions.
- **Checksums**: Compare `Claude-Local_0.4.10_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.10_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
