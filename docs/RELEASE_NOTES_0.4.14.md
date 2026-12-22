<!-- [INPUT]: Verified v0.4.14 CLI relay oversized-JSONL freeze elimination, O(N) PS 5.1/7 anchored redaction regexes, deduplicated continued-in subagent classification, verified-native-handoff fast path, Claude Code 2.1.354 3-phase Base64 PowerShell AST sidecar exclusion, streaming O(1)-memory subagent failover guards & dead-code pruning, and Rust handoff.rs adaptive 256 KiB -> 4 MiB tail window atop v0.4.13. -->
<!-- [OUTPUT]: Bilingual public GitHub Release notes for Claude-Local v0.4.14 (no automatic updater; non-disruptive Windows x64 upgrade). -->
<!-- [POS]: Tracked documentation artifact paired with git tag v0.4.14 and SHA256SUMS.txt. -->

# Claude-Local v0.4.14

> **独立 Windows x64 发行说明 / Standalone Windows x64 Release Notes**
> 发布日期 Date: `2026-12-22` · 应用标识 Bundle ID: `ai.local.claude-local` · 主程序 Executable: `claude-local.exe` · 伴侣浏览器 Companion Browser: `Claude-Local-Browser`

---

## 中文说明

### 核心更新摘要

`v0.4.14` 聚焦 **根治多 MB 超长单行 `.jsonl` 会话/子代理日志引发的 CLI 额度接力卡死** 与 **子代理/原生交接全链路流式性能优化及死代码清理**，在保持全部持久化归档协议与 `s13` 净室隔离不变量 100% 兼容的前提下，将重负载长会话切号交接耗时从分钟级降至毫秒级：

1. **P0 根治大体积超长单行 `.jsonl` 下的 CLI 接力卡顿与 300s 侧车误等待（[`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1)）**
   - **自适应有界 `FileStream.Seek` 尾部读取全面替代 `Get-Content -Tail`**：重构 `Read-JsonlTailLines` 与 `Read-HandoffTextWindow`，移除 PowerShell `Get-Content -Tail`（其在含数百 KB 单行工具输出的数 MB `.jsonl` 文件上因 `SeekItemsBackward` 逐块倒退重解码导致单文件数十秒冻结）与无上界 `$StartOffset` 全量流式读取；改用 `512 KiB` / `256 KiB` 起步、不足 `8` 条完整行时自动倍增至 `4 MiB` 上限的反向字节窗口（兼容 `>4 MiB` 超长单行局部截断兜底与偏移 `0` UTF-8 BOM 剥离），单文件尾部探测收敛至毫秒级。
   - **消除 Windows PowerShell 5.1 脱敏正则二次方回溯**：在 `Remove-HandoffSensitiveText`、`Format-NeutralCheckpointMarkdown` 与 `Remove-ForkVisibleSensitiveText` 引入 `MaxLen + 4096` 前置截断、`OrdinalIgnoreCase` `IndexOf` 子串快筛与词首边界锚定 `(?<=^|...)` 路径正则，彻底消除 `.NET Framework 4.8` 在百 KB 级无空白单行载荷上的 `O(N^2)` 正则回溯卡死。
   - **`continued-in` 镜像子代理去重与原生检查点零重扫快路径**：`Get-InterruptedSubagentsSummary` 按小写 stem 跨主会话与 `continued-in` 延续会话合并选取最新 `(Meta, Jsonl)`，并在进入 `Classify-SubagentTranscript` 前登记 `$seenIds`，杜绝跨目录与陈旧 `adopt.json` 重复分类已完结的大体积子代理日志；新增 `Resolve-VerifiedNativeRelayHandoff` 与 `Get-SessionSubagentIdLiterals`，当原生 `--orchestrate relay_switch` 已生成经校验的 `latest-handoff.{md,json}` 时，直接从轻量文件名、`.meta.json`（`<=64 KiB`）与 `adopt.json` 提取子代理标识并完成 `%TEMP%\ws-ctx-*` 中性化重投影，跳过 PS1 侧对多 MB `.jsonl` 正文的重复扫描。
   - **文件指纹缓存轮询、Claude Code `2.1.354` AST 侧车排除与死代码清理**：交互期 2 秒实时 429 轮询新增 `Length:LastWriteTimeUtc.Ticks:StartOffset` 缓存，未增长的多 MB 子代理文件零磁盘重读；`Test-HasActiveExternalWorker` 与 `Test-HasLiveChildShellOrWork` 精确排除 Claude Code `2.1.354` 常驻 PowerShell AST 安全解析侧车（覆盖 UTF-16LE Base64 `$parseScript=` 全部 3 种字节相位对齐），杜绝切号退场时误判外部子进程存活而阻塞 300 秒；清理 `ConsoleInputInjector` 未使用的历史 C# 注入方法与冗余局部变量。

2. **P1 子代理流式 `O(1)` 内存故障转移守卫、死代码清理与原生交接超长尾行扩容（[`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py)）**
   - **`claude-subagent.ps1` 流式 `O(1)` 内存守卫与精简**：将 `Test-SlotSessionHasMutatingToolUse` 严格门控在非只读且首轮因 429/鉴权失败拟跨槽故障转移的候选路径（常规正常完结运行零 `.jsonl` 回扫），并改用 `FileStream` + `StreamReader` + `IndexOf('tool_use')` 流式扫描替代整文件 `Get-Content` 数组物化；以流式 `Test-SlotTranscriptHasConversation` 替代已废弃的 `Sanitize-TranscriptLines` 整文件重解析死代码，同步对齐 `256 KiB → 4 MiB` 自适应交接窗口与 `O(N)` 锚定路径脱敏。
   - **Rust `handoff.rs` 自适应尾部窗口扩容**：`read_bounded_head_tail` 新增 `256 KiB → 4 MiB` 自适应尾部倍增扩展（完整尾行不足 `8` 行时自动扩容），防止末尾紧跟 `>256 KiB` 工具结果单行时截断前序助手进度摘要与改动文件列表；双端（PS 5.1 / PS 7 + Rust）新增 `900 KiB` 超长单行、镜像 `continued-in` 去重、原生交接快路径与三相位 AST 侧车离线合成回归。

### 兼容性与无损升级说明

- **持久化数据 100% 向下兼容**：完整保留 `BAGAID01` 魔数、`.baga` 加密归档、SQLite `user_version = 3`、账号 HMAC 规则、既有 `CCBaga` 浏览器种子派生域、`s13` 设备与 `cachedExperimentData` 不变量、`166×286` `.identity-card`、20 项 `REQUIRED_CHECK_IDS`、7 项 `runtime-resources.json`、固定 MV3 扩展公钥与扩展 ID（`ejcmmmehjkifepdoejgbaleeogcfagjg`）、显式代理模式 `/duet` 参数以及 `%APPDATA%\ai.local.claude-local` 目录结构。
- **平滑无中断升级**：支持从 `0.1.x`–`0.4.13` 直接升级至 `v0.4.14`，无需清除老浏览器资料或重新登录，不强制中断在线 `claude.exe` 会话。升级桌面端后建议通过智能接力入口或 `--orchestrate install_wrappers` 同步刷新 `~/.local/bin` 下的 CLI 接力包装脚本。
- **校验与核验**：安装前可用 PowerShell 校验并对比随附 `SHA256SUMS.txt`：
  ```powershell
  Get-FileHash .\Claude-Local_0.4.14_x64-setup.exe -Algorithm SHA256
  ```

---

## English Release Notes

### Highlights

**`v0.4.14`** eliminates **multi-minute CLI quota relay hangs on multi-MB `.jsonl` transcripts containing oversized single-line tool outputs** and hardens **streaming `O(1)`-memory subagent/handoff performance with dead-code cleanup**, reducing heavy-session cross-account relay latency from minutes to milliseconds while preserving 100% archive and `s13` cleanroom compatibility:

1. **P0 Elimination of Oversized-JSONL CLI Relay Freezes & 300s AST Sidecar False Deferrals ([`scripts/claude-relay.ps1`](../scripts/claude-relay.ps1))**
   - **Adaptive Bounded `FileStream.Seek` Tail Reading Replacing `Get-Content -Tail`**: Replaces PowerShell `Get-Content -Tail` (whose `SeekItemsBackward` UTF-8 re-decoding stalls for tens of seconds per file on multi-MB `.jsonl` transcripts with multi-hundred-KB single-line tool results) and unbounded `$StartOffset` streaming across `Read-JsonlTailLines` and `Read-HandoffTextWindow` with an adaptive backward byte window (`512 KiB` / `256 KiB` doubling up to `4 MiB` when `< 8` complete lines are found, with `> 4 MiB` partial-line fallback and offset-`0` UTF-8 BOM stripping).
   - **Linear-Time `O(N)` Redaction Regexes Across PowerShell 5.1 & 7**: Adds `MaxLen + 4096` pre-truncation, `OrdinalIgnoreCase` `IndexOf` fast guards, and token-start `(?<=^|...)` lookbehind anchors across `Remove-HandoffSensitiveText`, `Format-NeutralCheckpointMarkdown`, and `Remove-ForkVisibleSensitiveText`, eliminating quadratic backtracking freezes in `.NET Framework 4.8` on `900 KB+` non-whitespace blobs.
   - **Deduplicated `continued-in` Subagent Classification & Verified Native Handoff Fast Path**: `Get-InterruptedSubagentsSummary` merges `(Meta, Jsonl)` by case-insensitive stem across primary and `continued-in` backgrounded sessions (selecting the fresher write timestamp) and records `$seenIds` prior to `Classify-SubagentTranscript`, preventing repeated multi-MB scans of finished subagents across mirrored session trees and stale `adopt.json` jobs; adds `Resolve-VerifiedNativeRelayHandoff` + `Get-SessionSubagentIdLiterals` so `clean_handoff` reuses verified native `relay_switch` checkpoints without re-reading `.jsonl` bodies in PowerShell.
   - **Stamp-Cached Live 2s Polling, Claude Code `2.1.354` AST Sidecar Exclusion & Dead-Code Cleanup**: Caches `(Length, LastWriteTimeUtc.Ticks, StartOffset)` across 2-second live 429 polls so idle subagent files incur zero disk reads; excludes Claude Code `2.1.354`'s persistent PowerShell AST security parser sidecar across all 3 UTF-16LE Base64 byte-phase alignments of `$parseScript=` in `Test-HasActiveExternalWorker` and `Test-HasLiveChildShellOrWork`; prunes unused legacy C# console-injection helpers.

2. **P1 Streaming `O(1)`-Memory Subagent Failover Guards, Dead-Code Pruning & Adaptive Native Handoff Window ([`scripts/claude-subagent.ps1`](../scripts/claude-subagent.ps1) / [`src-tauri/src/identities/handoff.rs`](../src-tauri/src/identities/handoff.rs) / [`scripts/test-cli-orchestrator-scripts.py`](../scripts/test-cli-orchestrator-scripts.py))**
   - **Streaming Subagent Guards & `Sanitize-TranscriptLines` Removal**: Gates `Test-SlotSessionHasMutatingToolUse` strictly on non-`-ReadOnly` early 429/auth failover candidates (zero `.jsonl` read on normal succeeding runs) using streaming `FileStream` + `StreamReader` + `IndexOf('tool_use')` pre-filtering; replaces the obsolete 102-line `Sanitize-TranscriptLines` full-file pass with O(1)-memory `Test-SlotTranscriptHasConversation` while aligning adaptive `256 KiB → 4 MiB` tail windows and `O(N)` anchored path redaction.
   - **Rust `handoff.rs` Adaptive `256 KiB → 4 MiB` Tail Expansion**: Upgrades `read_bounded_head_tail` to double its tail window up to `4 MiB` whenever fewer than `8` complete JSONL lines fit in `256 KiB`, preserving assistant progress digests and touched-file manifests ahead of oversized trailing tool outputs, covered by new Rust and PS 5.1/7 synthetic regressions.

### Compatibility & Non-Disruptive Upgrade

- **Full Backward Compatibility**: `BAGAID01` vault headers, `.baga` archives, SQLite `user_version = 3`, account HMAC rules, legacy `CCBaga` browser seed derivation strings, `s13` device & `cachedExperimentData` invariants, `166×286` identity cards, 20 `REQUIRED_CHECK_IDS`, 7-entry `runtime-resources.json`, fixed MV3 extension key/ID (`ejcmmmehjkifepdoejgbaleeogcfagjg`), explicit-proxy `/duet` flags, and `%APPDATA%\ai.local.claude-local` paths remain unchanged.
- **Seamless In-Place Upgrade**: Upgrades directly from `0.1.x`–`0.4.13` to `v0.4.14` without clearing profiles or interrupting active `claude.exe` sessions. Refresh `~/.local/bin` CLI wrappers via Smart Relay or `--orchestrate install_wrappers` after upgrading.
- **Checksums**: Compare `Claude-Local_0.4.14_x64-setup.exe` against the published `SHA256SUMS.txt` asset via:
  ```powershell
  Get-FileHash .\Claude-Local_0.4.14_x64-setup.exe -Algorithm SHA256
  ```

---

## Attribution & License

- Maintained in this repository as an independent Windows x64 project under the [MIT License](../LICENSE) with preserved third-party copyright notices in [NOTICE](../NOTICE.md).
