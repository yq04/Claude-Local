---
name: cl-constraint-mutate
description: 贯彻 poteto-mode 自变异约束原则：每次修复 Bug、竞态、安全或防封漏洞时，必须将经验下沉为 L1–L4 永久机器护栏，杜绝在 HANDOFF.md 堆砌散文警告。
---

# `cl-constraint-mutate` — 自变异约束（Self-Mutating Constraints）

## 信任倒金字塔下沉顺序（Poteto Pyramid）
修任何 Bug 前，按 **从强到弱** 依次自问，优先把防复发约束编进最高可行层：
1. **L1 类型 / API 边界**（最强，使非法状态不可表示）：
   - 如 `ImmediateWriteTx`、`LockLayer`、`PendingLaunchGuard`、`TauriCommandArgs<C>`、`I18nKey`、`GuardState` FSM。
2. **L2 静态门禁与架构适应度检查**：
   - 向 `scripts/ci_guard.py` 增加纯 stdlib 静态规则（附注释/单测剥离），或借 `cargo clippy -- -D warnings` / `tsc --noEmit --strict` 拦截。
3. **L3 跨语言单一真源（SSOT + Codegen）**：
   - 若属于多端手抄漂移（如 `NO_PROXY`、新模型定价、护盾键、国家列表），抽入 `spec/*.json` 并纳入 `scripts/gen_specs.py --check`。
4. **L4 确定性回归 / 状态机 / 属性测试**：
   - 为边界条件、并发交错、崩溃回滚、截断输入补离线合成单测（Rust `#[cfg(test)]`、Bun `*.test.ts`、Python `scripts/test-*.py`）。
5. **L5 极薄散文层（最后手段）**：
   - 仅当规则无法被 L1–L4 表达时，才用 1–2 行记入对应目录 `CLAUDE.md`；**禁止向 `HANDOFF.md` 追加流水账或超 28 KiB 预算**。

## 执行闭环
1. **红灯复现**：先写出能稳定复现缺陷的最小失败断言（测试或静态规则）。
2. **评估上提**：检查能否顺手用 L1/L2/L3 消灭整类同类缺陷，而非只打局部 `if` 补丁。
3. **最小修复**：实施最小改动使新护栏与全部既有测试转绿，严禁改写无关文件或引入外部网络依赖。
4. **双面证明**：
   - 证明新护栏对旧缺陷**确定失败**（防空转测试）；
   - 证明修复后 `python scripts/ci_guard.py --eol-mode=index` 与对应测试集**全部通过**。

## 禁止事项
- 禁止仅靠“请在文档里记住不要这样做”收尾；
- 禁止用静默 `.catch(() => null)`、`#[allow(...)]` 或跳过 `--check` 掩盖违例。
