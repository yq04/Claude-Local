---
name: cl-narrow-refactor
description: 按 pstack 窄 PR 纪律对 Claude-Local 执行行为保持重构：每次仅推进一个正交不变量、锁死跨层架构边界、保留历史存储兼容并验证零回归。
---

# `cl-narrow-refactor` — `pstack` 窄 PR 行为保持重构

## 铁律
1. **单次单不变量**：每次拆分或重构只解决一个结构问题（如模块解耦、状态机抽离、IPC 收口），禁止混入无关功能改写或顺手修改外部业务语义。
2. **持久格式红线不可动**：保持 `BAGAID01`、`.baga` 编码、SQLite `user_version=3`、账户 HMAC、`CCBaga` 浏览器种子域、`s13` 设备指纹连续性、身份卡 `166×286` 尺寸与 Python 唯一配额账本写入方不变。
3. **遵守仓库 L2 硬边界**：
   - SQLite 写事务统一走 `Database::write_tx()` / `ImmediateWriteTx`（禁止生产代码裸调 `.transaction()`）；
   - 遵守 `LockLayer` 锁序等级，绝不跨锁持锁执行网络或外部进程 I/O；
   - 生产 Rust 全仓零 `PROCESS_VM_READ` / `ReadProcessMemory`；
   - 生产前端 `src/` 仅 `src/ipc/client.ts` 允许导入 `@tauri-apps/api/*`，禁止对 `invokeCommand(...)` 直接链 `.catch(() => null)` / `.catch(() => {})`（统一用 `safeIgnoreIpc`）。

## 执行步骤
1. **先盘清输入输出与边界**：阅读目标目录 `CLAUDE.md` 与文件头 `[INPUT]/[OUTPUT]/[POS]`，列出外部调用方与对外签名。
2. **建立保护网**：确认已有单测或先补一条确定性特征测试，证明重构前基准行为全绿。
3. **窄步切片落地**：
   - 先提取纯函数/无 I/O 状态机或类型边界，再把原入口委托过去；
   - 保持旧导出签名或序列化兼容（如 `#[serde(default)]`），避免跨模块级联破坏；
   - 不顺手删改他人正在编辑的无关模块，绝不中断运行中的 `claude.exe`。
4. **同步元信息与静态验收**：
   - 更新改动文件的 `[INPUT]/[OUTPUT]/[POS]` 头注释与同目录 `CLAUDE.md`；
   - 若涉及 `#[tauri::command]` 移动或签名变更，运行 `python scripts/gen_ipc_bindings.py`；
   - 运行 `python scripts/ci_guard.py --eol-mode=index` 及受影响层的离线测试。

## 退出条件
- 对外行为、存储格式、双语键与 UI 几何零退化；
- `ci_guard.py`、受影响侧 `clippy -D warnings` / `tsc --noEmit` / 离线单测全部通过；
- 新增/改动文件满足 UTF-8 no-BOM + 纯 LF（PS 5.1 白名单 3 文件除外）。
