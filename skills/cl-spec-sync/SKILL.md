---
name: cl-spec-sync
description: 当新增模型/定价、调整路由/NO_PROXY/CIDR、修改 CLI 遥测护盾/洁净室键/限制常量或变更 Tauri IPC 与双语词条时，走 spec/*.json 单一真源并完成跨语言零漂移生成与校验。
---

# `cl-spec-sync` — 跨语言单一真源同步（SSOT）

## 铁律
1. **先改真源，禁改产物**：所有跨端常量仅在 `spec/*.json` 修改，禁止手工编辑：
   - `src-tauri/src/generated_specs.rs`
   - `src/generated/specs.ts`
   - `src/ipc/generated/bindings.ts`
   - `src/locales/generated-keys.d.ts`
   - `scripts/{claude-relay.ps1,claude-subagent.ps1,claude_quota.py,claude_quota_online.py}` 中的 `# === BEGIN/END GENERATED SPEC:<name> ===` 围栏区块。
2. **严守打包边界**：绝不新增文件到 `scripts/runtime-resources.json`（恒定 7 项）；两份 PS1 保持 **UTF-8 WITH BOM + 纯 LF**，其余全部 **UTF-8 no-BOM + 纯 LF**。
3. **不碰禁区**：严禁修改 `AGENTS.md`、`.local/` 或本机 `~/.claude/`。

## 标准流程
1. **编辑对应真源**：
   - 模型/别名/API 定价：`spec/models.json`
   - 域名路由/CIDR/ASN/NO_PROXY/国家黑名单：`spec/routing.json`
   - CLI 遥测护盾/槽位白名单：`spec/cli-shield.json`
   - 洁净室跨号隔离键（保留 `s13` 兼容）：`spec/cleanroom-keys.json`
   - 共享字节/超时/缓存上限：`spec/limits.json`
   - 6 处版本同步清单：`spec/version.json`
   - MV3 桥接协议与 KYC 白名单：`spec/mv3-bridge-schema.json`
2. **重新生成对应产物**：
   ```powershell
   python scripts/gen_specs.py
   # 若增删/改签了 #[tauri::command]：
   python scripts/gen_ipc_bindings.py
   # 若增删/改参了 src/locales/{zh,en}.yaml：
   python scripts/gen_i18n_types.py
   ```
3. **零漂移与 L2 静态门禁验收**：
   ```powershell
   python scripts/gen_specs.py --check
   python scripts/gen_ipc_bindings.py --check
   python scripts/gen_i18n_types.py --check
   python scripts/ci_guard.py --eol-mode=index
   ```
4. **验证下游编译与定向单测**：
   - Rust：`cargo clippy --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml --bin claude-local -- -D warnings`
   - 前端：`bun test` 与 `bun run build`
   - 脚本：`python scripts/test-runtime-resources.py` 及对应离线 `scripts/test-*.py`。

## 交付检查清单
- 3 套生成器 `--check` 全部退出码 `0`；
- `scripts/ci_guard.py` 报告 `spec-codegen-drift: PASS` 且 BOM/LF 零违规；
- 双语 `src/locales/{zh,en}.yaml` 键名与插值占位符 1:1 严格对齐。
