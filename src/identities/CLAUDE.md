# identities/
身份工作台弹窗与卡片原语子模块，由 `../identities.tsx`（`IdentityPanel` 壳层）统一编排。
> L3 | 父级: ../CLAUDE.md
IdentityCardPrimitives.tsx: 共享工牌与弹窗纯呈现原语（`QuotaWindow`、`IdentityQuota`、`SubscriptionAndResets`、`IdentityName`、`IdentityCard`）、类型契约及 `sameStringArrays` / `sameActiveSessions` / `sameSlotSessions` / `canQueryLiveSessions` 等比较辅助；保持 `166×286` 卡片几何、零 `transform` 拖拽过渡与可访问性属性不变。
WakeupModal.tsx: 受控在线额度批量查询与 5h 自动续杯弹窗（`identity-online-query-dialog`，宽 `680`）；仅在 `open` 为真时懒挂载行列表并渲染 `<IdentityConnections />`，保持 `fallbackFocusRef={quotaOpenerRef}`。
SmartRelayModal.tsx: 受控多账号智能接力与 CLI 编排弹窗（`identity-relay-dialog`，宽 `720`）；持有弹窗内 CLI 包装安装、槽位代理草稿/错误、参与轮换区一键「按浏览器锁定代理」、双向 CLI<->浏览器对齐（「采用浏览器出口」+ 仅显式有效代理可点的「同步到浏览器」）、活跃正式账号安全「立即生效到 CLI」（`identities_apply_active_slot_proxy`，运行态禁用且实时联动草稿并校验同步错误）与直连基线胶囊，保留 `.identity-relay-banner-actions`、`.identity-relay-awaiting-pill`、单轴全宽表单对齐及 `{open ? (...) : null}` 懒挂载。
QuotaDetailsModal.tsx: 受控额度详情弹窗（`quota-details-dialog`，宽 `600`）；采用 5 层视觉层级（身份摘要卡 + `.quota-details-badges`、5h/7d 核心配额与 burn-eta + Fable 池、步调与提示条、保留全部内联操作与 `data-*` 契约的 `<dl>` 关键事实［含「可用主动重置次数」行内 `[data-open-resets-calibration]` 手动校准按钮与手动来源/日期标签］、折叠诊断区），底部仅保留 `browser.enterClaudeAi` 与 `quota.syncSubscription` 2 个高频按钮，持有 `quota_setup_status` 与版本诊断读取及只读诊断复制，通过 `restoreFocus={!suppressQuotaRestoreFocus}` 维持切往 `expiryEditor` 的焦点交接。
IdentityActionDialogs.tsx: 受控渲染 7 类身份操作确认与编辑弹窗（返回 CLI 浏览器、暂存当前身份、切换/转正/恢复确认［按 `currentEffectiveProxy`/`targetEffectiveProxy` 精确反映 `slotProxies` 与 `proxy_baseline`，直连空串绝不回退陈旧摘要代理］、删除、浏览器核验、重命名、订阅到期/套餐层级与可用主动重置次数校准［含 `自动同步`/`0..4` 芯片、`[data-manual-resets-input]` 与可选 `[data-manual-resets-expiry]`］）；复用本地 `LiveCliContinuityCallouts` 辅助并保持全部 `data-*` 选择器与 AlertDialog 焦点契约。
[PROTOCOL]: 变更子模块边界、弹窗宽度或焦点引用时更新此文件与 ../CLAUDE.md

Track A Smart Relay：CLI 表单增加同出口活动身份数选择，范围 1–5，默认 1，复用 108px 标签网格与 26px 按钮。额度预览对齐原生 reset_harvest 的有限期、72 小时临期及后续排序层级，并沿用 current_spent 与 awaiting_manual_reset 的区分。覆盖见 src/smart-relay-model.test.ts。
2.47（`SmartRelayModal.tsx` 防回切锁定可视化与解除对齐）：解除冷却统一调用 `clearAccountCooldown(acc.id, true)` 对齐原生 `clear_cooldown_in`，对处于 `noReturnAccountId` 锁定期的账号展示 `relay.noReturnBadge` 胶囊与 `relay.clearNoReturn` 一键解锁按钮，并移除 `installCliWrappers` 冗余三元表达式。
2.50（封禁/归档账号弹窗交互与养号转正代理提示）：`IdentityCardPrimitives.tsx` 新增 `BanEditorState` 与 `formatBannedDateShort`；`IdentityActionDialogs.tsx` 新增轻量无双滚封禁/备注编辑弹窗、封禁卡彻底删除补充提示，并放开养号转正确认窗 `shownTargetProxy` 展示目标 CLI 代理；`QuotaDetailsModal.tsx` 在主体增补封禁状态条/恢复与备注按钮及正常已保存卡行内「移入封禁区」入口（保持页脚 2 按钮契约不变）；`SmartRelayModal.tsx` 对认证熔断隔离账号提供「移入封禁区」直达入口并向同出口/锁代理计算透传 `state?.banned_accounts`；`WakeupModal.tsx` 按需展示已自动跳过的封禁归档账号只读计数提示。
