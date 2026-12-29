# `docs/formal/` — Claude-Local 核心状态机 TLA+ 形式化规范

本目录存放 `Claude-Local` 四条最高风险并发/安全主路径的离线 TLA+ 形式化状态机模型（对应 The Poteto Pyramid **L4 形式化验证层**）。所有模型均为纯逻辑规范，不访问真机文件系统、真实账号或外部网络。

## 规范清单与源码映射

| TLA+ 规范 | 对应生产源码 | 核心安全不变量 |
| :--- | :--- | :--- |
| [VaultSwitchAndSlotLease.tla](VaultSwitchAndSlotLease.tla) | `src-tauri/src/lock_rank.rs`、`src-tauri/src/identities/switch_tx.rs`、`src-tauri/src/identities/database.rs`、`src-tauri/src/identities/orchestrator/slots.rs` | `TypeOK`、`NoDeadlock`（双车道严格锁序 + 零 Browser↔Orchestrator 交叉嵌套）、`NoProxyBaselinePollution`（`proxy_baseline` 必先于 `settings(.local).json` 写盘）、`NoConcurrentSlotConflict`（`cli-slots` 租约互斥与当前号隔离） |
| [QuotaLedgerMultiWriter.tla](QuotaLedgerMultiWriter.tla) | `scripts/claude_quota.py`、`scripts/claude_quota_online.py` | `TypeOK`、`NoAccountWipeOnCorrupt`（损坏账本 fail-closed 隔离至 `.corrupt.<ts>` 绝不抹除他号）、`NoCrossAccountPoisoning`（Scenario G + OAuth 身份绑定证明）、`AnchorMonotonicity`（单调新锚点不被旧锚点覆盖） |
| [KillSwitchPerSlot.tla](KillSwitchPerSlot.tla) | `src-tauri/src/browser/kill_switch_fsm.rs`、`src-tauri/src/browser/kill_switch.rs` | `TypeOK`、`FatalReasonOnly`（仅 `TunDropped`/`RestrictedCountry`/`CrossCountry` 触发熔断）、`NoBlindWindowOnInitialOffline`（初启离线禁落入 `120s` 盲窗）、`ResidualPreemptsWithFastRekill`（残余未闭槽位强制 `3s` 重杀收敛）、`TrippingPendingNonEmpty` |
| [RelayProactiveHandoff.tla](RelayProactiveHandoff.tla) | `src-tauri/src/identities/orchestrator/relay_engine.rs`、`src-tauri/src/identities/orchestrator/evaluator.rs`、`src-tauri/src/identities/usage.rs`、`scripts/claude-relay.ps1` | `TypeOK`、`NoBlindBgChoice`（无确认模态框禁盲发 `'2'`）、`BoundedExternalDeferral`（`defer_forced_stop` 有界等待且不越 `HardCapPct`）、`SameExitForkBlocked`（同出口 `fork_resume` 硬阻断降级 `clean_handoff`）、`AuthFailureQuarantined`（`auth_failure` 5h 隔离）、`NoForkDoubleCounting`（`fork-ignore-sessions.json` 零双计） |

## 使用 TLC 离线运行模型检查

1. 准备本地 JDK 17+ 与官方 [`tla2tools.jar`](https://github.com/tlaplus/tlaplus/releases)（勿将 `.jar` 或状态转储提交至 Git）。
2. 在临时目录编写对应 `.cfg` 有限常数配置，示例（以 `VaultSwitchAndSlotLease.tla` 为例）：

```text
SPECIFICATION Spec
CONSTANTS
  Threads = {"t1", "t2"}
  Accounts = {"a1", "a2"}
  Slots = {"s1", "s2"}
  Proxies = {"p1", "p2"}
INVARIANTS
  TypeOK
  NoDeadlock
  NoProxyBaselinePollution
  NoConcurrentSlotConflict
```

3. 执行离线状态空间穷举校验：

```powershell
java -XX:+UseParallelGC -cp path\to\tla2tools.jar tlc2.TLC -workers auto -config VaultSwitchAndSlotLease.cfg docs\formal\VaultSwitchAndSlotLease.tla
```

### 其余三份模型推荐 `.cfg` 有限常量

- **`QuotaLedgerMultiWriter.tla`**：`Writers = {"w1", "w2"}`、`Accounts = {"a1", "a2"}`、`MaxTime = 3`、`MaxUtil = 2`，核验 `TypeOK`、`NoAccountWipeOnCorrupt`、`NoCrossAccountPoisoning`、`AnchorMonotonicity`。
- **`KillSwitchPerSlot.tla`**：`Slots = {"s1", "s2"}`、`Countries = {"US", "JP", "CN"}`、`RestrictedCountries = {"CN"}`，核验 `TypeOK`、`FatalReasonOnly`、`NoBlindWindowOnInitialOffline`、`ResidualPreemptsWithFastRekill`、`TrippingPendingNonEmpty`。
- **`RelayProactiveHandoff.tla`**：`Accounts = {"a1", "a2", "a3"}`、`Exits = {"e1", "e2"}`、`Sessions = {"s1", "s2"}`、`SoftThresholdPct = 85`、`HardCapPct = 95`、`MaxExternalWait = 2`、`AuthQuarantineTicks = 3`，核验 `TypeOK`、`NoBlindBgChoice`、`BoundedExternalDeferral`、`SameExitForkBlocked`、`AuthFailureQuarantined`、`NoForkDoubleCounting`。

## 维护契约

- 每当调整双车道锁序、切号阶段顺序、账本合并规则、Kill-Switch 状态机或主动接力交接协议时，须同步更新对应 `.tla` 模型及生产单测，确保模型与源码不发生漂移。
