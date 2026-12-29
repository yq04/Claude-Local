// AUTO-GENERATED FROM src/locales/zh.yaml & en.yaml — DO NOT EDIT
// LOCALES_SHA256: 12240aed28ccb69719f0d042eec5113cdfcfabe24433840d9a306d3a4c32a99c
// Regenerate with: python scripts/gen_i18n_types.py
/**
 * [INPUT]: src/locales/zh.yaml and src/locales/en.yaml (strict 1:1 keys & {slot} placeholders).
 * [OUTPUT]: Compile-time I18nKey, I18nParams, I18nKeyWithParams, and I18nKeyNoParams declarations.
 * [POS]: L3 generated localization type surface for compile-time safe t() calls.
 * [PROTOCOL]: Run `python scripts/gen_i18n_types.py` after editing zh.yaml / en.yaml.
 */

export type I18nParamValue = string | number;

export interface I18nParams {
  " 项": Record<string, never>;
  " 项。": Record<string, never>;
  "CLI 代理地址格式无效，无法同步到浏览器。": Record<string, never>;
  "CLI 安装": Record<string, never>;
  "CLI 安装记录": Record<string, never>;
  "Canvas #{v0} · OfflineAudioContext {v1}Hz 正常": { v0: I18nParamValue; v1: I18nParamValue };
  "Canvas / 音频接口能力": Record<string, never>;
  "Canvas / 音频接口读取失败，结果未知": Record<string, never>;
  "Canvas 2D 不可用": Record<string, never>;
  "Canvas 2D 可绘制；OfflineAudioContext 不可用，音频能力未知": Record<string, never>;
  "Canvas 2D 被禁用": Record<string, never>;
  "Canvas 与布局矩形使用稳定种子；不作为机器完全一致。": Record<string, never>;
  "Canvas 像素熵异常或被拦截": Record<string, never>;
  "Canvas 绘制与音频接口能力": Record<string, never>;
  "Clash Verge 链式分流": Record<string, never>;
  "Claude Code CLI": Record<string, never>;
  "Claude Code 卸载未完成，部分程序仍存在。": Record<string, never>;
  "Claude Code 原生目录已变化，已停止操作。": Record<string, never>;
  "Claude Code 原生目录是外部链接，已停止操作。": Record<string, never>;
  "Claude Code 原生重装失败，请检查网络和安装目录权限。": Record<string, never>;
  "Claude Code 启动器是自定义文件，已停止操作。": Record<string, never>;
  "Claude Code 启动目录是外部链接，已停止操作。": Record<string, never>;
  "Claude Code 回滚未完成，恢复文件保留在原生程序目录旁。": Record<string, never>;
  "Claude Code 安装任务失败，请检查终端环境和安装目录权限。": Record<string, never>;
  "Claude Code 安装任务被中断。": Record<string, never>;
  "Claude Code 安装任务超时，操作可能已部分完成，请重试。": Record<string, never>;
  "Claude Code 安装命令执行失败。": Record<string, never>;
  "Claude Code 安装状态回报不完整，请检查终端环境。": Record<string, never>;
  "Claude Code 官方安装器下载失败，请检查网络后重试。": Record<string, never>;
  "Claude Code 官方安装器内容无效，已停止操作。": Record<string, never>;
  "Claude Code 已重装，但旧程序回收失败。": Record<string, never>;
  "Claude Code 操作失败，已恢复原程序。": Record<string, never>;
  "Claude Code 重装后的版本核验失败。": Record<string, never>;
  "Claude 文件残留": Record<string, never>;
  "Claude 服务连通性": Record<string, never>;
  "Claude 清理": Record<string, never>;
  "Claude 进程已结束。": Record<string, never>;
  "Claude 重新启动，已停止余下清理。": Record<string, never>;
  "Claude-Local": Record<string, never>;
  "Claude-Local Browser · 环境核验": Record<string, never>;
  "Claude-Local Browser.app": Record<string, never>;
  "Claude-Local Browser未随宿主启动：{v0}": { v0: I18nParamValue };
  "Claude-Local · 本地清理与环境工具箱": Record<string, never>;
  "Claude-Local 是独立维护的本地工具，用于管理本人的 Claude 身份、浏览器资料与离线额度。": Record<string, never>;
  "Code 会话任务": Record<string, never>;
  "Code 会话图片": Record<string, never>;
  "Code 会话扩展": Record<string, never>;
  "Code 会话环境": Record<string, never>;
  "Code 会话索引": Record<string, never>;
  "Code 会话计划": Record<string, never>;
  "Code 会话附件": Record<string, never>;
  "Code 历史配置备份": Record<string, never>;
  "Code 反馈归档": Record<string, never>;
  "Code 反馈草稿": Record<string, never>;
  "Code 文件历史": Record<string, never>;
  "Code 文件登录凭据": Record<string, never>;
  "Code 系统缓存": Record<string, never>;
  "Code 终端快照": Record<string, never>;
  "Code 缓存": Record<string, never>;
  "Code 自动配置备份": Record<string, never>;
  "Code 调试日志": Record<string, never>;
  "Code 输入历史": Record<string, never>;
  "Code 配置互斥锁": Record<string, never>;
  "Code 项目会话": Record<string, never>;
  "Desktop HTTP 登录存储": Record<string, never>;
  "Desktop WebKit 存储": Record<string, never>;
  "Desktop 会话与登录存储": Record<string, never>;
  "Desktop 图形缓存": Record<string, never>;
  "Desktop 崩溃报告": Record<string, never>;
  "Desktop 崩溃缓存": Record<string, never>;
  "Desktop 日志": Record<string, never>;
  "Desktop 系统缓存": Record<string, never>;
  "Desktop 编译缓存": Record<string, never>;
  "Desktop 页面缓存": Record<string, never>;
  "Homebrew 卸载失败，请检查安装目录权限。": Record<string, never>;
  "Homebrew 重装失败，请检查网络和安装目录权限。": Record<string, never>;
  "IDC 机房 ({v0})": { v0: I18nParamValue };
  "IDC 机房（高风控）": Record<string, never>;
  "ISP 原生特征 ({v0})": { v0: I18nParamValue };
  "LaunchServices 拒绝打开 Claude-Local Browser。": Record<string, never>;
  "MCP 配置": Record<string, never>;
  "PDF 查看器未启用": Record<string, never>;
  "Preferences 字段格式错误，未修改原文件。": Record<string, never>;
  "Preferences 损坏，未覆盖原文件。": Record<string, never>;
  "Preferences 格式错误。": Record<string, never>;
  "Skills 与命令": Record<string, never>;
  "UA-CH 平台非桌面或与 navigator.platform 不一致": Record<string, never>;
  "UA-CH 报告移动端": Record<string, never>;
  "UTC+00:00 (Intl 与时钟一致)": Record<string, never>;
  "WebGL 不可用": Record<string, never>;
  "WebGL 可读取且非已知软件渲染": Record<string, never>;
  "WebRTC offer 创建失败，结果未知": Record<string, never>;
  "WebRTC 协商在 5000ms 内未完成，结果未知": Record<string, never>;
  "WebRTC 探针初始化失败，结果未知": Record<string, never>;
  "WebRTC 接口不可用，未测量": Record<string, never>;
  "WebRTC 接口构造失败，结果未知": Record<string, never>;
  "WebRTC 本地候选": Record<string, never>;
  "WebRTC 本地候选观察": Record<string, never>;
  "WebRTC 本地描述设置失败，结果未知": Record<string, never>;
  "Windows 凭据管理器不支持自动删除。": Record<string, never>;
  "Windows 凭据管理器不自动读取；文件登录记录可在清理预览中选择。": Record<string, never>;
  "Windows 区域格式修改未通过核验。": Record<string, never>;
  "Windows 定位权限已成功禁用并核验。": Record<string, never>;
  "Windows 未允许修改时区；请在系统设置中完成授权后重试。": Record<string, never>;
  "Windows 语言设置无法执行。": Record<string, never>;
  "Windows 语言设置未完成；请检查系统设置中的语言包和权限。": Record<string, never>;
  "availWidth/availHeight 超出屏幕尺寸": Record<string, never>;
  "browser.checksGroupTitle": Record<string, never>;
  "browser.cliIdentityUnavailable": Record<string, never>;
  "browser.currentBrowserIdentity": { name: I18nParamValue };
  "browser.currentCliIdentity": { name: I18nParamValue };
  "browser.currentWarmingIdentity": { name: I18nParamValue };
  "browser.dataGroupTitle": Record<string, never>;
  "browser.enterClaudeAi": Record<string, never>;
  "browser.environmentTitle": Record<string, never>;
  "browser.error.proxyMigrationConfirmRequired": Record<string, never>;
  "browser.error.proxyRequiredOnRestrictedHost": Record<string, never>;
  "browser.error.unsupportedExitCountry": Record<string, never>;
  "browser.identityUnknown": Record<string, never>;
  "browser.killSwitch.affectedSlots": { count: I18nParamValue; slots: I18nParamValue };
  "browser.killSwitch.bannerTitle": Record<string, never>;
  "browser.killSwitch.dismiss": Record<string, never>;
  "browser.killSwitch.reasonCountryDrift": { expected: I18nParamValue; observed: I18nParamValue };
  "browser.killSwitch.reasonGeneric": Record<string, never>;
  "browser.killSwitch.reasonTunDropped": Record<string, never>;
  "browser.killSwitch.toggleLabel": Record<string, never>;
  "browser.killSwitchActive": Record<string, never>;
  "browser.killSwitchPaused": Record<string, never>;
  "browser.migration.confirmBtn": Record<string, never>;
  "browser.migration.confirmCheckbox": Record<string, never>;
  "browser.migration.desc": Record<string, never>;
  "browser.migration.nextLabel": Record<string, never>;
  "browser.migration.prevLabel": Record<string, never>;
  "browser.migration.reason.cross_country": Record<string, never>;
  "browser.migration.reason.probe_unreachable": Record<string, never>;
  "browser.migration.title": Record<string, never>;
  "browser.observationTitle": { name: I18nParamValue };
  "browser.openAccountClaudeAi": Record<string, never>;
  "browser.openAccountUsage": Record<string, never>;
  "browser.openAllAccountUsage": Record<string, never>;
  "browser.openedAllAccountUsage": { count: I18nParamValue };
  "browser.openingUsageProgress": { current: I18nParamValue; total: I18nParamValue };
  "browser.resetScopePill": Record<string, never>;
  "browser.returnToCli": Record<string, never>;
  "browser.returnToCliConfirm": Record<string, never>;
  "browser.returnToCliConfirmTitle": Record<string, never>;
  "browser.returnToCliDone": Record<string, never>;
  "browser.returnToCliShort": Record<string, never>;
  "browser.runtimeClosed": Record<string, never>;
  "browser.runtimeRunning": Record<string, never>;
  "browser.runtimeUnknown": Record<string, never>;
  "browser.telemetryCliLabel": Record<string, never>;
  "browser.telemetryProfileLabel": Record<string, never>;
  "browser.telemetryRouteLabel": Record<string, never>;
  "browser.telemetryScopeLabel": Record<string, never>;
  "browser.verificationScope": Record<string, never>;
  "browserSafety.cliProxyMismatch": { browserProxy: I18nParamValue; cliProxy: I18nParamValue };
  "browserSafety.closeBeforeClean": Record<string, never>;
  "browserSafety.hostResolverBannerNote": Record<string, never>;
  "browserSafety.isolatedProfile": Record<string, never>;
  "browserSafety.nativeGraphicsMultiBoundHint": { count: I18nParamValue };
  "browserSafety.nativeGraphicsOffHint": Record<string, never>;
  "browserSafety.nativeGraphicsOnHint": Record<string, never>;
  "browserSafety.nativeGraphicsSpoofWarning": Record<string, never>;
  "browserSafety.proxyManaged": Record<string, never>;
  "browserSafety.reportRetained": { v0: I18nParamValue };
  "browserSafety.reportStale": { v0: I18nParamValue };
  "browserSafety.restoreNativeGraphics": Record<string, never>;
  "browserSafety.seedHint": Record<string, never>;
  "browserSafety.settingsTitle": Record<string, never>;
  "browserSafety.staleResult": { v0: I18nParamValue };
  "browserSafety.staleSummary": Record<string, never>;
  "browserSafety.status_empty": Record<string, never>;
  "browserSafety.status_mismatch": Record<string, never>;
  "browserSafety.status_unknown": Record<string, never>;
  "browserSafety.status_unlinked": Record<string, never>;
  "browserSafety.syncCliProxy": Record<string, never>;
  "browserSafety.syncProxyToRelay": Record<string, never>;
  "browserSafety.syncProxyToRelayFailed": Record<string, never>;
  "browserSafety.syncProxyToRelayOk": Record<string, never>;
  "browserVerify.classificationError.http_error": Record<string, never>;
  "browserVerify.classificationError.invalid_response": Record<string, never>;
  "browserVerify.classificationError.ip_mismatch": Record<string, never>;
  "browserVerify.classificationError.network_error": Record<string, never>;
  "browserVerify.classificationError.rate_limited": Record<string, never>;
  "browserVerify.classificationError.response_too_large": Record<string, never>;
  "browserVerify.classificationError.timeout": Record<string, never>;
  "browserVerify.classificationSource": Record<string, never>;
  "browserVerify.crossContext.blockingBadge": Record<string, never>;
  "browserVerify.crossContext.blockingDesc": Record<string, never>;
  "browserVerify.crossContext.blockingTitle": Record<string, never>;
  "browserVerify.crossContext.ctxSameOriginIframe": Record<string, never>;
  "browserVerify.crossContext.ctxSandboxIframe": Record<string, never>;
  "browserVerify.crossContext.ctxServiceWorker": Record<string, never>;
  "browserVerify.crossContext.ctxSharedWorker": Record<string, never>;
  "browserVerify.crossContext.ctxWindow": Record<string, never>;
  "browserVerify.crossContext.ctxWorker": Record<string, never>;
  "browserVerify.crossContext.metricAntiTamper": Record<string, never>;
  "browserVerify.crossContext.metricCores": Record<string, never>;
  "browserVerify.crossContext.metricDeviceMemory": Record<string, never>;
  "browserVerify.crossContext.metricIntl": Record<string, never>;
  "browserVerify.crossContext.metricLanguages": Record<string, never>;
  "browserVerify.crossContext.metricOffscreenWebgl": Record<string, never>;
  "browserVerify.crossContext.metricPlatform": Record<string, never>;
  "browserVerify.crossContext.metricScreenOrientation": Record<string, never>;
  "browserVerify.crossContext.metricUaData": Record<string, never>;
  "browserVerify.crossContext.mismatchLine": { actual: I18nParamValue; context: I18nParamValue; expected: I18nParamValue; metric: I18nParamValue };
  "browserVerify.crossContext.orientationGeometryMismatch": { orientation: I18nParamValue; size: I18nParamValue };
  "browserVerify.crossContext.panelFailedSummary": { mismatches: I18nParamValue };
  "browserVerify.crossContext.panelSummary": { matched: I18nParamValue; unsupported: I18nParamValue };
  "browserVerify.crossContext.panelTitle": Record<string, never>;
  "browserVerify.crossContext.scopeAll": Record<string, never>;
  "browserVerify.crossContext.scopeSecure": Record<string, never>;
  "browserVerify.crossContext.scopeWindowIframe": Record<string, never>;
  "browserVerify.crossContext.statusMatched": Record<string, never>;
  "browserVerify.crossContext.statusMismatch": Record<string, never>;
  "browserVerify.crossContext.statusNotApplicable": Record<string, never>;
  "browserVerify.crossContext.statusPending": Record<string, never>;
  "browserVerify.crossContext.statusUnsupported": Record<string, never>;
  "browserVerify.crossContext.tamperDetected": { context: I18nParamValue; detail: I18nParamValue };
  "browserVerify.ipAttribute": Record<string, never>;
  "browserVerify.ipquerySource": Record<string, never>;
  "browserVerify.ispAndAsn": Record<string, never>;
  "browserVerify.ispHosting": Record<string, never>;
  "browserVerify.ispResidential": Record<string, never>;
  "browserVerify.multiSourcePurity": Record<string, never>;
  "browserVerify.probeElapsed": { seconds: I18nParamValue };
  "browserVerify.purityBroadcast": Record<string, never>;
  "browserVerify.purityDirtySubnet": Record<string, never>;
  "browserVerify.purityNonResidential": Record<string, never>;
  "browserVerify.purityRirMismatch": Record<string, never>;
  "browserVerify.puritySingleSourceUnverified": Record<string, never>;
  "browserVerify.subnetProxyLabel": Record<string, never>;
  "cli.available": Record<string, never>;
  "cli.check": Record<string, never>;
  "cli.checking": Record<string, never>;
  "cli.copiedInstall": Record<string, never>;
  "cli.copiedPath": Record<string, never>;
  "cli.copyFailed": Record<string, never>;
  "cli.copyInstall": Record<string, never>;
  "cli.copyPath": Record<string, never>;
  "cli.current": Record<string, never>;
  "cli.error.checkFailed": Record<string, never>;
  "cli.error.currentVersion": Record<string, never>;
  "cli.error.latestVersion": Record<string, never>;
  "cli.error.multipleInstalls": Record<string, never>;
  "cli.error.notInstalled": Record<string, never>;
  "cli.error.running": Record<string, never>;
  "cli.error.unsupported": Record<string, never>;
  "cli.error.updateFailed": Record<string, never>;
  "cli.error.verifyFailed": Record<string, never>;
  "cli.installCommand": Record<string, never>;
  "cli.installGuide": Record<string, never>;
  "cli.officialWindows": Record<string, never>;
  "cli.progress.noUpdate": Record<string, never>;
  "cli.progress.updating": Record<string, never>;
  "cli.progress.verifying": Record<string, never>;
  "cli.recheck": Record<string, never>;
  "cli.retryRead": Record<string, never>;
  "cli.running": Record<string, never>;
  "cli.statusUnavailable": Record<string, never>;
  "cli.update": Record<string, never>;
  "cli.updated": Record<string, never>;
  "cli.updating": Record<string, never>;
  "cli.versions": { current: I18nParamValue; latest: I18nParamValue };
  "commandPalette.currentPage": Record<string, never>;
  "commandPalette.description": Record<string, never>;
  "commandPalette.empty": Record<string, never>;
  "commandPalette.goTo": Record<string, never>;
  "commandPalette.groupActions": Record<string, never>;
  "commandPalette.groupIdentities": Record<string, never>;
  "commandPalette.groupPages": Record<string, never>;
  "commandPalette.identitiesUnavailable": Record<string, never>;
  "commandPalette.keyboardHint": Record<string, never>;
  "commandPalette.open": Record<string, never>;
  "commandPalette.openSmartRelay": Record<string, never>;
  "commandPalette.readingIdentities": Record<string, never>;
  "commandPalette.refresh": Record<string, never>;
  "commandPalette.refreshCurrent": Record<string, never>;
  "commandPalette.results": Record<string, never>;
  "commandPalette.reviewIdentity": Record<string, never>;
  "commandPalette.search": Record<string, never>;
  "commandPalette.title": Record<string, never>;
  "commandPalette.unnamedIdentity": Record<string, never>;
  "computer.autoUnknown": Record<string, never>;
  "computer.automatic": Record<string, never>;
  "computer.current": Record<string, never>;
  "computer.locationHint": Record<string, never>;
  "computer.manual": Record<string, never>;
  "computer.timezoneAuthNote": Record<string, never>;
  "devicePixelRatio 无效": Record<string, never>;
  "env 必须是 JSON 对象，拒绝修改。": Record<string, never>;
  "help.bgShellSwitchLine1": Record<string, never>;
  "help.bgShellSwitchLine2": Record<string, never>;
  "help.bgShellSwitchLine3": Record<string, never>;
  "help.bgShellSwitchTitle": Record<string, never>;
  "help.identityRelayNote": Record<string, never>;
  "help.relayLine1": Record<string, never>;
  "help.relayLine2": Record<string, never>;
  "help.relayLine3": Record<string, never>;
  "help.relayTitle": Record<string, never>;
  "help.riskLine1": Record<string, never>;
  "help.riskLine2": Record<string, never>;
  "help.riskLine3": Record<string, never>;
  "help.usageLine1": Record<string, never>;
  "help.usageLine2": Record<string, never>;
  "identities.adoptHistoryDisabledHint": Record<string, never>;
  "identities.ban.activeBannedDesc": Record<string, never>;
  "identities.ban.activeBannedTitle": Record<string, never>;
  "identities.ban.appealBrowserBtn": Record<string, never>;
  "identities.ban.appealProfileReady": Record<string, never>;
  "identities.ban.badge": Record<string, never>;
  "identities.ban.clearNoteBtn": Record<string, never>;
  "identities.ban.cliSwitchBlocked": Record<string, never>;
  "identities.ban.confirmMoveBtn": Record<string, never>;
  "identities.ban.deletePermanentNote": Record<string, never>;
  "identities.ban.deletePermanentlyMenu": Record<string, never>;
  "identities.ban.detailsCallout": Record<string, never>;
  "identities.ban.dialogExplain": Record<string, never>;
  "identities.ban.dialogTitle": Record<string, never>;
  "identities.ban.editDialogDesc": Record<string, never>;
  "identities.ban.editDialogTitle": Record<string, never>;
  "identities.ban.editNoteMenu": Record<string, never>;
  "identities.ban.moveAction": Record<string, never>;
  "identities.ban.moveShortBtn": Record<string, never>;
  "identities.ban.movedFeedback": { name: I18nParamValue };
  "identities.ban.noNote": Record<string, never>;
  "identities.ban.noteLabel": Record<string, never>;
  "identities.ban.notePlaceholder": Record<string, never>;
  "identities.ban.noteSavedFeedback": { name: I18nParamValue };
  "identities.ban.openAppealBrowserMenu": Record<string, never>;
  "identities.ban.presetAppealing": Record<string, never>;
  "identities.ban.presetAuthRevoked": Record<string, never>;
  "identities.ban.presetRegionPolicy": Record<string, never>;
  "identities.ban.proxyDefault": Record<string, never>;
  "identities.ban.proxyLabel": Record<string, never>;
  "identities.ban.proxyMasked": Record<string, never>;
  "identities.ban.quotaDetailsMenu": Record<string, never>;
  "identities.ban.reasonAuth": Record<string, never>;
  "identities.ban.reasonManual": Record<string, never>;
  "identities.ban.restoreMenu": Record<string, never>;
  "identities.ban.restoreShortBtn": Record<string, never>;
  "identities.ban.restoredFeedback": { name: I18nParamValue };
  "identities.ban.saveNoteBtn": Record<string, never>;
  "identities.ban.sectionSubtitle": Record<string, never>;
  "identities.ban.sectionTitle": { count: I18nParamValue };
  "identities.bgDaemonContinuityDesc": { cmd: I18nParamValue };
  "identities.bgDaemonContinuityTitle": Record<string, never>;
  "identities.bgDaemonSessionsLabel": Record<string, never>;
  "identities.childShellsWarnDesc": Record<string, never>;
  "identities.childShellsWarnTitle": { shells: I18nParamValue };
  "identities.confirmParkDaemonAndSwitch": Record<string, never>;
  "identities.copiedResumeCmd": { cmd: I18nParamValue };
  "identities.copyHandoffSpec": Record<string, never>;
  "identities.copyResumeCmdBtn": { cmd: I18nParamValue };
  "identities.filter.all": Record<string, never>;
  "identities.filter.expiring": Record<string, never>;
  "identities.filter.live": Record<string, never>;
  "identities.filter.ready": Record<string, never>;
  "identities.filter.resetCards": Record<string, never>;
  "identities.filterEmpty": Record<string, never>;
  "identities.gridWrapHint": Record<string, never>;
  "identities.gridWrapToggle": Record<string, never>;
  "identities.handoffSpec.authOk": Record<string, never>;
  "identities.handoffSpec.authPending": Record<string, never>;
  "identities.handoffSpec.browserBinding": { binding: I18nParamValue };
  "identities.handoffSpec.browserProxy": Record<string, never>;
  "identities.handoffSpec.browserRegion": Record<string, never>;
  "identities.handoffSpec.cliProxy": { proxy: I18nParamValue };
  "identities.handoffSpec.cliProxyFollow": Record<string, never>;
  "identities.handoffSpec.fingerprint": { fp: I18nParamValue };
  "identities.handoffSpec.fingerprintUnverified": Record<string, never>;
  "identities.handoffSpec.identity": { email: I18nParamValue; name: I18nParamValue };
  "identities.handoffSpec.plan": { auth: I18nParamValue; plan: I18nParamValue };
  "identities.handoffSpec.rule1": Record<string, never>;
  "identities.handoffSpec.rule2": Record<string, never>;
  "identities.handoffSpec.rule3": Record<string, never>;
  "identities.handoffSpec.rulesHeader": Record<string, never>;
  "identities.handoffSpec.title": Record<string, never>;
  "identities.handoffSpecCopied": Record<string, never>;
  "identities.handoffSpecCopyFailed": Record<string, never>;
  "identities.liveCliSafeRelayBtn": Record<string, never>;
  "identities.liveCliSafeRelayDesc": Record<string, never>;
  "identities.liveCliSafeRelayTitle": Record<string, never>;
  "identities.sessionBackgroundTag": Record<string, never>;
  "identities.smartRelay.maxSameExitConcurrency": Record<string, never>;
  "identities.smartRelay.maxSameExitConcurrencyDesc": Record<string, never>;
  "identities.switchBestLiveCliSuffix": Record<string, never>;
  "identities.switchBestTooltip": { name: I18nParamValue; rem: I18nParamValue };
  "identities.switchBgDaemonDesc": Record<string, never>;
  "identities.unsavedPoolHint": Record<string, never>;
  "identities.unsavedSaveNow": Record<string, never>;
  "identities.warming.mismatchBody": { current: I18nParamValue; registered: I18nParamValue };
  "identities.warming.mismatchHint": Record<string, never>;
  "identities.warming.mismatchOpenAnyway": Record<string, never>;
  "identities.warming.mismatchTitle": Record<string, never>;
  "identities.warming.mismatchUpdateAndOpen": Record<string, never>;
  "identities.warming.regionDriftShort": { country: I18nParamValue };
  "identities.warming.regionDriftTitle": { current: I18nParamValue; registered: I18nParamValue };
  "identities.warming.registeredCountry": Record<string, never>;
  "identities.warming.registeredTimezone": Record<string, never>;
  "identities.warming.sop.disclaimer": Record<string, never>;
  "identities.warming.sop.kycEarly": Record<string, never>;
  "identities.warming.sop.kycPassed": Record<string, never>;
  "identities.warming.sop.proReady": Record<string, never>;
  "identities.warming.sop.title": Record<string, never>;
  "identities.warming.sop.unregistered": Record<string, never>;
  "identities.warming.sop.warmingFree": Record<string, never>;
  "identity.count": { v0: I18nParamValue };
  "identityCard.accessUntil": Record<string, never>;
  "identityCard.accountName": Record<string, never>;
  "identityCard.browserDatePreservedHint": { date: I18nParamValue };
  "identityCard.browserResetsPreservedHint": { count: I18nParamValue };
  "identityCard.cardPreviewLabel": Record<string, never>;
  "identityCard.clearManualExpiry": Record<string, never>;
  "identityCard.dragReorderHint": Record<string, never>;
  "identityCard.editExpiryShort": Record<string, never>;
  "identityCard.emailUnavailable": Record<string, never>;
  "identityCard.emptyStep1Desc": Record<string, never>;
  "identityCard.emptyStep1Title": Record<string, never>;
  "identityCard.emptyStep2Desc": Record<string, never>;
  "identityCard.emptyStep2Title": Record<string, never>;
  "identityCard.expiryDateLabel": Record<string, never>;
  "identityCard.expiryDialogDesc": Record<string, never>;
  "identityCard.expiryDialogTitle": { name: I18nParamValue };
  "identityCard.expiryExpiredTooltip": { expiry: I18nParamValue };
  "identityCard.expirySoonTooltip": { expiry: I18nParamValue };
  "identityCard.expiryTooltip": { expiry: I18nParamValue };
  "identityCard.expiryTooltipWithRecharge": { expiry: I18nParamValue; recharge: I18nParamValue };
  "identityCard.foregroundAutoRefresh": Record<string, never>;
  "identityCard.foregroundAutoRefreshHint": Record<string, never>;
  "identityCard.invalidManualResets": Record<string, never>;
  "identityCard.invalidSubscriptionDate": Record<string, never>;
  "identityCard.localQuotaGuide": Record<string, never>;
  "identityCard.localQuotaSync": Record<string, never>;
  "identityCard.localQuotaSynced": Record<string, never>;
  "identityCard.manualBadge": Record<string, never>;
  "identityCard.manualResetsAuto": Record<string, never>;
  "identityCard.manualResetsCalibrationTitle": Record<string, never>;
  "identityCard.manualResetsClearDate": Record<string, never>;
  "identityCard.manualResetsCount": { count: I18nParamValue };
  "identityCard.manualResetsCustomPlaceholder": Record<string, never>;
  "identityCard.manualResetsEnded": Record<string, never>;
  "identityCard.manualResetsExpiryLabel": Record<string, never>;
  "identityCard.manualResetsHint": Record<string, never>;
  "identityCard.manualResetsRemaining": Record<string, never>;
  "identityCard.moreActions": Record<string, never>;
  "identityCard.nextRenewal": Record<string, never>;
  "identityCard.noSubscriptionOrResetData": Record<string, never>;
  "identityCard.notProvided": Record<string, never>;
  "identityCard.onlineQuery": Record<string, never>;
  "identityCard.onlineQueryDescription": Record<string, never>;
  "identityCard.planAutoDetect": Record<string, never>;
  "identityCard.planCalibrationHint": Record<string, never>;
  "identityCard.planCalibrationTitle": Record<string, never>;
  "identityCard.planManualActive": { plan: I18nParamValue };
  "identityCard.queryOnlineNow": Record<string, never>;
  "identityCard.quotaMoreActions": Record<string, never>;
  "identityCard.quotaUnknown": Record<string, never>;
  "identityCard.reauthRequired": Record<string, never>;
  "identityCard.rechargeDateLabel": Record<string, never>;
  "identityCard.rechargedNote": { date: I18nParamValue };
  "identityCard.rechargedToday": Record<string, never>;
  "identityCard.remaining": Record<string, never>;
  "identityCard.renameHint": Record<string, never>;
  "identityCard.renewalTooltip": { expiry: I18nParamValue };
  "identityCard.reset": Record<string, never>;
  "identityCard.resetCardOrder": Record<string, never>;
  "identityCard.resetInferred": Record<string, never>;
  "identityCard.resetInferredElapsed": { clock: I18nParamValue; elapsed: I18nParamValue };
  "identityCard.resetInferredRemaining": Record<string, never>;
  "identityCard.resetInferredUsed": Record<string, never>;
  "identityCard.resetUnavailable": Record<string, never>;
  "identityCard.setSubscriptionExpiry": Record<string, never>;
  "identityCard.statusActive": Record<string, never>;
  "identityCard.statusCliRunning": Record<string, never>;
  "identityCard.statusCliRunningCount": { v0: I18nParamValue };
  "identityCard.statusDesktopRunning": Record<string, never>;
  "identityCard.syncCompleted": Record<string, never>;
  "identityCard.syncInitiated": Record<string, never>;
  "identityCard.syncSubscription": Record<string, never>;
  "identityCard.unknown": Record<string, never>;
  "identityCard.unlimited": Record<string, never>;
  "identityCard.used": Record<string, never>;
  "identityCard.windowExpired": Record<string, never>;
  "identityDiagnostic.copied": Record<string, never>;
  "identityDiagnostic.copy": Record<string, never>;
  "identityDiagnostic.failed": Record<string, never>;
  "identityReview.missing": Record<string, never>;
  "identitySafety.browserCacheHint": Record<string, never>;
  "identitySafety.browserSignIn": Record<string, never>;
  "identitySafety.cacheHint": Record<string, never>;
  "identitySafety.cliAuthorization": Record<string, never>;
  "identitySafety.cliStep": Record<string, never>;
  "identitySafety.dataBoundary": Record<string, never>;
  "identitySafety.deleteSessions": Record<string, never>;
  "identitySafety.emptyGuide": Record<string, never>;
  "identitySafety.environmentFirst": Record<string, never>;
  "identitySafety.environmentTitle": Record<string, never>;
  "identitySafety.originalUnavailable": Record<string, never>;
  "identitySafety.policyDetails": Record<string, never>;
  "identitySafety.productScope": Record<string, never>;
  "identitySafety.quickHelp": Record<string, never>;
  "identitySafety.recoveryHint": Record<string, never>;
  "identitySafety.restoreIdentity": Record<string, never>;
  "identitySafety.switchIdleHint": Record<string, never>;
  "identitySafety.troubleshootHelp": Record<string, never>;
  "identitySearch.age.days": { v0: I18nParamValue };
  "identitySearch.age.hours": { v0: I18nParamValue };
  "identitySearch.age.minutes": { v0: I18nParamValue };
  "language 与 languages[0] 不一致": Record<string, never>;
  "localEdition.brand": Record<string, never>;
  "localEdition.info": Record<string, never>;
  "localEdition.subtitle": Record<string, never>;
  "localEdition.version": { version: I18nParamValue };
  "logs.allAccounts": Record<string, never>;
  "logs.allEfforts": Record<string, never>;
  "logs.allModels": Record<string, never>;
  "logs.clearSearch": Record<string, never>;
  "logs.clearSessionFilter": Record<string, never>;
  "logs.colCache": Record<string, never>;
  "logs.colCost": Record<string, never>;
  "logs.colDuration": Record<string, never>;
  "logs.colModel": Record<string, never>;
  "logs.colTokens": Record<string, never>;
  "logs.colTps": Record<string, never>;
  "logs.copied": Record<string, never>;
  "logs.copyHash": Record<string, never>;
  "logs.copyJson": Record<string, never>;
  "logs.copyTsv": Record<string, never>;
  "logs.detailAccountEmail": Record<string, never>;
  "logs.detailEffortSpeed": Record<string, never>;
  "logs.detailEndTime": Record<string, never>;
  "logs.detailRequestHash": Record<string, never>;
  "logs.detailSessionHash": Record<string, never>;
  "logs.detailSource": Record<string, never>;
  "logs.detailStartTime": Record<string, never>;
  "logs.detailStopReason": Record<string, never>;
  "logs.detailTitle": Record<string, never>;
  "logs.detailToolsThroughput": Record<string, never>;
  "logs.downloadTsv": Record<string, never>;
  "logs.effortFilter": Record<string, never>;
  "logs.effortNone": Record<string, never>;
  "logs.empty": Record<string, never>;
  "logs.filterThisSession": Record<string, never>;
  "logs.firstPage": Record<string, never>;
  "logs.jsonCopied": Record<string, never>;
  "logs.jumpConfirm": Record<string, never>;
  "logs.jumpPageLabel": Record<string, never>;
  "logs.jumpToPage": Record<string, never>;
  "logs.kpiAvgCost": { cost: I18nParamValue };
  "logs.kpiAvgLatency": Record<string, never>;
  "logs.kpiAvgTokens": { tokens: I18nParamValue };
  "logs.kpiAvgTps": Record<string, never>;
  "logs.kpiCacheSaved": { cost: I18nParamValue };
  "logs.kpiCost": Record<string, never>;
  "logs.kpiPeakTps": Record<string, never>;
  "logs.kpiRequests": Record<string, never>;
  "logs.kpiTimedCount": { count: I18nParamValue };
  "logs.kpiTotalTokens": Record<string, never>;
  "logs.lastPage": Record<string, never>;
  "logs.legacyTimingBadge": Record<string, never>;
  "logs.legacyTimingHint": Record<string, never>;
  "logs.methodAttribution": Record<string, never>;
  "logs.methodCost": Record<string, never>;
  "logs.methodPrivacy": Record<string, never>;
  "logs.methodTiming": Record<string, never>;
  "logs.methodTitle": Record<string, never>;
  "logs.methodTps": Record<string, never>;
  "logs.modelFilter": Record<string, never>;
  "logs.pageInfo": { count: I18nParamValue; page: I18nParamValue; pages: I18nParamValue };
  "logs.perPage": Record<string, never>;
  "logs.rangeInfo": { count: I18nParamValue; from: I18nParamValue; to: I18nParamValue };
  "logs.readFailed": Record<string, never>;
  "logs.searchPlaceholder": Record<string, never>;
  "logs.sessionFilterActive": { hash: I18nParamValue };
  "logs.sortNewest": Record<string, never>;
  "logs.sortOldest": Record<string, never>;
  "logs.sourceAll": Record<string, never>;
  "logs.sourceFilter": Record<string, never>;
  "logs.sourceMain": Record<string, never>;
  "logs.sourceSlot": Record<string, never>;
  "logs.sourceSlotShort": Record<string, never>;
  "logs.sourceSubagent": Record<string, never>;
  "logs.sourceSubagentShort": Record<string, never>;
  "logs.stopReason.end_turn": Record<string, never>;
  "logs.stopReason.max_tokens": Record<string, never>;
  "logs.stopReason.model_context_window_exceeded": Record<string, never>;
  "logs.stopReason.pause_turn": Record<string, never>;
  "logs.stopReason.refusal": Record<string, never>;
  "logs.stopReason.stop_sequence": Record<string, never>;
  "logs.stopReason.tool_use": Record<string, never>;
  "logs.tableLabel": Record<string, never>;
  "logs.title": Record<string, never>;
  "logs.toolsBadge": { count: I18nParamValue };
  "logs.tsvCopied": Record<string, never>;
  "logs.tsvDownloaded": Record<string, never>;
  "logs.tzBeijing": Record<string, never>;
  "logs.tzFilter": Record<string, never>;
  "logs.tzHint": Record<string, never>;
  "logs.tzSystem": { tz: I18nParamValue };
  "logs.tzUsEast": Record<string, never>;
  "logs.tzUtc": Record<string, never>;
  "logs.unattributed": Record<string, never>;
  "logs.unattributedChip": { count: I18nParamValue };
  "logs.unattributedNote": Record<string, never>;
  "logs.unattributedOption": { count: I18nParamValue };
  "macOS {v0} / {v1} 核": { v0: I18nParamValue; v1: I18nParamValue };
  "macOS 钥匙串 / {v0}": { v0: I18nParamValue };
  "monitor.accountUsageUnavailable": Record<string, never>;
  "monitor.autoHideOff": Record<string, never>;
  "monitor.autoHideOn": Record<string, never>;
  "monitor.awaitingResetShort": { count: I18nParamValue };
  "monitor.cacheHit": Record<string, never>;
  "monitor.cacheHitTitle": Record<string, never>;
  "monitor.cacheReadShort": Record<string, never>;
  "monitor.cacheWriteShort": Record<string, never>;
  "monitor.clickThroughOff": Record<string, never>;
  "monitor.clickThroughOn": Record<string, never>;
  "monitor.closeWindow": Record<string, never>;
  "monitor.collapseToEdge": Record<string, never>;
  "monitor.compactMode": Record<string, never>;
  "monitor.compactNextRelay": { name: I18nParamValue };
  "monitor.expandEdge": Record<string, never>;
  "monitor.expandedMode": Record<string, never>;
  "monitor.inputShort": Record<string, never>;
  "monitor.latestModel": Record<string, never>;
  "monitor.localUsageScope": Record<string, never>;
  "monitor.lockPosition": Record<string, never>;
  "monitor.nextRelay": Record<string, never>;
  "monitor.noActiveAccount": Record<string, never>;
  "monitor.noModel": Record<string, never>;
  "monitor.opacityLabel": Record<string, never>;
  "monitor.outputShort": Record<string, never>;
  "monitor.paceTickTooltip": { elapsed: I18nParamValue; projected: I18nParamValue; used: I18nParamValue };
  "monitor.paceTickTooltipNoProj": { elapsed: I18nParamValue; used: I18nParamValue };
  "monitor.pinTop": Record<string, never>;
  "monitor.refreshNow": Record<string, never>;
  "monitor.responses5h": Record<string, never>;
  "monitor.routeProtected": Record<string, never>;
  "monitor.routeProtectedHint": Record<string, never>;
  "monitor.statusActive": Record<string, never>;
  "monitor.statusIdle": Record<string, never>;
  "monitor.title": Record<string, never>;
  "monitor.toggleButton": Record<string, never>;
  "monitor.toggleButtonGhost": Record<string, never>;
  "monitor.toggleButtonOpen": Record<string, never>;
  "monitor.toggleGhostHint": Record<string, never>;
  "monitor.toggleHint": Record<string, never>;
  "monitor.tokens5h": Record<string, never>;
  "monitor.unlockPosition": Record<string, never>;
  "monitor.unpinTop": Record<string, never>;
  "monitor.velocity": Record<string, never>;
  "navigator.languages 为空": Record<string, never>;
  "network.copyFailed": Record<string, never>;
  "network.copyLink": Record<string, never>;
  "network.copyPrompt": Record<string, never>;
  "network.hop1Detail": Record<string, never>;
  "network.hop1Label": Record<string, never>;
  "network.hop1Value": Record<string, never>;
  "network.hop2Detail": Record<string, never>;
  "network.hop2Label": Record<string, never>;
  "network.hop2Value": Record<string, never>;
  "network.hop3Detail": Record<string, never>;
  "network.hop3Label": Record<string, never>;
  "network.hop3Value": Record<string, never>;
  "network.hop4IdleDetail": Record<string, never>;
  "network.hop4Label": Record<string, never>;
  "network.ikuuuDescription": Record<string, never>;
  "network.kookeeyDescription": Record<string, never>;
  "network.multiPortCommonPort": { ports: I18nParamValue };
  "network.multiPortCopyYaml": Record<string, never>;
  "network.multiPortCountLabel": Record<string, never>;
  "network.multiPortDesc": Record<string, never>;
  "network.multiPortDialogDesc": Record<string, never>;
  "network.multiPortDuplicateGroup": { groups: I18nParamValue };
  "network.multiPortDuplicatePort": { ports: I18nParamValue };
  "network.multiPortGroupLabel": Record<string, never>;
  "network.multiPortGroupTitle": Record<string, never>;
  "network.multiPortImport": Record<string, never>;
  "network.multiPortImportEmpty": Record<string, never>;
  "network.multiPortImportFailed": Record<string, never>;
  "network.multiPortImported": { count: I18nParamValue; total: I18nParamValue };
  "network.multiPortIncludeGroups": Record<string, never>;
  "network.multiPortInvalidPort": Record<string, never>;
  "network.multiPortNoteLabel": Record<string, never>;
  "network.multiPortOpen": Record<string, never>;
  "network.multiPortPortLabel": Record<string, never>;
  "network.multiPortReadonlyNote": Record<string, never>;
  "network.multiPortReplacePlaceholders": Record<string, never>;
  "network.multiPortStartLabel": Record<string, never>;
  "network.multiPortTitle": Record<string, never>;
  "network.multiPortTunFailClosedLabel": Record<string, never>;
  "network.probeGroupTitle": Record<string, never>;
  "network.promptDescription": Record<string, never>;
  "network.role_api": Record<string, never>;
  "network.role_claude_ai": Record<string, never>;
  "network.role_downloads": Record<string, never>;
  "network.role_platform": Record<string, never>;
  "network.setupGroupTitle": Record<string, never>;
  "network.step1Tag": Record<string, never>;
  "network.step2Tag": Record<string, never>;
  "network.step3Tag": Record<string, never>;
  "npm 卸载后仍有 Claude Code 程序，未完成卸载。": Record<string, never>;
  "npm 卸载失败，请检查安装目录权限。": Record<string, never>;
  "npm 返回了无效的全局安装目录。": Record<string, never>;
  "npm 重装失败，请检查网络和安装目录权限。": Record<string, never>;
  "outerWidth/outerHeight 为 0": Record<string, never>;
  "privacy.saveFailed": Record<string, never>;
  "quick.browserHint": Record<string, never>;
  "quick.browserIndependent": Record<string, never>;
  "quick.browserLinked": Record<string, never>;
  "quick.browserMissing": Record<string, never>;
  "quick.browserReady": Record<string, never>;
  "quick.browserRunning": Record<string, never>;
  "quick.checking": Record<string, never>;
  "quick.cliInstalled": Record<string, never>;
  "quick.cliMissing": Record<string, never>;
  "quick.cliRunning": Record<string, never>;
  "quick.failedChecks": { sections: I18nParamValue };
  "quick.identityEmpty": Record<string, never>;
  "quick.identityHint": Record<string, never>;
  "quick.identityPresent": Record<string, never>;
  "quick.networkHint": Record<string, never>;
  "quick.overview": Record<string, never>;
  "quick.partialFailure": Record<string, never>;
  "quick.poolReadyShort": { ready: I18nParamValue; total: I18nParamValue };
  "quick.readFailed": Record<string, never>;
  "quick.recovery": Record<string, never>;
  "quick.refresh": Record<string, never>;
  "quick.riskAction": Record<string, never>;
  "quick.riskHint": Record<string, never>;
  "quick.savedCount": { n: I18nParamValue };
  "quick.settingsHint": Record<string, never>;
  "quick.systemHint": Record<string, never>;
  "quick.troubleshootAction": Record<string, never>;
  "quick.troubleshootCard": Record<string, never>;
  "quick.troubleshootHint": Record<string, never>;
  "quick.unavailable": Record<string, never>;
  "quick.unknown": Record<string, never>;
  "quick.usageHint": Record<string, never>;
  "quota.backupArchive": Record<string, never>;
  "quota.burnEtaHitsBeforeReset": { eta: I18nParamValue; rate: I18nParamValue };
  "quota.burnEtaSafeUntilReset": { projected: I18nParamValue; rate: I18nParamValue };
  "quota.currentAccount": Record<string, never>;
  "quota.dedicatedProxy": Record<string, never>;
  "quota.details": Record<string, never>;
  "quota.fable7dLabel": Record<string, never>;
  "quota.fable7dValue": { remaining: I18nParamValue; used: I18nParamValue };
  "quota.isolatedBrowserActive": Record<string, never>;
  "quota.isolatedBrowserOff": Record<string, never>;
  "quota.isolatedBrowserPending": Record<string, never>;
  "quota.isolationStatus": Record<string, never>;
  "quota.kycStatus.expired": Record<string, never>;
  "quota.kycStatus.issue": Record<string, never>;
  "quota.kycStatus.notRequired": Record<string, never>;
  "quota.kycStatus.pending": Record<string, never>;
  "quota.kycStatus.verified": Record<string, never>;
  "quota.kycStatusLabel": Record<string, never>;
  "quota.localOnly": Record<string, never>;
  "quota.manualResetsExpiringSoon": { countdown: I18nParamValue };
  "quota.manualResetsValidUntil": Record<string, never>;
  "quota.opened": Record<string, never>;
  "quota.paceBaseline": { expected: I18nParamValue };
  "quota.paceChipAhead": { delta: I18nParamValue };
  "quota.paceChipBalanced": Record<string, never>;
  "quota.paceChipSuppressed": Record<string, never>;
  "quota.paceHintShort": Record<string, never>;
  "quota.paceTickLabel": { expected: I18nParamValue };
  "quota.refreshTokenExpired": Record<string, never>;
  "quota.refreshTokenExpiringSoon": { days: I18nParamValue };
  "quota.refreshTokenWarnTitle": Record<string, never>;
  "quota.resetCount": Record<string, never>;
  "quota.resetInferredHint": Record<string, never>;
  "quota.savedAt": Record<string, never>;
  "quota.source": Record<string, never>;
  "quota.sourceShort.estimate": Record<string, never>;
  "quota.sourceShort.inferred": Record<string, never>;
  "quota.sourceShort.server": Record<string, never>;
  "quota.sourceShort.unverified": Record<string, never>;
  "quota.syncSubscription": Record<string, never>;
  "quota.unlimitedHint": Record<string, never>;
  "quota.weeklyPace": Record<string, never>;
  "quota.windowsHeading": Record<string, never>;
  "quotaOnline.accountBrowserOpened": Record<string, never>;
  "quotaOnline.accountMismatch": Record<string, never>;
  "quotaOnline.authRequired": Record<string, never>;
  "quotaOnline.batchCancelled": { completed: I18nParamValue; remaining: I18nParamValue; total: I18nParamValue };
  "quotaOnline.batchClause.auth": { count: I18nParamValue };
  "quotaOnline.batchClause.cached": { count: I18nParamValue };
  "quotaOnline.batchClause.cooldown": { count: I18nParamValue };
  "quotaOnline.batchClause.failed": { count: I18nParamValue };
  "quotaOnline.batchClause.remaining": { count: I18nParamValue };
  "quotaOnline.batchClause.success": { count: I18nParamValue };
  "quotaOnline.batchClauseSep": Record<string, never>;
  "quotaOnline.batchComplete": { clauses: I18nParamValue; completed: I18nParamValue; total: I18nParamValue };
  "quotaOnline.batchDeadlineExceeded": { completed: I18nParamValue; remaining: I18nParamValue; total: I18nParamValue };
  "quotaOnline.batchProgress": { clauses: I18nParamValue; completed: I18nParamValue; total: I18nParamValue };
  "quotaOnline.bridgeIdentityUnavailable": Record<string, never>;
  "quotaOnline.bridgeTicketInvalid": Record<string, never>;
  "quotaOnline.bridgeUnavailable": Record<string, never>;
  "quotaOnline.bridgeVersionMismatch": Record<string, never>;
  "quotaOnline.browserFallback.account_mismatch": Record<string, never>;
  "quotaOnline.browserFallback.bridge_version_mismatch": Record<string, never>;
  "quotaOnline.browserFallback.cancelled": Record<string, never>;
  "quotaOnline.browserFallback.deadline_exceeded": Record<string, never>;
  "quotaOnline.browserFallback.identity_unavailable": Record<string, never>;
  "quotaOnline.browserFallback.invalid_response": Record<string, never>;
  "quotaOnline.browserFallback.no_quota_update": Record<string, never>;
  "quotaOnline.browserFallback.profile_not_running": Record<string, never>;
  "quotaOnline.browserFallback.request_timeout": Record<string, never>;
  "quotaOnline.browserFallback.unavailable": Record<string, never>;
  "quotaOnline.browserFallback.usage_unavailable": Record<string, never>;
  "quotaOnline.browserFallback.web_access_denied": Record<string, never>;
  "quotaOnline.browserFallback.web_auth_required": Record<string, never>;
  "quotaOnline.browserFallbackHint": Record<string, never>;
  "quotaOnline.browserNoQuotaUpdate": Record<string, never>;
  "quotaOnline.browserProfileNotRunning": Record<string, never>;
  "quotaOnline.browserRequestTimeout": Record<string, never>;
  "quotaOnline.browserUsageUnavailable": Record<string, never>;
  "quotaOnline.browserWebAccessDenied": Record<string, never>;
  "quotaOnline.browserWebAuthRequired": Record<string, never>;
  "quotaOnline.busy": Record<string, never>;
  "quotaOnline.cancelBatch": Record<string, never>;
  "quotaOnline.cancelled": Record<string, never>;
  "quotaOnline.cancelling": Record<string, never>;
  "quotaOnline.connection.login": Record<string, never>;
  "quotaOnline.connection.retryHelp": Record<string, never>;
  "quotaOnline.connection.route": Record<string, never>;
  "quotaOnline.connection.routeHelp": Record<string, never>;
  "quotaOnline.connection.waitHelp": Record<string, never>;
  "quotaOnline.connectionQueue": Record<string, never>;
  "quotaOnline.connectionQueueHint": { count: I18nParamValue };
  "quotaOnline.deadlineExceeded": Record<string, never>;
  "quotaOnline.invalidResponse": Record<string, never>;
  "quotaOnline.noValidTargets": Record<string, never>;
  "quotaOnline.openAccountBrowser": Record<string, never>;
  "quotaOnline.openingAccountBrowser": Record<string, never>;
  "quotaOnline.queryStaleUnknown": Record<string, never>;
  "quotaOnline.queryingCount": { completed: I18nParamValue; total: I18nParamValue };
  "quotaOnline.reason.authRequired": Record<string, never>;
  "quotaOnline.reason.rateLimited": Record<string, never>;
  "quotaOnline.reason.routeChanged": Record<string, never>;
  "quotaOnline.reason.unsupportedProxy": Record<string, never>;
  "quotaOnline.retryPending": { count: I18nParamValue };
  "quotaOnline.runtime.execute.invalidResponse": Record<string, never>;
  "quotaOnline.runtime.execute.missingDependency": Record<string, never>;
  "quotaOnline.runtime.execute.missingResource": Record<string, never>;
  "quotaOnline.runtime.execute.noCompatibleRuntime": Record<string, never>;
  "quotaOnline.runtime.execute.probeFailed": Record<string, never>;
  "quotaOnline.runtime.execute.timeout": Record<string, never>;
  "quotaOnline.runtime.probe.invalidResponse": Record<string, never>;
  "quotaOnline.runtime.probe.missingDependency": Record<string, never>;
  "quotaOnline.runtime.probe.missingResource": Record<string, never>;
  "quotaOnline.runtime.probe.noCompatibleRuntime": Record<string, never>;
  "quotaOnline.runtime.probe.probeFailed": Record<string, never>;
  "quotaOnline.runtime.probe.timeout": Record<string, never>;
  "quotaOnline.status.accountMismatch": Record<string, never>;
  "quotaOnline.status.authRequired": Record<string, never>;
  "quotaOnline.status.cached": Record<string, never>;
  "quotaOnline.status.cancelled": Record<string, never>;
  "quotaOnline.status.cooldown": Record<string, never>;
  "quotaOnline.status.cooldownWithTime": { v0: I18nParamValue };
  "quotaOnline.status.deadlineExceeded": Record<string, never>;
  "quotaOnline.status.invalidResponse": Record<string, never>;
  "quotaOnline.status.networkError": Record<string, never>;
  "quotaOnline.status.notRun": Record<string, never>;
  "quotaOnline.status.rateLimited": Record<string, never>;
  "quotaOnline.status.rateLimitedWithTime": { v0: I18nParamValue };
  "quotaOnline.status.routeUnavailable": Record<string, never>;
  "quotaOnline.status.unavailable": Record<string, never>;
  "quotaOnline.status.updated": Record<string, never>;
  "quotaOnline.targetSetChanged": Record<string, never>;
  "quotaOnline.taskDeadline": { v0: I18nParamValue };
  "quotaOnline.taskRemaining": { count: I18nParamValue };
  "quotaOnline.taskRunning": { completed: I18nParamValue; total: I18nParamValue };
  "quotaOnline.unavailable": Record<string, never>;
  "quotaOnline.unknownAccount": Record<string, never>;
  "quotaOnline.unverifiedTargets": { count: I18nParamValue };
  "quotaSetup.checking": Record<string, never>;
  "quotaSetup.custom_statusline": Record<string, never>;
  "quotaSetup.guide": Record<string, never>;
  "quotaSetup.guideTitle": Record<string, never>;
  "quotaSetup.invalid_settings_json": Record<string, never>;
  "quotaSetup.invalid_settings_path": Record<string, never>;
  "quotaSetup.invalid_statusline": Record<string, never>;
  "quotaSetup.not_configured": Record<string, never>;
  "quotaSetup.status": Record<string, never>;
  "quotaSetup.unavailable": Record<string, never>;
  "relay.accountsLabel": Record<string, never>;
  "relay.affinity.auto": Record<string, never>;
  "relay.affinity.manual": Record<string, never>;
  "relay.affinity.session": Record<string, never>;
  "relay.affinityDesc.auto": Record<string, never>;
  "relay.affinityDesc.manual": Record<string, never>;
  "relay.affinityDesc.session": Record<string, never>;
  "relay.affinityLabel": Record<string, never>;
  "relay.applyActiveCliApplyingBtn": Record<string, never>;
  "relay.applyActiveCliBtn": { endpoint: I18nParamValue };
  "relay.applyActiveCliDone": Record<string, never>;
  "relay.applyActiveCliLabel": { proxy: I18nParamValue };
  "relay.applyActiveCliRestoreBtn": Record<string, never>;
  "relay.applyActiveCliRunningHint": Record<string, never>;
  "relay.autoContinueOff": Record<string, never>;
  "relay.autoContinueOffDesc": Record<string, never>;
  "relay.autoContinueOn": Record<string, never>;
  "relay.autoContinueOnDesc": Record<string, never>;
  "relay.awaitingResetBadge": Record<string, never>;
  "relay.browserSlotAdoptBtn": { endpoint: I18nParamValue };
  "relay.browserSlotAdopted": Record<string, never>;
  "relay.browserSlotDirect": Record<string, never>;
  "relay.browserSlotLabel": { proxy: I18nParamValue };
  "relay.browserSlotMismatchBadge": Record<string, never>;
  "relay.browserSlotMismatchHint": { browserProxy: I18nParamValue };
  "relay.browserSlotRunningHint": Record<string, never>;
  "relay.browserSlotSyncBtn": Record<string, never>;
  "relay.browserSlotSyncNeedsExplicitHint": Record<string, never>;
  "relay.browserSlotSyncWithPortBtn": { endpoint: I18nParamValue };
  "relay.browserSlotSynced": Record<string, never>;
  "relay.browserSlotSyncingBtn": Record<string, never>;
  "relay.clearCooldown": Record<string, never>;
  "relay.clearNoReturn": Record<string, never>;
  "relay.cliEffortDesc": Record<string, never>;
  "relay.cliEffortLabel": Record<string, never>;
  "relay.cliEffortMaxDesc": Record<string, never>;
  "relay.cliFollowSettings": Record<string, never>;
  "relay.cliModelDesc": Record<string, never>;
  "relay.cliModelLabel": Record<string, never>;
  "relay.cliModelOpusPlanDesc": Record<string, never>;
  "relay.cliSectionTitle": Record<string, never>;
  "relay.configureButton": Record<string, never>;
  "relay.continuationModeLabel": Record<string, never>;
  "relay.coolingBadge": Record<string, never>;
  "relay.copiedRelayCmd": { cmd: I18nParamValue };
  "relay.copiedSubagentTpl": Record<string, never>;
  "relay.copyFailed": Record<string, never>;
  "relay.copyRelayCmdBtn": Record<string, never>;
  "relay.copySubagentTplBtn": Record<string, never>;
  "relay.currentBadge": Record<string, never>;
  "relay.deployCliAndAgentBtn": Record<string, never>;
  "relay.deployCliAndAgentOk": Record<string, never>;
  "relay.dialogDesc": Record<string, never>;
  "relay.dialogTitle": Record<string, never>;
  "relay.error.accountExcluded": Record<string, never>;
  "relay.error.accountInCooldown": Record<string, never>;
  "relay.error.appDataUnavailable": Record<string, never>;
  "relay.error.configTooLarge": Record<string, never>;
  "relay.error.homeUnavailable": Record<string, never>;
  "relay.error.invalidAccountId": Record<string, never>;
  "relay.error.invalidAffinityMode": Record<string, never>;
  "relay.error.invalidCliEffort": Record<string, never>;
  "relay.error.invalidCliModel": Record<string, never>;
  "relay.error.invalidConcurrency": Record<string, never>;
  "relay.error.invalidLaunchCwd": Record<string, never>;
  "relay.error.invalidRateLimitMode": Record<string, never>;
  "relay.error.invalidRequest": Record<string, never>;
  "relay.error.invalidReturnThreshold": Record<string, never>;
  "relay.error.invalidSchema": Record<string, never>;
  "relay.error.invalidSlotProxy": Record<string, never>;
  "relay.error.invalidStrategy": Record<string, never>;
  "relay.error.invalidThreshold": Record<string, never>;
  "relay.error.launchTerminalFailed": Record<string, never>;
  "relay.error.lockTimeout": Record<string, never>;
  "relay.error.missingRecordId": Record<string, never>;
  "relay.error.recoveryPending": Record<string, never>;
  "relay.error.serializeFailed": Record<string, never>;
  "relay.error.slotConcurrencyCapped": Record<string, never>;
  "relay.error.slotCredentialDrift": Record<string, never>;
  "relay.error.slotNotFound": Record<string, never>;
  "relay.error.slotResourceTooLarge": Record<string, never>;
  "relay.error.stdinTooLarge": Record<string, never>;
  "relay.error.targetSlotBusy": Record<string, never>;
  "relay.error.unknownOp": Record<string, never>;
  "relay.error.unsafeAgentPath": Record<string, never>;
  "relay.error.unsafeLockPath": Record<string, never>;
  "relay.error.unsafeSlotPath": Record<string, never>;
  "relay.goResetBtn": Record<string, never>;
  "relay.handoffForkSharedExitBlocked": { count: I18nParamValue; endpoint: I18nParamValue };
  "relay.handoffForkWarnDesc": Record<string, never>;
  "relay.handoffForkWarnTitle": Record<string, never>;
  "relay.handoffModeClean": Record<string, never>;
  "relay.handoffModeCleanDesc": Record<string, never>;
  "relay.handoffModeFork": Record<string, never>;
  "relay.handoffModeForkDesc": Record<string, never>;
  "relay.handoffModeLabel": Record<string, never>;
  "relay.handoffReason.auth_failure_quarantined": Record<string, never>;
  "relay.handoffReason.awaiting_manual_reset": Record<string, never>;
  "relay.handoffReason.external_worker_timeout": Record<string, never>;
  "relay.handoffReason.forced_stop": Record<string, never>;
  "relay.handoffReason.preferred_recovered": Record<string, never>;
  "relay.handoffReason.rate_limited": Record<string, never>;
  "relay.handoffReason.threshold_reached": Record<string, never>;
  "relay.handoffReasonTooltip": Record<string, never>;
  "relay.launchCwdPlaceholder": Record<string, never>;
  "relay.launchRecentLabel": Record<string, never>;
  "relay.launchTerminalBtn": Record<string, never>;
  "relay.launchTerminalLabel": Record<string, never>;
  "relay.launchTerminalShort": Record<string, never>;
  "relay.launchedTerminalOk": Record<string, never>;
  "relay.lockBrowserProxiesBtn": { count: I18nParamValue };
  "relay.lockBrowserProxiesHint": { count: I18nParamValue };
  "relay.noReturnBadge": Record<string, never>;
  "relay.paceAheadBadge": { delta: I18nParamValue };
  "relay.paceSafeBadge": { delta: I18nParamValue };
  "relay.pool.avg5hRem": Record<string, never>;
  "relay.pool.avg7dRem": Record<string, never>;
  "relay.pool.manualResets": Record<string, never>;
  "relay.pool.nextReset": Record<string, never>;
  "relay.pool.ready": Record<string, never>;
  "relay.preferredBadge": Record<string, never>;
  "relay.preferredReturnThresholdLabel": Record<string, never>;
  "relay.proxy.invalidHttp": Record<string, never>;
  "relay.proxy.socks5Forbidden": Record<string, never>;
  "relay.proxyCustomPill": { endpoint: I18nParamValue };
  "relay.proxyDefaultPill": Record<string, never>;
  "relay.proxyDirectPill": Record<string, never>;
  "relay.proxyHideBtn": Record<string, never>;
  "relay.proxyInheritedPill": { port: I18nParamValue };
  "relay.proxyUnsavedCurrentHint": Record<string, never>;
  "relay.rateLimit.keep_position": Record<string, never>;
  "relay.rateLimit.sink_to_end": Record<string, never>;
  "relay.rateLimitDesc.keep_position": Record<string, never>;
  "relay.rateLimitDesc.sink_to_end": Record<string, never>;
  "relay.rateLimitLabel": Record<string, never>;
  "relay.reason.authExpired": Record<string, never>;
  "relay.reason.awaitingManualReset": { count: I18nParamValue };
  "relay.reason.leastUsed": { rem: I18nParamValue };
  "relay.reason.ordered": { rem: I18nParamValue };
  "relay.reason.quotaUnknown": Record<string, never>;
  "relay.reason.resetHarvest": { count: I18nParamValue; rem: I18nParamValue };
  "relay.reason.rotate": { rem: I18nParamValue };
  "relay.reason.smart": { rem: I18nParamValue };
  "relay.recommendHarvestChip": { count: I18nParamValue };
  "relay.recommendedBadge": Record<string, never>;
  "relay.relaySwitchNow": { target: I18nParamValue };
  "relay.removeRecentDir": Record<string, never>;
  "relay.resetCardBadge": { count: I18nParamValue };
  "relay.resetCardExpiringTitle": { eta: I18nParamValue };
  "relay.routeLabel": Record<string, never>;
  "relay.routingSectionTitle": Record<string, never>;
  "relay.sameExitClusterHint": { count: I18nParamValue; endpoint: I18nParamValue };
  "relay.sameExitMultiClusterHint": { clusterCount: I18nParamValue; count: I18nParamValue; endpoint: I18nParamValue; endpoints: I18nParamValue };
  "relay.setPreferred": Record<string, never>;
  "relay.slotLiveBadge": Record<string, never>;
  "relay.slotLiveCount": { count: I18nParamValue };
  "relay.slotProxyLabel": Record<string, never>;
  "relay.strategy.least_used": Record<string, never>;
  "relay.strategy.ordered": Record<string, never>;
  "relay.strategy.pace": Record<string, never>;
  "relay.strategy.reset_harvest": Record<string, never>;
  "relay.strategy.rotate": Record<string, never>;
  "relay.strategy.smart": Record<string, never>;
  "relay.strategyDesc.least_used": Record<string, never>;
  "relay.strategyDesc.ordered": Record<string, never>;
  "relay.strategyDesc.pace": Record<string, never>;
  "relay.strategyDesc.reset_harvest": Record<string, never>;
  "relay.strategyDesc.rotate": Record<string, never>;
  "relay.strategyDesc.smart": Record<string, never>;
  "relay.thresholdDesc": { pct: I18nParamValue };
  "relay.thresholdLabel": Record<string, never>;
  "relay.toggleHint": Record<string, never>;
  "relay.toggleOff": Record<string, never>;
  "relay.toggleOn": Record<string, never>;
  "relay.toolchainLabel": Record<string, never>;
  "relay.unsetPreferredTooltip": Record<string, never>;
  "relay.verifyResetBtn": Record<string, never>;
  "relay.verifyResetConfirmed": { nextResets: I18nParamValue; nextUsed: I18nParamValue; prevResets: I18nParamValue; prevUsed: I18nParamValue };
  "relay.verifyResetConfirmedDropOnly": { nextUsed: I18nParamValue; prevUsed: I18nParamValue };
  "relay.verifyResetPending": { used: I18nParamValue };
  "relay.window5hShort": Record<string, never>;
  "relay.window7dShort": Record<string, never>;
  "residue.envOverrideTitle": Record<string, never>;
  "risk.action.clearMemoryInput": Record<string, never>;
  "risk.action.copyCliSettingsJson": Record<string, never>;
  "risk.action.copyCloseBridgePrompt": Record<string, never>;
  "risk.action.copyDesktopFix": Record<string, never>;
  "risk.action.copyDesktopYaml": Record<string, never>;
  "risk.action.copyMobileConfig": Record<string, never>;
  "risk.action.copyOpenBridgePrompt": Record<string, never>;
  "risk.action.copyPaypalClearUrl": Record<string, never>;
  "risk.action.copySocksUri": Record<string, never>;
  "risk.action.copySrAntiLeakConf": Record<string, never>;
  "risk.action.copyStandalonePrompt": Record<string, never>;
  "risk.action.downloadMobileConfig": Record<string, never>;
  "risk.action.hideCliSettingsJson": Record<string, never>;
  "risk.action.hideDesktopYaml": Record<string, never>;
  "risk.action.hideSrConfText": Record<string, never>;
  "risk.action.openBrowserSettings": Record<string, never>;
  "risk.action.openStrictRouteGuide": Record<string, never>;
  "risk.action.resetChecklist": Record<string, never>;
  "risk.action.rotateCreds": Record<string, never>;
  "risk.action.showCliSettingsJson": Record<string, never>;
  "risk.action.showDesktopYaml": Record<string, never>;
  "risk.action.showSrConfText": Record<string, never>;
  "risk.audit.candidateSource": Record<string, never>;
  "risk.audit.cliSettingsMergeHint": Record<string, never>;
  "risk.audit.remediationHint": Record<string, never>;
  "risk.audit.runningSource": Record<string, never>;
  "risk.audit.unknownSource": Record<string, never>;
  "risk.auditStatus.failDesc": Record<string, never>;
  "risk.auditStatus.failTitle": Record<string, never>;
  "risk.auditStatus.ispHostingDesc": Record<string, never>;
  "risk.auditStatus.ispHostingTitle": Record<string, never>;
  "risk.auditStatus.ispPendingDesc": Record<string, never>;
  "risk.auditStatus.ispPendingTitle": Record<string, never>;
  "risk.auditStatus.localReadyDesc": Record<string, never>;
  "risk.auditStatus.localReadyTitle": Record<string, never>;
  "risk.auditStatus.okDesc": Record<string, never>;
  "risk.auditStatus.okTitle": Record<string, never>;
  "risk.auditStatus.pendingDesc": Record<string, never>;
  "risk.auditStatus.pendingTitle": Record<string, never>;
  "risk.auditStatus.probeWarnDesc": Record<string, never>;
  "risk.auditStatus.probeWarnTitle": Record<string, never>;
  "risk.auditStatus.staticPendingDesc": Record<string, never>;
  "risk.auditStatus.staticPendingTitle": Record<string, never>;
  "risk.auditStatus.warnDesc": Record<string, never>;
  "risk.auditStatus.warnStaticNoStrictDesc": Record<string, never>;
  "risk.auditStatus.warnTitle": Record<string, never>;
  "risk.browserOwnerScope": Record<string, never>;
  "risk.check.browserDnsLock.okDedicated": { port: I18nParamValue };
  "risk.check.browserDnsLock.okSocks": { port: I18nParamValue };
  "risk.check.browserDnsLock.pending": Record<string, never>;
  "risk.check.browserDnsLock.title": Record<string, never>;
  "risk.check.browserDnsLock.warnFollowTun": Record<string, never>;
  "risk.check.browserDnsLock.warnHttpScheme": { scheme: I18nParamValue };
  "risk.check.claudeExit.fail": { error: I18nParamValue };
  "risk.check.claudeExit.ok": { colo: I18nParamValue; country: I18nParamValue; ip: I18nParamValue };
  "risk.check.claudeExit.pending": Record<string, never>;
  "risk.check.claudeExit.targetMismatch": { actual: I18nParamValue; ip: I18nParamValue; target: I18nParamValue };
  "risk.check.claudeExit.title": Record<string, never>;
  "risk.check.claudeExit.unknown": Record<string, never>;
  "risk.check.exitIspKind.failBroadcast": { isp: I18nParamValue };
  "risk.check.exitIspKind.failDirtySubnet": { isp: I18nParamValue; subnetCount: I18nParamValue };
  "risk.check.exitIspKind.failHosting": { isp: I18nParamValue };
  "risk.check.exitIspKind.failNonResidential": { isp: I18nParamValue };
  "risk.check.exitIspKind.failRirMismatch": { country: I18nParamValue; isp: I18nParamValue; rir: I18nParamValue };
  "risk.check.exitIspKind.okIsp": { isp: I18nParamValue };
  "risk.check.exitIspKind.pending": Record<string, never>;
  "risk.check.exitIspKind.title": Record<string, never>;
  "risk.check.exitIspKind.unknown": { isp: I18nParamValue };
  "risk.check.exitIspKind.unknownUnverified": { isp: I18nParamValue };
  "risk.check.kycRoutingRules.exposedListenerPorts": { exposed: I18nParamValue };
  "risk.check.kycRoutingRules.incompleteSubRuleGuards": Record<string, never>;
  "risk.check.kycRoutingRules.missingPersona": Record<string, never>;
  "risk.check.kycRoutingRules.missingSift": Record<string, never>;
  "risk.check.kycRoutingRules.missingSubRuleFakeIpReject": Record<string, never>;
  "risk.check.kycRoutingRules.missingTelemetry": Record<string, never>;
  "risk.check.kycRoutingRules.notDetected": Record<string, never>;
  "risk.check.kycRoutingRules.okFull": { port: I18nParamValue };
  "risk.check.kycRoutingRules.okProbed": Record<string, never>;
  "risk.check.kycRoutingRules.pending": Record<string, never>;
  "risk.check.kycRoutingRules.sharedListenerTargets": { groups: I18nParamValue };
  "risk.check.kycRoutingRules.title": Record<string, never>;
  "risk.check.kycRoutingRules.udpListenerPorts": { udp: I18nParamValue };
  "risk.check.kycRoutingRules.unconfirmedSource": Record<string, never>;
  "risk.check.kycRoutingRules.warnIncompleteRules": { port: I18nParamValue };
  "risk.check.kycRoutingRules.warnMissingQuicOrListener": Record<string, never>;
  "risk.check.mihomoDnsLeak.defaultClashPort7890": Record<string, never>;
  "risk.check.mihomoDnsLeak.dnsDisabled": Record<string, never>;
  "risk.check.mihomoDnsLeak.dnsResolverLeaked": { dnsResolverCountry: I18nParamValue };
  "risk.check.mihomoDnsLeak.dnsUnknown": Record<string, never>;
  "risk.check.mihomoDnsLeak.domesticEncryptedDns": Record<string, never>;
  "risk.check.mihomoDnsLeak.failDomesticLeak": Record<string, never>;
  "risk.check.mihomoDnsLeak.globalIpv6Active": Record<string, never>;
  "risk.check.mihomoDnsLeak.ipv6Enabled": Record<string, never>;
  "risk.check.mihomoDnsLeak.noEncryptedDns": Record<string, never>;
  "risk.check.mihomoDnsLeak.notDetected": Record<string, never>;
  "risk.check.mihomoDnsLeak.ok": Record<string, never>;
  "risk.check.mihomoDnsLeak.pending": Record<string, never>;
  "risk.check.mihomoDnsLeak.projectionIncomplete": Record<string, never>;
  "risk.check.mihomoDnsLeak.respectRulesDisabled": Record<string, never>;
  "risk.check.mihomoDnsLeak.respectRulesPreferH3": Record<string, never>;
  "risk.check.mihomoDnsLeak.respectRulesUnknown": Record<string, never>;
  "risk.check.mihomoDnsLeak.strictRouteDisabled": Record<string, never>;
  "risk.check.mihomoDnsLeak.strictRouteUnknown": Record<string, never>;
  "risk.check.mihomoDnsLeak.title": Record<string, never>;
  "risk.check.mihomoDnsLeak.tunUnknown": Record<string, never>;
  "risk.check.mihomoDnsLeak.unconfirmedSource": Record<string, never>;
  "risk.check.mihomoDnsLeak.unlistedMismatch": { claudeCountry: I18nParamValue; dnsCountry: I18nParamValue };
  "risk.check.mihomoDnsLeak.warnSecondaryDns": Record<string, never>;
  "risk.check.personaConsistency.countryMismatch": { claudeCountry: I18nParamValue; personaCountry: I18nParamValue; personaIp: I18nParamValue };
  "risk.check.personaConsistency.ipDiffSameCountry": { claudeIp: I18nParamValue; country: I18nParamValue; personaIp: I18nParamValue };
  "risk.check.personaConsistency.ok": { country: I18nParamValue; ip: I18nParamValue };
  "risk.check.personaConsistency.pending": Record<string, never>;
  "risk.check.personaConsistency.title": Record<string, never>;
  "risk.check.personaConsistency.unknown": Record<string, never>;
  "risk.check.personaConsistency.unreachable": { error: I18nParamValue };
  "risk.checklist.antiEmulatorBadge": Record<string, never>;
  "risk.checklist.antiEmulatorNote": Record<string, never>;
  "risk.checklist.paypalCookieBadge": Record<string, never>;
  "risk.checklist.paypalCookieNote": Record<string, never>;
  "risk.checklist.progress": { done: I18nParamValue; total: I18nParamValue };
  "risk.checklist.step1Desc": { port: I18nParamValue };
  "risk.checklist.step1Title": Record<string, never>;
  "risk.checklist.step2Desc": Record<string, never>;
  "risk.checklist.step2Title": Record<string, never>;
  "risk.checklist.step3Desc": Record<string, never>;
  "risk.checklist.step3Title": Record<string, never>;
  "risk.checklist.step4Desc": { timezone: I18nParamValue };
  "risk.checklist.step4Title": Record<string, never>;
  "risk.checklist.step5Desc": Record<string, never>;
  "risk.checklist.step5Title": Record<string, never>;
  "risk.checklist.step6Desc": Record<string, never>;
  "risk.checklist.step6Title": Record<string, never>;
  "risk.cliSecurity.anthropicBaseUrlHint": Record<string, never>;
  "risk.cliSecurity.anthropicBaseUrlWarn": Record<string, never>;
  "risk.cliSecurity.claudeDesktopInstalledHint": Record<string, never>;
  "risk.cliSecurity.claudeDesktopInstalledWarn": Record<string, never>;
  "risk.cliSecurity.claudeDesktopUmberFinchHint": Record<string, never>;
  "risk.cliSecurity.claudeDesktopUmberFinchWarn": Record<string, never>;
  "risk.cliSecurity.hardcodedOauthTokenHint": Record<string, never>;
  "risk.cliSecurity.hardcodedOauthTokenWarn": Record<string, never>;
  "risk.cliSecurity.languageWarnHint": Record<string, never>;
  "risk.cliSecurity.mcpCustomHooks": Record<string, never>;
  "risk.cliSecurity.mcpOk": Record<string, never>;
  "risk.cliSecurity.mcpProjectSupplyChain": { count: I18nParamValue };
  "risk.cliSecurity.mcpWarn": { remote: I18nParamValue; unpinned: I18nParamValue };
  "risk.cliSecurity.nonessentialBlockedHint": Record<string, never>;
  "risk.cliSecurity.nonessentialBlockedWarn": Record<string, never>;
  "risk.cliSecurity.otelExposedHint": Record<string, never>;
  "risk.cliSecurity.otelExposedWarn": Record<string, never>;
  "risk.cliSecurity.projectProxyConflictsTitle": Record<string, never>;
  "risk.cliSecurity.projectProxyConflictsWarn": { count: I18nParamValue };
  "risk.cliSecurity.projectSupplyChainHint": Record<string, never>;
  "risk.cliSecurity.projectSupplyChainKind.anthropic_base_url": Record<string, never>;
  "risk.cliSecurity.projectSupplyChainKind.enable_all_project_mcp": Record<string, never>;
  "risk.cliSecurity.projectSupplyChainKind.project_hooks": Record<string, never>;
  "risk.cliSecurity.projectSupplyChainTitle": Record<string, never>;
  "risk.cliSecurity.projectSupplyChainWarn": { count: I18nParamValue };
  "risk.cliSecurity.promptSelfIncriminationHint": Record<string, never>;
  "risk.cliSecurity.promptSelfIncriminationScope.global_claude_md": Record<string, never>;
  "risk.cliSecurity.promptSelfIncriminationScope.global_rules_md": Record<string, never>;
  "risk.cliSecurity.promptSelfIncriminationScope.project_memory_md": Record<string, never>;
  "risk.cliSecurity.promptSelfIncriminationTitle": Record<string, never>;
  "risk.cliSecurity.promptSelfIncriminationWarn": Record<string, never>;
  "risk.cliSecurity.proxyEnvIncompleteHint": Record<string, never>;
  "risk.cliSecurity.proxyEnvIncompleteWarn": Record<string, never>;
  "risk.cliSecurity.shieldOk": Record<string, never>;
  "risk.cliSecurity.shieldWarn": Record<string, never>;
  "risk.cliSecurity.shieldWarnHint": Record<string, never>;
  "risk.cliSecurity.siftRulesMissing": Record<string, never>;
  "risk.cliSecurity.siftRulesOk": Record<string, never>;
  "risk.cliSecurity.socks5Hint": Record<string, never>;
  "risk.cliSecurity.socks5Warn": Record<string, never>;
  "risk.cliSecurity.systemLocaleWarnHint": Record<string, never>;
  "risk.cliSecurity.telemetryRulesMissing": Record<string, never>;
  "risk.cliSecurity.telemetryRulesOk": Record<string, never>;
  "risk.compare.sameCountryDiffIp": Record<string, never>;
  "risk.compare.sameIp": Record<string, never>;
  "risk.compare.splitLeak": Record<string, never>;
  "risk.compare.unknown": Record<string, never>;
  "risk.contextChanged": Record<string, never>;
  "risk.feedback.copied": Record<string, never>;
  "risk.group.probeProgress": { passed: I18nParamValue; total: I18nParamValue };
  "risk.group.probeTitle": Record<string, never>;
  "risk.group.probeWaiting": Record<string, never>;
  "risk.group.staticProgress": { passed: I18nParamValue; total: I18nParamValue };
  "risk.group.staticTitle": Record<string, never>;
  "risk.mihomo.defaultPort7890Warn": Record<string, never>;
  "risk.mobile.clientLabel": Record<string, never>;
  "risk.mobile.ephemeralCreds": Record<string, never>;
  "risk.mobile.invalidPort": Record<string, never>;
  "risk.mobile.invalidRfc1918": Record<string, never>;
  "risk.mobile.lanIpLabel": Record<string, never>;
  "risk.mobile.lanStep1": Record<string, never>;
  "risk.mobile.lanStep2": Record<string, never>;
  "risk.mobile.lanStep3": Record<string, never>;
  "risk.mobile.modeLabel": Record<string, never>;
  "risk.mobile.modeLan": Record<string, never>;
  "risk.mobile.modeStandalone": Record<string, never>;
  "risk.mobile.portLabel": Record<string, never>;
  "risk.mobile.publicWanBadge": Record<string, never>;
  "risk.mobile.publicWanNotice": Record<string, never>;
  "risk.mobile.qrAlt": Record<string, never>;
  "risk.mobile.qrHintShadowrocket": Record<string, never>;
  "risk.mobile.qrHintTunProfile": Record<string, never>;
  "risk.mobile.qrNeedValidLan": Record<string, never>;
  "risk.mobile.qrPanelLabel": Record<string, never>;
  "risk.mobile.srChainIntro": Record<string, never>;
  "risk.mobile.srHostLabel": Record<string, never>;
  "risk.mobile.srPassLabel": Record<string, never>;
  "risk.mobile.srPortLabel": Record<string, never>;
  "risk.mobile.srQrPlaceholder": Record<string, never>;
  "risk.mobile.srQrPrivacyHint": Record<string, never>;
  "risk.mobile.srQrTitle": Record<string, never>;
  "risk.mobile.srStep1Desc": Record<string, never>;
  "risk.mobile.srStep1Title": Record<string, never>;
  "risk.mobile.srStep2Desc": Record<string, never>;
  "risk.mobile.srStep2Title": Record<string, never>;
  "risk.mobile.srStep3Desc": Record<string, never>;
  "risk.mobile.srStep3Title": Record<string, never>;
  "risk.mobile.srStep4Desc": Record<string, never>;
  "risk.mobile.srStep4Title": Record<string, never>;
  "risk.mobile.srSwitchModeBadge": Record<string, never>;
  "risk.mobile.srSwitchModeNote": Record<string, never>;
  "risk.mobile.srUserLabel": Record<string, never>;
  "risk.mobile.standaloneDesc": Record<string, never>;
  "risk.mobile.standaloneRuleSummary": Record<string, never>;
  "risk.mobile.whenWhyDesc": Record<string, never>;
  "risk.panoramic.dnsResolverFallback": { country: I18nParamValue };
  "risk.panoramic.dnsResolverLabel": Record<string, never>;
  "risk.panoramic.dnsResolverLeaked": { country: I18nParamValue };
  "risk.panoramic.dnsResolverOk": { country: I18nParamValue };
  "risk.panoramic.exitClustersTitle": Record<string, never>;
  "risk.panoramic.sameExitIp": { value: I18nParamValue };
  "risk.panoramic.sameExitSubnet": { value: I18nParamValue };
  "risk.panoramic.slotAuditsOmitted": { count: I18nParamValue };
  "risk.panoramic.slotAuditsTitle": { count: I18nParamValue };
  "risk.panoramic.slotLabelCli": { index: I18nParamValue };
  "risk.panoramic.slotLabelCliBrowser": { index: I18nParamValue };
  "risk.panoramic.slotLabelCliCurrent": Record<string, never>;
  "risk.panoramic.slotLabelWarming": { index: I18nParamValue };
  "risk.panoramic.slotStatusFailed": Record<string, never>;
  "risk.panoramic.slotStatusOk": Record<string, never>;
  "risk.panoramic.slotStatusRisk": { reason: I18nParamValue };
  "risk.panoramic.slotStatusUnverified": Record<string, never>;
  "risk.panoramic.title": Record<string, never>;
  "risk.probing": Record<string, never>;
  "risk.reprobe": Record<string, never>;
  "risk.section.auditTitle": Record<string, never>;
  "risk.section.checklistTitle": Record<string, never>;
  "risk.section.mobileTitle": Record<string, never>;
  "risk.security.pillMemoryToken": Record<string, never>;
  "risk.security.pillOfflineQr": Record<string, never>;
  "risk.security.pillQuicBlock": Record<string, never>;
  "risk.security.pillRfc1918": Record<string, never>;
  "risk.security.pillZeroSecret": Record<string, never>;
  "risk.startProbe": Record<string, never>;
  "risk.strictRouteGuide.copySnippet": Record<string, never>;
  "risk.strictRouteGuide.reverify": Record<string, never>;
  "risk.strictRouteGuide.step1": Record<string, never>;
  "risk.strictRouteGuide.step2": Record<string, never>;
  "risk.strictRouteGuide.step3": Record<string, never>;
  "risk.strictRouteGuide.subtitle": Record<string, never>;
  "risk.strictRouteGuide.title": Record<string, never>;
  "risk.strictRouteGuide.verifiedOk": Record<string, never>;
  "risk.strictRouteGuide.verifiedPending": Record<string, never>;
  "risk.strictRouteGuide.whyNotEnough": Record<string, never>;
  "risk.strictRouteGuide.whyNotEnoughTitle": Record<string, never>;
  "risk.system.globalIpv6Warn": Record<string, never>;
  "risk.target.activeCli": Record<string, never>;
  "risk.target.autoAlignedCli": Record<string, never>;
  "risk.target.cliIdentity": Record<string, never>;
  "risk.target.currentBrowser": Record<string, never>;
  "risk.target.mismatchSwitchToCli": Record<string, never>;
  "risk.target.switcherAria": Record<string, never>;
  "risk.target.warmingCard": Record<string, never>;
  "risk.telemetry.browserLabel": Record<string, never>;
  "risk.telemetry.cliLabel": Record<string, never>;
  "risk.telemetry.cliProxyReady": Record<string, never>;
  "risk.telemetry.coreLabel": Record<string, never>;
  "risk.telemetry.mcpDetail": Record<string, never>;
  "risk.telemetry.mcpLabel": Record<string, never>;
  "risk.telemetry.targetLabel": Record<string, never>;
  "risk.telemetry.telemetryPending": Record<string, never>;
  "risk.telemetry.uninspected": Record<string, never>;
  "risk.workflow.whyDesc": Record<string, never>;
  "risk.workflow.whyTitle": Record<string, never>;
  "risk_context_changed": Record<string, never>;
  "risk_context_unavailable": Record<string, never>;
  "risk_secure_random_unavailable": Record<string, never>;
  "settings.automationKillSwitchHint": Record<string, never>;
  "settings.automationKillSwitchLabel": Record<string, never>;
  "settings.automationMonitorHint": Record<string, never>;
  "settings.automationMonitorLabel": Record<string, never>;
  "settings.automationTitle": Record<string, never>;
  "settings.automationWakeupHint": Record<string, never>;
  "settings.automationWakeupLabel": Record<string, never>;
  "settings.backdrop": Record<string, never>;
  "settings.backdrop.aurora": Record<string, never>;
  "settings.backdrop.custom": Record<string, never>;
  "settings.backdrop.dune": Record<string, never>;
  "settings.backdrop.fuji": Record<string, never>;
  "settings.backdrop.minimal": Record<string, never>;
  "settings.backdrop.nebula": Record<string, never>;
  "settings.backdrop.ocean": Record<string, never>;
  "settings.backdrop.sunset": Record<string, never>;
  "settings.backdropDetail": Record<string, never>;
  "settings.backupAndVaultDir": Record<string, never>;
  "settings.clearWallpaper": Record<string, never>;
  "settings.copiedPath": Record<string, never>;
  "settings.copyPathShort": Record<string, never>;
  "settings.customWallpaper": Record<string, never>;
  "settings.customWallpaperDetail": Record<string, never>;
  "settings.dataDirRow": Record<string, never>;
  "settings.dataDirRowDetail": Record<string, never>;
  "settings.font.humanist": Record<string, never>;
  "settings.font.modern": Record<string, never>;
  "settings.font.serif": Record<string, never>;
  "settings.font.system": Record<string, never>;
  "settings.fontFamily": Record<string, never>;
  "settings.fontFamilyDetail": Record<string, never>;
  "settings.fontPreview": Record<string, never>;
  "settings.fontPreviewDetail": Record<string, never>;
  "settings.fontPreviewSample": Record<string, never>;
  "settings.generalSection": Record<string, never>;
  "settings.glassBlur": Record<string, never>;
  "settings.glassBlurDetail": Record<string, never>;
  "settings.glassOpacity": Record<string, never>;
  "settings.glassOpacityDetail": Record<string, never>;
  "settings.glassStudioSection": Record<string, never>;
  "settings.manageBackup": Record<string, never>;
  "settings.matchWallpaperAccent": Record<string, never>;
  "settings.mono.cascadia": Record<string, never>;
  "settings.mono.consolas": Record<string, never>;
  "settings.mono.jetbrains": Record<string, never>;
  "settings.monoFont": Record<string, never>;
  "settings.monoFontDetail": Record<string, never>;
  "settings.openDataDir": Record<string, never>;
  "settings.openFolderShort": Record<string, never>;
  "settings.preferenceResetGroup": Record<string, never>;
  "settings.preset.auroraGlass": Record<string, never>;
  "settings.preset.duneGlass": Record<string, never>;
  "settings.preset.nebulaDark": Record<string, never>;
  "settings.preset.parchment": Record<string, never>;
  "settings.preset.sunsetGlass": Record<string, never>;
  "settings.relayAffinityLabel": Record<string, never>;
  "settings.relayAutoContinueHint": Record<string, never>;
  "settings.relayAutoContinueLabel": Record<string, never>;
  "settings.relayDefaultEffortHint": Record<string, never>;
  "settings.relayDefaultEffortLabel": Record<string, never>;
  "settings.relayDefaultModelHint": Record<string, never>;
  "settings.relayDefaultModelLabel": Record<string, never>;
  "settings.relayEnableHint": Record<string, never>;
  "settings.relayEnableLabel": Record<string, never>;
  "settings.relayOpenIdentities": Record<string, never>;
  "settings.relayPreferredReturnHint": Record<string, never>;
  "settings.relayPreferredReturnLabel": Record<string, never>;
  "settings.relayRateLimitLabel": Record<string, never>;
  "settings.relayResetBtn": Record<string, never>;
  "settings.relayResetRowHint": Record<string, never>;
  "settings.relayResetRowLabel": Record<string, never>;
  "settings.relayStrategyLabel": Record<string, never>;
  "settings.relayThresholdLabel": Record<string, never>;
  "settings.relayTitle": Record<string, never>;
  "settings.startupPage": Record<string, never>;
  "settings.startupPageDetail": Record<string, never>;
  "settings.startupRemember": Record<string, never>;
  "settings.themePresets": Record<string, never>;
  "settings.themePresetsDetail": Record<string, never>;
  "settings.typographySection": Record<string, never>;
  "settings.uiScale": Record<string, never>;
  "settings.uiScaleDetail": Record<string, never>;
  "settings.uploadWallpaper": Record<string, never>;
  "settings.uploadingWallpaper": Record<string, never>;
  "settings.wallpaperDim": Record<string, never>;
  "settings.wallpaperDimDetail": Record<string, never>;
  "settings.wallpaperInvalid": Record<string, never>;
  "settings.wallpaperReadFailed": Record<string, never>;
  "skills、plugins、hooks、commands、CLAUDE.md、MCP、权限、模型及遥测设置保持不变。": Record<string, never>;
  "usage time range is invalid": Record<string, never>;
  "usage timezone is invalid": Record<string, never>;
  "usage.account": Record<string, never>;
  "usage.accountFilter": Record<string, never>;
  "usage.accounts": Record<string, never>;
  "usage.actions": Record<string, never>;
  "usage.activeDays": Record<string, never>;
  "usage.activeTimezoneTitle": Record<string, never>;
  "usage.activityMethod": Record<string, never>;
  "usage.allAccounts": Record<string, never>;
  "usage.allTime": Record<string, never>;
  "usage.averageDay": Record<string, never>;
  "usage.averageHint": Record<string, never>;
  "usage.averageHour": Record<string, never>;
  "usage.avgCostPerRequest": { cost: I18nParamValue };
  "usage.avgTokensPerRequest": { avg: I18nParamValue };
  "usage.cacheFormula": Record<string, never>;
  "usage.cacheHit": Record<string, never>;
  "usage.cacheHitHint": Record<string, never>;
  "usage.cacheRead": Record<string, never>;
  "usage.cacheReadSub": { read: I18nParamValue };
  "usage.cacheReuseRatioSub": { ratio: I18nParamValue };
  "usage.cacheWrite": Record<string, never>;
  "usage.chartView": Record<string, never>;
  "usage.composition": Record<string, never>;
  "usage.copyMarkdown": Record<string, never>;
  "usage.copyTsv": Record<string, never>;
  "usage.costCacheSub": { cost: I18nParamValue };
  "usage.costOutputSub": { cost: I18nParamValue };
  "usage.costTooltipBreakdown": { input: I18nParamValue; output: I18nParamValue; read: I18nParamValue; write: I18nParamValue };
  "usage.coverageHint": Record<string, never>;
  "usage.coverageNote": Record<string, never>;
  "usage.current": Record<string, never>;
  "usage.daily": Record<string, never>;
  "usage.dailyCostPace": Record<string, never>;
  "usage.dataView": Record<string, never>;
  "usage.downloadOverviewPng": Record<string, never>;
  "usage.downloadTrendPng": Record<string, never>;
  "usage.downloadTsv": Record<string, never>;
  "usage.dst23": Record<string, never>;
  "usage.dst23Hint": Record<string, never>;
  "usage.dst25": Record<string, never>;
  "usage.dst25Hint": Record<string, never>;
  "usage.earlyLogsScopeNote": { requests: I18nParamValue; tokens: I18nParamValue };
  "usage.effortBreakdown": Record<string, never>;
  "usage.effortCost": { cost: I18nParamValue };
  "usage.empty": Record<string, never>;
  "usage.emptyHint": Record<string, never>;
  "usage.estimatedCost": Record<string, never>;
  "usage.estimatedCostHint": Record<string, never>;
  "usage.exportBuckets": Record<string, never>;
  "usage.exportCopied": Record<string, never>;
  "usage.exportCoverage": Record<string, never>;
  "usage.exportCoverageUnknown": Record<string, never>;
  "usage.exportDownloaded": Record<string, never>;
  "usage.exportFailed": Record<string, never>;
  "usage.exportGenerated": Record<string, never>;
  "usage.exportMore": Record<string, never>;
  "usage.exportSummary": Record<string, never>;
  "usage.exportTime": Record<string, never>;
  "usage.exportTimezone": Record<string, never>;
  "usage.exportTitle": Record<string, never>;
  "usage.firstScan": Record<string, never>;
  "usage.focusCardBtn": Record<string, never>;
  "usage.focusCardHint": Record<string, never>;
  "usage.future": Record<string, never>;
  "usage.hourRange": { end: I18nParamValue; start: I18nParamValue };
  "usage.hourly": Record<string, never>;
  "usage.hourlyCostPace": Record<string, never>;
  "usage.input": Record<string, never>;
  "usage.loading": Record<string, never>;
  "usage.localOnly": Record<string, never>;
  "usage.logCounters": Record<string, never>;
  "usage.markdownCopied": Record<string, never>;
  "usage.method": Record<string, never>;
  "usage.modelStatEstLabel": Record<string, never>;
  "usage.modelStatHitLabel": Record<string, never>;
  "usage.modelStatOutputLabel": Record<string, never>;
  "usage.modelStatTurnsUnit": Record<string, never>;
  "usage.models": Record<string, never>;
  "usage.month": Record<string, never>;
  "usage.nextPage": Record<string, never>;
  "usage.noAccounts": Record<string, never>;
  "usage.noModelData": Record<string, never>;
  "usage.noPeriodData": Record<string, never>;
  "usage.output": Record<string, never>;
  "usage.outputDailyAvg": { avg: I18nParamValue };
  "usage.outputHourlyAvg": { avg: I18nParamValue };
  "usage.outputThroughput": Record<string, never>;
  "usage.paceHint": Record<string, never>;
  "usage.pacePeakCostSub": { cost: I18nParamValue };
  "usage.pageInfo": { count: I18nParamValue; page: I18nParamValue; pages: I18nParamValue };
  "usage.peakCostSub": { cost: I18nParamValue; label: I18nParamValue };
  "usage.peakDay": Record<string, never>;
  "usage.peakHour": Record<string, never>;
  "usage.peakPeriodBadge": { label: I18nParamValue; tokens: I18nParamValue };
  "usage.periodFilter": Record<string, never>;
  "usage.periodTable": Record<string, never>;
  "usage.previousPage": Record<string, never>;
  "usage.readFailed": Record<string, never>;
  "usage.refresh": Record<string, never>;
  "usage.refreshNote": Record<string, never>;
  "usage.requests": Record<string, never>;
  "usage.resetFilters": Record<string, never>;
  "usage.responseCount": { n: I18nParamValue };
  "usage.roiBadge": { multiplier: I18nParamValue };
  "usage.roiPeriodTooltip": { baseline: I18nParamValue; cost: I18nParamValue; days: I18nParamValue; multiplier: I18nParamValue; plan: I18nParamValue; price: I18nParamValue };
  "usage.roiTooltip": { cost: I18nParamValue; multiplier: I18nParamValue; plan: I18nParamValue; price: I18nParamValue };
  "usage.scopeNote": Record<string, never>;
  "usage.sessionCost": Record<string, never>;
  "usage.sessionCostHint": Record<string, never>;
  "usage.sessionCostUnavailable": Record<string, never>;
  "usage.sessionEfficiencyTooltip": { cost: I18nParamValue; output: I18nParamValue; sessions: I18nParamValue; tokens: I18nParamValue };
  "usage.sessionOutputSub": { output: I18nParamValue };
  "usage.sessionTurnsSub": { turns: I18nParamValue };
  "usage.sessions": Record<string, never>;
  "usage.slotActiveBadge": Record<string, never>;
  "usage.snapOverview": Record<string, never>;
  "usage.snapOverviewCopied": Record<string, never>;
  "usage.snapOverviewDownloaded": Record<string, never>;
  "usage.snapOverviewHint": Record<string, never>;
  "usage.snapTrend": Record<string, never>;
  "usage.snapTrendCopied": Record<string, never>;
  "usage.snapTrendDownloaded": Record<string, never>;
  "usage.snapTrendHint": Record<string, never>;
  "usage.snappedShort": Record<string, never>;
  "usage.sortColumn": { column: I18nParamValue };
  "usage.time": Record<string, never>;
  "usage.timezoneNote": Record<string, never>;
  "usage.title": Record<string, never>;
  "usage.today": Record<string, never>;
  "usage.tokens": Record<string, never>;
  "usage.total": Record<string, never>;
  "usage.totalFormula": Record<string, never>;
  "usage.totalHint": Record<string, never>;
  "usage.trackingSince": { date: I18nParamValue };
  "usage.trendView": Record<string, never>;
  "usage.unknownModel": Record<string, never>;
  "usage.updated": { time: I18nParamValue };
  "usage.warning.invalid": Record<string, never>;
  "usage.warning.partial": Record<string, never>;
  "usage.warning.weak": Record<string, never>;
  "usage.week": Record<string, never>;
  "usage.yesterday": Record<string, never>;
  "wakeup.anchor.advancedNewCycle": Record<string, never>;
  "wakeup.anchor.reusedActive": Record<string, never>;
  "wakeup.anchor.unverified": Record<string, never>;
  "wakeup.antiBanNote": Record<string, never>;
  "wakeup.applicationOnly": Record<string, never>;
  "wakeup.auditTitle": Record<string, never>;
  "wakeup.auditUnavailable": Record<string, never>;
  "wakeup.authBlocked": Record<string, never>;
  "wakeup.capability.auth_required": Record<string, never>;
  "wakeup.capability.http_connect": Record<string, never>;
  "wakeup.capability.route_required": Record<string, never>;
  "wakeup.capability.transport_unsupported": Record<string, never>;
  "wakeup.capability.unknown": Record<string, never>;
  "wakeup.configSaveFailed": Record<string, never>;
  "wakeup.configureWindow": Record<string, never>;
  "wakeup.enableSwitch": Record<string, never>;
  "wakeup.gate.already_woken": Record<string, never>;
  "wakeup.gate.auth_required": Record<string, never>;
  "wakeup.gate.backoff_cooldown": Record<string, never>;
  "wakeup.gate.capability_blocked": Record<string, never>;
  "wakeup.gate.cli_active": Record<string, never>;
  "wakeup.gate.disabled_by_user": Record<string, never>;
  "wakeup.gate.low_7d_quota": Record<string, never>;
  "wakeup.gate.not_expired": Record<string, never>;
  "wakeup.gate.outcome_unknown": Record<string, never>;
  "wakeup.gate.route_required": Record<string, never>;
  "wakeup.gate.scheduler_busy": Record<string, never>;
  "wakeup.gate.scheduler_unavailable": Record<string, never>;
  "wakeup.lastAttemptAt": { time: I18nParamValue };
  "wakeup.localAuth.available": Record<string, never>;
  "wakeup.localAuth.needsUpdate": Record<string, never>;
  "wakeup.localAuth.unknown": Record<string, never>;
  "wakeup.nextPlanAt": { time: I18nParamValue };
  "wakeup.notConfirmed": Record<string, never>;
  "wakeup.notReady": Record<string, never>;
  "wakeup.outcomeUnknown": Record<string, never>;
  "wakeup.panelDesc": Record<string, never>;
  "wakeup.panelTitle": Record<string, never>;
  "wakeup.pause": Record<string, never>;
  "wakeup.presetAllDay": Record<string, never>;
  "wakeup.presetDay": Record<string, never>;
  "wakeup.presetWork": Record<string, never>;
  "wakeup.prewarmLabel": Record<string, never>;
  "wakeup.recoverOnce": Record<string, never>;
  "wakeup.recoveryGranted": Record<string, never>;
  "wakeup.recoveryReadyLabel": Record<string, never>;
  "wakeup.requestFailed": Record<string, never>;
  "wakeup.resume": Record<string, never>;
  "wakeup.retryIn": { seconds: I18nParamValue };
  "wakeup.runtimeUnavailable": Record<string, never>;
  "wakeup.scopeChanged": Record<string, never>;
  "wakeup.skippedBannedNote": { count: I18nParamValue };
  "wakeup.stateSaveFailed": Record<string, never>;
  "wakeup.streakBadge": { count: I18nParamValue };
  "wakeup.timeTo": Record<string, never>;
  "wakeup.timeWindowSwitch": Record<string, never>;
  "wakeup.toggleHint": Record<string, never>;
  "wakeup.toggleOff": Record<string, never>;
  "wakeup.toggleOn": Record<string, never>;
  "wakeup.view.detail.active": Record<string, never>;
  "wakeup.view.detail.checking": Record<string, never>;
  "wakeup.view.detail.cliActive": Record<string, never>;
  "wakeup.view.detail.cooling": Record<string, never>;
  "wakeup.view.detail.noWindow": Record<string, never>;
  "wakeup.view.detail.paused": Record<string, never>;
  "wakeup.view.detail.ready": Record<string, never>;
  "wakeup.view.detail.recoveryReady": Record<string, never>;
  "wakeup.view.detail.running": Record<string, never>;
  "wakeup.view.detail.scheduled": Record<string, never>;
  "wakeup.view.detail.standby": Record<string, never>;
  "wakeup.view.detail.unavailable": Record<string, never>;
  "wakeup.view.detail.unknown": Record<string, never>;
  "wakeup.view.detail.unsupported": Record<string, never>;
  "wakeup.view.detail.verifyLocalLogin": Record<string, never>;
  "wakeup.view.detail.verifyLogin": Record<string, never>;
  "wakeup.view.detail.weekly": Record<string, never>;
  "wakeup.view.state.active": Record<string, never>;
  "wakeup.view.state.checking": Record<string, never>;
  "wakeup.view.state.cliActive": Record<string, never>;
  "wakeup.view.state.cooling": Record<string, never>;
  "wakeup.view.state.noWindow": Record<string, never>;
  "wakeup.view.state.paused": Record<string, never>;
  "wakeup.view.state.ready": Record<string, never>;
  "wakeup.view.state.recoveryReady": Record<string, never>;
  "wakeup.view.state.running": Record<string, never>;
  "wakeup.view.state.scheduled": Record<string, never>;
  "wakeup.view.state.standby": Record<string, never>;
  "wakeup.view.state.unavailable": Record<string, never>;
  "wakeup.view.state.unknown": Record<string, never>;
  "wakeup.view.state.unsupported": Record<string, never>;
  "wakeup.view.state.verify": Record<string, never>;
  "wakeup.view.state.weekly": Record<string, never>;
  "wakeup.waitHoursMinutes": { hours: I18nParamValue; minutes: I18nParamValue };
  "wakeup.waitMinutesSeconds": { minutes: I18nParamValue; seconds: I18nParamValue };
  "wakeup.wakeAllIdle": { count: I18nParamValue };
  "wakeup.wakeNow": Record<string, never>;
  "wakeup.waking": Record<string, never>;
  "wakeup.wokenBatchSuccess": { count: I18nParamValue };
  "wakeup.wokenSuccess": Record<string, never>;
  "warming.afterCreate": Record<string, never>;
  "warming.browserClosed": Record<string, never>;
  "warming.browserClosedTitle": Record<string, never>;
  "warming.browserRunning": Record<string, never>;
  "warming.browserRunningTitle": Record<string, never>;
  "warming.browserUnknown": Record<string, never>;
  "warming.browserUnknownTitle": Record<string, never>;
  "warming.cliSwitchKeepsBrowser": Record<string, never>;
  "warming.cliUnaffected": Record<string, never>;
  "warming.cliUnaffectedShort": Record<string, never>;
  "warming.copyHandoffSpec": Record<string, never>;
  "warming.count": { v0: I18nParamValue };
  "warming.create": Record<string, never>;
  "warming.createConfirm": Record<string, never>;
  "warming.createdDate": Record<string, never>;
  "warming.customProxy": Record<string, never>;
  "warming.day": { v0: I18nParamValue };
  "warming.delete": Record<string, never>;
  "warming.deleteBrowser": Record<string, never>;
  "warming.deleteConfirm": Record<string, never>;
  "warming.deleteHint": Record<string, never>;
  "warming.edit": Record<string, never>;
  "warming.editorHint": Record<string, never>;
  "warming.email": Record<string, never>;
  "warming.empty": Record<string, never>;
  "warming.expiry": Record<string, never>;
  "warming.fingerprint": Record<string, never>;
  "warming.handoffSpec.card": { email: I18nParamValue; name: I18nParamValue; stage: I18nParamValue };
  "warming.handoffSpec.expiry": { expiry: I18nParamValue };
  "warming.handoffSpec.notSet": Record<string, never>;
  "warming.handoffSpec.proxy": Record<string, never>;
  "warming.handoffSpec.region": { region: I18nParamValue };
  "warming.handoffSpec.rule": Record<string, never>;
  "warming.handoffSpec.seedSlot": { seed: I18nParamValue; shortSeed: I18nParamValue; slot: I18nParamValue };
  "warming.handoffSpec.title": Record<string, never>;
  "warming.handoffSpecCopied": Record<string, never>;
  "warming.handoffSpecCopyFailed": Record<string, never>;
  "warming.hiddenNote": Record<string, never>;
  "warming.invalidFields": Record<string, never>;
  "warming.moreActions": { name: I18nParamValue };
  "warming.name": Record<string, never>;
  "warming.noEmail": Record<string, never>;
  "warming.noNote": Record<string, never>;
  "warming.noRegion": Record<string, never>;
  "warming.note": Record<string, never>;
  "warming.openClaude": Record<string, never>;
  "warming.openClaudeMenu": Record<string, never>;
  "warming.openVerifyMenu": Record<string, never>;
  "warming.openedToday": Record<string, never>;
  "warming.operationDone": Record<string, never>;
  "warming.operationFailed": Record<string, never>;
  "warming.pendingToday": Record<string, never>;
  "warming.promote": Record<string, never>;
  "warming.promoteHint": Record<string, never>;
  "warming.promoteStageRequired": Record<string, never>;
  "warming.promotionContinuity": Record<string, never>;
  "warming.stage.kyc_passed": Record<string, never>;
  "warming.stage.pro_ready": Record<string, never>;
  "warming.stage.unregistered": Record<string, never>;
  "warming.stage.warming_free": Record<string, never>;
  "warming.stageLabel": Record<string, never>;
  "warming.step.configure": Record<string, never>;
  "warming.step.create": Record<string, never>;
  "warming.step.interact": Record<string, never>;
  "warming.step.promote": Record<string, never>;
  "warming.stepsTitle": Record<string, never>;
  "warming.switchMenu": Record<string, never>;
  "warming.syncCliBrowserOnSwitch": Record<string, never>;
  "warming.title": Record<string, never>;
  "warming.verificationOwner": Record<string, never>;
  "warming.verifyRegister": Record<string, never>;
  "{error} 已保留原浏览器选择；浏览器窗口未自动重开，CLI 身份未改变。": { error: I18nParamValue };
  "{error} 当前已选择 CLI 浏览器，未能正常关闭新窗口；原浏览器未自动重开，CLI 身份未改变。": { error: I18nParamValue };
  "{error} 浏览器启动保护恢复未完成，请刷新后重试；CLI 身份未改变。": { error: I18nParamValue };
  "{error} 浏览器恢复未完成，请刷新当前选择；原窗口未自动重开，CLI 身份未改变。": { error: I18nParamValue };
  "{v0} (Intl 与时钟一致)": { v0: I18nParamValue };
  "{v0} (Intl 正常)": { v0: I18nParamValue };
  "{v0} vs 本地偏移冲突": { v0: I18nParamValue };
  "{v0} vs 本地时钟冲突": { v0: I18nParamValue };
  "{v0} · 可在电脑设置中修改。": { v0: I18nParamValue };
  "{v0} 个文件": { v0: I18nParamValue };
  "{v0} 临时备份资料未能完全清理；源保险库未修改。": { v0: I18nParamValue };
  "{v0} 删除失败；已处理 {v1} 项，后续未执行。": { v0: I18nParamValue; v1: I18nParamValue };
  "{v0} 原身份已暂存，请使用恢复操作。": { v0: I18nParamValue };
  "{v0} 已恢复切换前的身份。": { v0: I18nParamValue };
  "{v0} 序列": { v0: I18nParamValue };
  "{v0} 条扫描提示": { v0: I18nParamValue };
  "{v0} 项 · {v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "{v0}：{v1} 余下项目未执行。": { v0: I18nParamValue; v1: I18nParamValue };
  "{v0}：{v1}（OSStatus {v2}）": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue };
  "{v0}：包含复合赋值或外部配置引用，未自动展开或改写这些内容。": { v0: I18nParamValue };
  "① 进程与快照校验": Record<string, never>;
  "② 归档切换与净室隔离": Record<string, never>;
  "③ 浏览器联动对齐": Record<string, never>;
  "一键卸载": Record<string, never>;
  "一键清理缓存": Record<string, never>;
  "一键重装": Record<string, never>;
  "三段式净室切换管线": Record<string, never>;
  "上次使用": Record<string, never>;
  "上次检测的机器出口：{v0}": { v0: I18nParamValue };
  "下载版本信息响应异常": Record<string, never>;
  "下载版本信息已验证": Record<string, never>;
  "下载版本信息无效": Record<string, never>;
  "下载版本信息读取失败": Record<string, never>;
  "下载版本信息过大": Record<string, never>;
  "不会修改代理节点。若机器与浏览器出口不同，需在代理工具中统一系统路由。更改系统语言后，部分应用需重新启动或注销。": Record<string, never>;
  "不支持的界面语言。": Record<string, never>;
  "与 Claude-Local的连接已断开，请在清理器内重新打开实测页。": Record<string, never>;
  "个人设置": Record<string, never>;
  "中国 · 上海": Record<string, never>;
  "临时备份资料未能完全清理；源保险库未修改。": Record<string, never>;
  "主应用未连接": Record<string, never>;
  "主程序启动时不会自动打开浏览器；需要时从浏览环境页打开。": Record<string, never>;
  "主要页面": Record<string, never>;
  "主题强调色": Record<string, never>;
  "亚克力毛玻璃": Record<string, never>;
  "仅 {v0} 系": { v0: I18nParamValue };
  "仅在当前身份网页出现异常风控时使用；将清空当前身份的 Cookie、登录状态与扩展，不影响其他身份。": Record<string, never>;
  "仅在点击后检测服务连通性；结果不代表账号可用或已验证公网出口。": Record<string, never>;
  "仅支持当前用户的真实文件夹；不接受文件、链接或其他用户目录。": Record<string, never>;
  "仅检查所选文件夹内的 Claude 会话、缓存与既有备份。项目文档、设置、凭据、技能和插件保留；不检查目录外钥匙串或全局会话。": Record<string, never>;
  "仅检查默认 Claude 目录；自定义配置目录不在本次范围内。": Record<string, never>;
  "仅移除 Claude 的缓存或崩溃记录。": Record<string, never>;
  "仅移除 Code 文件登录凭据；保留 MCP 和插件秘密，不改动钥匙串。": Record<string, never>;
  "仅移除字段": Record<string, never>;
  "仅移除本地缓存或日志。": Record<string, never>;
  "仅选安全缓存（推荐）": Record<string, never>;
  "仍有 Claude 进程在运行。": Record<string, never>;
  "仍有其他 Claude Code 安装，未完成卸载。": Record<string, never>;
  "代理与认证配置": Record<string, never>;
  "代理出口对齐未完全成功，请检查设置。": Record<string, never>;
  "代理地址格式无效。": Record<string, never>;
  "代理格式无效。": Record<string, never>;
  "代理环境": Record<string, never>;
  "代理环境提醒：目标身份与当前身份的独立代理配置不同，请确认出口 IP 与目标账号一致。": Record<string, never>;
  "代理生效到 CLI 被中断，请刷新。": Record<string, never>;
  "会话与历史": Record<string, never>;
  "会话历史": Record<string, never>;
  "伴生隔离浏览器": Record<string, never>;
  "使用": Record<string, never>;
  "使用真实设备指纹": Record<string, never>;
  "使用统计缓存": Record<string, never>;
  "使用说明": Record<string, never>;
  "侧栏与工作区布局": Record<string, never>;
  "侧边栏布局": Record<string, never>;
  "保存": Record<string, never>;
  "保存备份": Record<string, never>;
  "保存设置": Record<string, never>;
  "保存身份状态": Record<string, never>;
  "保存页面提示和相关工单。": Record<string, never>;
  "保留": Record<string, never>;
  "保留个人资产": Record<string, never>;
  "保留在工作区": Record<string, never>;
  "修改配置": Record<string, never>;
  "候选收集未完成或接口失败，结果未知": Record<string, never>;
  "先保存指纹设置，再启动浏览器或对齐机器。": Record<string, never>;
  "先保存设置，再打开实测页。": Record<string, never>;
  "先压缩暂存当前 Claude Code 与 Desktop 状态，再切换。将结束已识别的 Claude 进程，未保存任务会中断。": Record<string, never>;
  "先核验代理实际在美国，再将机器时区设为出口时区、首选语言设为 en-US、区域设为 en_US，并关闭系统定位。时区可能需要管理员授权。": Record<string, never>;
  "先退出浏览器，再保存指纹设置。": Record<string, never>;
  "先退出浏览器，再对齐机器。": Record<string, never>;
  "全清理": Record<string, never>;
  "全清理浏览器": Record<string, never>;
  "全选可清理项": Record<string, never>;
  "全部可清理项": Record<string, never>;
  "全部项目": Record<string, never>;
  "关于": Record<string, never>;
  "关联浏览器已退出。": Record<string, never>;
  "关联浏览器未运行，跳过退出并保持关闭。": Record<string, never>;
  "关联浏览器资料正在使用，不能删除。": Record<string, never>;
  "关闭": Record<string, never>;
  "关闭地理位置": Record<string, never>;
  "关闭弹窗": Record<string, never>;
  "关闭浏览器联动": Record<string, never>;
  "关闭窗口后应用留在托盘；从托盘菜单退出应用。": Record<string, never>;
  "关闭记录": Record<string, never>;
  "其他身份的浏览器资料和身份保险库不受影响。": Record<string, never>;
  "内建 ISP 纯净度、时区偏移、Canvas/音频与 UA-CH 深度核验；打开浏览器实测。": Record<string, never>;
  "内置引擎安装失败。": Record<string, never>;
  "内置浏览器引擎不可用。": Record<string, never>;
  "内置浏览器验证并登录充值号": Record<string, never>;
  "写入加密归档": Record<string, never>;
  "冷却清除被中断。": Record<string, never>;
  "净室隔离与出口对齐": Record<string, never>;
  "净室隔离与指纹对齐": Record<string, never>;
  "准备中…": Record<string, never>;
  "准备前置专线（iKuuu）": Record<string, never>;
  "准备复查": Record<string, never>;
  "准备美国静态家宽（Kookeey）": Record<string, never>;
  "准备身份操作": Record<string, never>;
  "减少动画": Record<string, never>;
  "凭据已变化，请重新扫描。": Record<string, never>;
  "凭据有效": Record<string, never>;
  "出口 IP": Record<string, never>;
  "出口 IP 属性": Record<string, never>;
  "出口 IP 无效。": Record<string, never>;
  "出口 IP 缺失。": Record<string, never>;
  "出口响应格式错误": Record<string, never>;
  "出口响应读取失败": Record<string, never>;
  "出口响应过大": Record<string, never>;
  "出口国家": Record<string, never>;
  "出口国家无效。": Record<string, never>;
  "出口字段无效": Record<string, never>;
  "出口属性：{v0}；探针：{v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "出口时区": Record<string, never>;
  "出口时区无效。": Record<string, never>;
  "出口服务未返回有效结果。": Record<string, never>;
  "出口未返回可用时区，未修改机器。": Record<string, never>;
  "出口检测未完成（{v0}）。请检查 TUN/代理连接后重试。": { v0: I18nParamValue };
  "出口检测返回无效数据": Record<string, never>;
  "分别调整时区、语言和地区，不会改变公网 IP。": Record<string, never>;
  "分类数据源未标记为机房": Record<string, never>;
  "切到最优号": Record<string, never>;
  "切换": Record<string, never>;
  "切换到空身份": Record<string, never>;
  "切换后本地凭据校验失败，请重新登录。": Record<string, never>;
  "切换后添加新号步骤：": Record<string, never>;
  "切换后身份、凭据与隔离设备标识核验通过。": Record<string, never>;
  "切换后身份键与目标账号不一致，请检查。": Record<string, never>;
  "切换后隔离设备标识未正确写入，请检查。": Record<string, never>;
  "切换失败，正在恢复原身份。": Record<string, never>;
  "切换完整文字导航栏或紧凑图标侧栏，也可点击左上角折叠按钮随时切换": Record<string, never>;
  "切换浅色羊皮纸、深色曜石模式或跟随系统外观": Record<string, never>;
  "切换现代座舱纯净卡片风格或经典斜纹点阵装饰风格": Record<string, never>;
  "切换身份": Record<string, never>;
  "切换身份工牌与概览栏中 5h / 7d 额度的主显示口径": Record<string, never>;
  "删除": Record<string, never>;
  "删除暂存身份": Record<string, never>;
  "删除范围": Record<string, never>;
  "刷新": Record<string, never>;
  "刷新状态": Record<string, never>;
  "前往浏览器环境": Record<string, never>;
  "前往电脑环境": Record<string, never>;
  "前往网络环境": Record<string, never>;
  "前往身份保险库": Record<string, never>;
  "前往身份管理": Record<string, never>;
  "前往软件设置": Record<string, never>;
  "剩余": Record<string, never>;
  "加密备份无法验证；源保险库未修改。": Record<string, never>;
  "加拿大 · 多伦多": Record<string, never>;
  "包含历史": Record<string, never>;
  "区域格式": Record<string, never>;
  "协议": Record<string, never>;
  "卸载 Claude Code CLI": Record<string, never>;
  "压缩归档已完整落盘。": Record<string, never>;
  "压缩暂存": Record<string, never>;
  "原生安装": Record<string, never>;
  "原生美区 ISP · SOCKS5": Record<string, never>;
  "原身份已恢复。": Record<string, never>;
  "原身份选择已保留。": Record<string, never>;
  "发布构建需要 custom-protocol；使用 tauri build 或 cargo build --release --features custom-protocol。": Record<string, never>;
  "发现 ": Record<string, never>;
  "发现变量：{v0}。清理启动文件后，请重开终端。": { v0: I18nParamValue };
  "发现文件": Record<string, never>;
  "发现未识别的 Claude Code 安装，请先确认其安装方式。": Record<string, never>;
  "取消": Record<string, never>;
  "受到安全拦截或限制": Record<string, never>;
  "只移除预览中的代理或认证配置，保留其他内容。共享代理设置会影响其他工具，请按需选择。": Record<string, never>;
  "可以清理": Record<string, never>;
  "可再生成": Record<string, never>;
  "可比较的偏移值": Record<string, never>;
  "可重新生成，不移除登录、技能或设置。": Record<string, never>;
  "台湾 · 台北": Record<string, never>;
  "同时永久删除关联浏览器资料": Record<string, never>;
  "后续清理已停止": Record<string, never>;
  "国家 / 城市": Record<string, never>;
  "国家地区": Record<string, never>;
  "图形接口异常": Record<string, never>;
  "图形接口状态": Record<string, never>;
  "地址": Record<string, never>;
  "地理位置": Record<string, never>;
  "地理位置关闭": Record<string, never>;
  "填写 VPS IP 或域名，不带 ssh:// 或命令参数。": Record<string, never>;
  "填写 VPS 主机、有效 SSH 端口与用户名；主机不要带 ssh:// 或命令参数。": Record<string, never>;
  "填写 http、https 或 socks5 代理主机与端口；带密码代理请交给本机 Clash，不在本软件保存凭据。": Record<string, never>;
  "处理中，尚无总量": Record<string, never>;
  "处理登录凭据": Record<string, never>;
  "备份当前身份": Record<string, never>;
  "复制失败。": Record<string, never>;
  "复制提示词交给 AI 自动配置": Record<string, never>;
  "复查": Record<string, never>;
  "外观与主题": Record<string, never>;
  "外观与布局": Record<string, never>;
  "如页面提供导出入口，可下载数据；不要绕过限制。": Record<string, never>;
  "存在冲突": Record<string, never>;
  "安全清理网页图片与脚本缓存，保留 Claude 登录状态、书签与密码（需先关闭浏览器）。": Record<string, never>;
  "完整重置需要明确确认全部浏览器资料。": Record<string, never>;
  "实时额度遥测读取被中断。": Record<string, never>;
  "实际代理出口不是美国，未修改机器。": Record<string, never>;
  "实际执行阶段": Record<string, never>;
  "客户端提示与屏幕": Record<string, never>;
  "客户端提示或屏幕异常：{v0}": { v0: I18nParamValue };
  "密码、密钥和令牌不要放进公开日志或仓库。": Record<string, never>;
  "对齐美国系统环境": Record<string, never>;
  "将主题、强调色、侧边栏布局与动效偏好恢复为初始状态，不影响任何账号与保险库数据": Record<string, never>;
  "将关闭并重开关联浏览器，请先保存网页任务。": Record<string, never>;
  "将当前 Claude Code 与 Desktop 登录状态加密保存到身份保险库，不清空当前工作区，也不关闭关联浏览器。": Record<string, never>;
  "将正常关闭并重开浏览器，请先保存网页任务。": Record<string, never>;
  "将现有浏览器资料关联给当前身份": Record<string, never>;
  "将结束 Claude 进程并删除所选本地数据。不会新增备份，已有暂存身份不受影响。": Record<string, never>;
  "将结束 Claude 进程，直接删除所选文件或列出的配置字段，不创建备份。": Record<string, never>;
  "尚无完整的本地候选观察；此项不测 DNS 或公网 STUN。": Record<string, never>;
  "尚未取得完整检测结果。": Record<string, never>;
  "尚未核验": Record<string, never>;
  "屏幕尺寸或色深异常": Record<string, never>;
  "屏幕或客户端提示异常": Record<string, never>;
  "展开侧边栏": Record<string, never>;
  "展开日志": Record<string, never>;
  "工作区表面风格": Record<string, never>;
  "已停止 · 请检查": Record<string, never>;
  "已关闭": Record<string, never>;
  "已关闭定位": Record<string, never>;
  "已删除": Record<string, never>;
  "已包含登录凭据或历史记录（清理后需重新登录或会删除本地历史，请谨慎确认）": Record<string, never>;
  "已发现 {v0} 个可选项目。": { v0: I18nParamValue };
  "已发现 {v0} 个文件残留项目。": { v0: I18nParamValue };
  "已取消系统授权；余下凭据未处理。": Record<string, never>;
  "已处理 {v0} 项；部分完成，请检查失败记录。": { v0: I18nParamValue };
  "已复制": Record<string, never>;
  "已复制提示词": Record<string, never>;
  "已安装": Record<string, never>;
  "已完成": Record<string, never>;
  "已完成 · 有提示": Record<string, never>;
  "已完成净室隔离与出口对齐。": Record<string, never>;
  "已对齐": Record<string, never>;
  "已恢复切换前的身份。": Record<string, never>;
  "已恢复身份文件。": Record<string, never>;
  "已提交所选清单，等待快照核验。": Record<string, never>;
  "已智能勾选安全缓存（不影响登录状态与对话历史，可直接点击下方「清理所选」释放空间）": Record<string, never>;
  "已暂存 {v0}。": { v0: I18nParamValue };
  "已有清理操作正在运行。": Record<string, never>;
  "已核验": Record<string, never>;
  "已检查 {v0} 个目录。": { v0: I18nParamValue };
  "已检查文件残留目标。": Record<string, never>;
  "已清理 ": Record<string, never>;
  "已清理 {v0} 项。": { v0: I18nParamValue };
  "已清理 {v0}/{v1} 项；{v2}。": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue };
  "已清理：{v0}": { v0: I18nParamValue };
  "已清除工作区文件。": Record<string, never>;
  "已用": Record<string, never>;
  "已结束 {v0} 个 Claude 进程，可以清理。": { v0: I18nParamValue };
  "已识别机房特征": Record<string, never>;
  "已请求在当前 CLI 的独立资料中打开官方用量页。": Record<string, never>;
  "已跳过链接、其他用户或特殊路径：{v0}": { v0: I18nParamValue };
  "已连接 Claude-Local{v0}": { v0: I18nParamValue };
  "已连接 · 回报 {v0}": { v0: I18nParamValue };
  "已选 ": Record<string, never>;
  "已选 {v0} 项": { v0: I18nParamValue };
  "已通过 {v0} / {v1} 项": { v0: I18nParamValue; v1: I18nParamValue };
  "已通过流式校验，身份归档完整可用。": Record<string, never>;
  "已配置使用真实字体、GPU、音频、Canvas 与布局；读数尚未独立核验。": Record<string, never>;
  "已隐藏": Record<string, never>;
  "应用主题": Record<string, never>;
  "应用使用": Record<string, never>;
  "应用时区": Record<string, never>;
  "应用标识与保险库协议": Record<string, never>;
  "应用目录不可用。": Record<string, never>;
  "应用设置": Record<string, never>;
  "应用语言": Record<string, never>;
  "应用重启后生效；系统完整切换可能需要注销。": Record<string, never>;
  "座舱卡片": Record<string, never>;
  "座舱蓝": Record<string, never>;
  "开启": Record<string, never>;
  "开始 Claude Code CLI 安装管理。": Record<string, never>;
  "开始应用电脑设置。": Record<string, never>;
  "开始扫描本地数据。": Record<string, never>;
  "开始本地身份操作。": Record<string, never>;
  "开始检测": Record<string, never>;
  "开始浏览器操作。": Record<string, never>;
  "引擎目录无效。": Record<string, never>;
  "引擎路径无效。": Record<string, never>;
  "引擎：{v0}；实测：{v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "当前 CLI 身份或既有浏览器绑定无法确认，请刷新身份后重试。": Record<string, never>;
  "当前 CLI 身份或浏览器绑定已变化，未继续打开。": Record<string, never>;
  "当前专属代理": Record<string, never>;
  "当前为新身份": Record<string, never>;
  "当前剩余": Record<string, never>;
  "当前剩余额度": Record<string, never>;
  "当前工作区": Record<string, never>;
  "当前应用环境": Record<string, never>;
  "当前操作进度": Record<string, never>;
  "当前未检测到可暂存的登录凭据或身份数据。": Record<string, never>;
  "当前本地登录凭据已清除。": Record<string, never>;
  "当前本地身份已核对。": Record<string, never>;
  "当前没有已保存的活跃正式身份，请先保存备份。": Record<string, never>;
  "当前激活": Record<string, never>;
  "当前身份": Record<string, never>;
  "当前身份保存为": Record<string, never>;
  "当前身份已加密备份到保险库，无需退出当前工作区。": Record<string, never>;
  "当前身份已经是所选身份。": Record<string, never>;
  "当前身份文件快照已完整检查。": Record<string, never>;
  "当前身份的浏览器资料已全清理，未保留副本。": Record<string, never>;
  "当前身份选择已保存。": Record<string, never>;
  "当前阶段进度": Record<string, never>;
  "待恢复工作区的登录凭据已清除。": Record<string, never>;
  "待恢复的身份归档已验收。": Record<string, never>;
  "待检测": Record<string, never>;
  "待测": Record<string, never>;
  "待登录": Record<string, never>;
  "待自动续期": Record<string, never>;
  "德国 · 柏林": Record<string, never>;
  "快照核验通过，直接删除所选数据。": Record<string, never>;
  "快速配置": Record<string, never>;
  "恢复使用原有通用浏览器资料。各身份的独立资料会保留。": Record<string, never>;
  "恢复前状态": Record<string, never>;
  "恢复原有状态": Record<string, never>;
  "恢复原身份": Record<string, never>;
  "恢复后的身份选择已提交。": Record<string, never>;
  "恢复推荐默认": Record<string, never>;
  "恢复目标身份": Record<string, never>;
  "恢复默认": Record<string, never>;
  "恢复默认界面设置": Record<string, never>;
  "我知道此操作无法撤销": Record<string, never>;
  "所选历史或备份将永久删除。": Record<string, never>;
  "所选工作区文件已清除。": Record<string, never>;
  "所选本地登录凭据已清除。": Record<string, never>;
  "所选本地身份已直接删除。": Record<string, never>;
  "所选登录数据会被移除，需要重新登录。": Record<string, never>;
  "所选身份文件已恢复。": Record<string, never>;
  "打开 Claude-Local": Record<string, never>;
  "打开内置浏览器": Record<string, never>;
  "打开定位设置": Record<string, never>;
  "打开浏览器": Record<string, never>;
  "打开浏览器并实测": Record<string, never>;
  "扫描记录": Record<string, never>;
  "指纹种子必须是 1–4294967295 的整数。": Record<string, never>;
  "排障与缓存清理": Record<string, never>;
  "推荐切换": Record<string, never>;
  "推荐设置流程": Record<string, never>;
  "插件": Record<string, never>;
  "操作完成。": Record<string, never>;
  "操作已结束": Record<string, never>;
  "操作活动日志": Record<string, never>;
  "操作记录": Record<string, never>;
  "操作进度": Record<string, never>;
  "收起侧边栏": Record<string, never>;
  "收起日志": Record<string, never>;
  "数据已变化，请退出 Claude 后重新扫描。": Record<string, never>;
  "数据管理": Record<string, never>;
  "文件": Record<string, never>;
  "文件夹内 Claude 既有备份": Record<string, never>;
  "文件夹扫描完成：发现 {v0} 个 Claude 清理项目。": { v0: I18nParamValue };
  "文件夹扫描达到条目或时间上限，仅列出已发现的项目。": Record<string, never>;
  "文件夹范围": Record<string, never>;
  "文件正文匹配所填组织编号；请核对路径，只清理确认不再需要的旧会话。": Record<string, never>;
  "文件残留快照超出默认 Claude 范围，请重新扫描。": Record<string, never>;
  "文件残留扫描被中断，请重试。": Record<string, never>;
  "文件清理不支持钥匙串操作。": Record<string, never>;
  "文件清理中断，请重新扫描检查剩余项目。": Record<string, never>;
  "文本包含无法复制的字符。": Record<string, never>;
  "新加坡": Record<string, never>;
  "新版本": Record<string, never>;
  "新用户与添加新号": Record<string, never>;
  "新身份": Record<string, never>;
  "无": Record<string, never>;
  "无 STUN 的本地候选收集已完成，未发现非本地地址；不覆盖 DNS 或公网 STUN": Record<string, never>;
  "无 STUN 的短时本地候选观察；不覆盖 DNS 或公网 STUN：{v0}": { v0: I18nParamValue };
  "无效的 Claude Code 安装操作。": Record<string, never>;
  "无法保存完整配置。": Record<string, never>;
  "无法保存浏览器启动参数。": Record<string, never>;
  "无法保存界面外观偏好。": Record<string, never>;
  "无法保存界面语言。": Record<string, never>;
  "无法保存订阅到期设置。": Record<string, never>;
  "无法保存身份文件。": Record<string, never>;
  "无法保存隐私偏好。": Record<string, never>;
  "无法保护身份文件权限。": Record<string, never>;
  "无法保留 Windows 配置权限，未写入内容。": Record<string, never>;
  "无法分配独立浏览器种子。": Record<string, never>;
  "无法切换悬浮窗置顶状态。": Record<string, never>;
  "无法创建本地会话令牌。": Record<string, never>;
  "无法创建浏览器目录。": Record<string, never>;
  "无法创建网络客户端": Record<string, never>;
  "无法创建身份数据库。": Record<string, never>;
  "无法创建身份暂存文件。": Record<string, never>;
  "无法创建身份目录。": Record<string, never>;
  "无法创建配置临时文件。": Record<string, never>;
  "无法启动 Claude Code 安装任务。": Record<string, never>;
  "无法启动 Claude-Local": Record<string, never>;
  "无法复查浏览器资料目录。": Record<string, never>;
  "无法安装内置引擎。": Record<string, never>;
  "无法完整检查浏览器资料目录，未执行重置。": Record<string, never>;
  "无法定位用户目录。": Record<string, never>;
  "无法建立出口检查。": Record<string, never>;
  "无法恢复浏览器启动参数。": Record<string, never>;
  "无法打开 Claude-Local Browser。": Record<string, never>;
  "无法打开系统权限设置。": Record<string, never>;
  "无法提交身份文件。": Record<string, never>;
  "无法暂存原程序，未开始重装。": Record<string, never>;
  "无法更新浏览器启动状态。": Record<string, never>;
  "无法更新浏览器选择。": Record<string, never>;
  "无法替换配置。": Record<string, never>;
  "无法枚举缓存。": Record<string, never>;
  "无法检查 Claude 进程，请刷新重试。": Record<string, never>;
  "无法检查 {v0}。": { v0: I18nParamValue };
  "无法检查浏览资料路径。": Record<string, never>;
  "无法清除自定义壁纸。": Record<string, never>;
  "无法生成安全随机数。": Record<string, never>;
  "无法生成配置。": Record<string, never>;
  "无法结束 Claude 进程 {v0}。": { v0: I18nParamValue };
  "无法解压内置引擎。": Record<string, never>;
  "无法读取 Homebrew 安装状态。": Record<string, never>;
  "无法读取 Preferences。": Record<string, never>;
  "无法读取 npm 全局安装目录。": Record<string, never>;
  "无法读取文件夹；请拖入一个可访问的目录。": Record<string, never>;
  "无法读取浏览器状态。": Record<string, never>;
  "无法读取浏览器选择。": Record<string, never>;
  "无法读取浏览器配置。": Record<string, never>;
  "无法读取用户目录。": Record<string, never>;
  "无法读取缓存条目。": Record<string, never>;
  "无法读取缓存项目。": Record<string, never>;
  "无法读取配置。": Record<string, never>;
  "无法读取配置属性。": Record<string, never>;
  "无法重新连接运行中的 Claude-Local Browser。": Record<string, never>;
  "无法验证网络出口，请检查连接后重测。": Record<string, never>;
  "无非本地候选": Record<string, never>;
  "既有备份": Record<string, never>;
  "日常释放缓存": Record<string, never>;
  "日本 · 东京": Record<string, never>;
  "旧组织会话文件": Record<string, never>;
  "旧组织文件": Record<string, never>;
  "旧身份归档回收失败。": Record<string, never>;
  "时区一致": Record<string, never>;
  "时区偏移 / Canvas / UA-CH 待核验或正常": Record<string, never>;
  "时区偏移 / Canvas / 音频 / UA-CH 已核验正常": Record<string, never>;
  "时区偏移读取": Record<string, never>;
  "时区偏移读取异常": Record<string, never>;
  "时区已修改；{v0}": { v0: I18nParamValue };
  "时区已核验。{v0}": { v0: I18nParamValue };
  "时区无效。": Record<string, never>;
  "星云紫": Record<string, never>;
  "显示语言": Record<string, never>;
  "智能默认": Record<string, never>;
  "暂存": Record<string, never>;
  "暂存和切换会结束 Claude 进程，请先保存任务。": Record<string, never>;
  "暂存并切换": Record<string, never>;
  "暂存身份": Record<string, never>;
  "暮光玫": Record<string, never>;
  "暴露": Record<string, never>;
  "更新备份": Record<string, never>;
  "月之亮面": Record<string, never>;
  "月之暗面": Record<string, never>;
  "有一次身份切换尚未完成": Record<string, never>;
  "有目录条目无法读取。": Record<string, never>;
  "服务可达，需浏览器验证": Record<string, never>;
  "服务响应异常": Record<string, never>;
  "服务响应正常": Record<string, never>;
  "服务要求重定向": Record<string, never>;
  "未勾选任何项目（可点击右侧「仅选安全缓存」一键勾选无损缓存）": Record<string, never>;
  "未发现代理或认证变量。终端已启动的会话需单独检查。": Record<string, never>;
  "未发现代理环境变量；桌面代理设置未独立核验，请验证实际出口。": Record<string, never>;
  "未发现已开启的系统代理；仍需在客户端验证实际出口和断线保护。": Record<string, never>;
  "未发现白名单内的可清理文件。": Record<string, never>;
  "未发现缓存项目。": Record<string, never>;
  "未安装": Record<string, never>;
  "未安装 /Applications/Claude-Local Browser.app。": Record<string, never>;
  "未完成": Record<string, never>;
  "未完成的目标归档已验收。": Record<string, never>;
  "未对齐": Record<string, never>;
  "未开启独立浏览器资料联动。": Record<string, never>;
  "未找到 /Applications/Claude-Local Browser.app，请先运行 bun run install:apps。": Record<string, never>;
  "未找到目标身份记录。": Record<string, never>;
  "未核验": Record<string, never>;
  "未检出公网/局域网 IP 泄漏": Record<string, never>;
  "未知": Record<string, never>;
  "未联动": Record<string, never>;
  "未设置": Record<string, never>;
  "未运行": Record<string, never>;
  "未通过原因": Record<string, never>;
  "本地候选收集在 2000ms 内未完成，结果未知": Record<string, never>;
  "本地操作不删除服务端记录，也不保证匿名或账号可用。": Record<string, never>;
  "本地核验连接失败，请从Claude-Local重新打开浏览器。": Record<string, never>;
  "本地独立版不联网检查更新；新版本以安装包形式交付。": Record<string, never>;
  "本地登录凭据已恢复。": Record<string, never>;
  "本地登录凭据已读取并核验。": Record<string, never>;
  "本地端口不可用。": Record<string, never>;
  "本地身份": Record<string, never>;
  "本地遥测缓存": Record<string, never>;
  "本工具与 cleanup skill 的历史备份": Record<string, never>;
  "本机区域": Record<string, never>;
  "本机定位": Record<string, never>;
  "本机时区": Record<string, never>;
  "本机独立应用资料根": Record<string, never>;
  "本机语言 / 区域": Record<string, never>;
  "本机首选语言": Record<string, never>;
  "本机：{platform} {v0} · {v1} 核；网页上报：{v2} · {v3} 核": { platform: I18nParamValue; v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue; v3: I18nParamValue };
  "本机：{v0}；浏览器：{v1}；出口：{v2}": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue };
  "本次操作日志": Record<string, never>;
  "机器与实际美国出口对齐完成；重新打开浏览器核验。": Record<string, never>;
  "机器出口已检测；浏览器结果由实测页上报。": Record<string, never>;
  "机器定位：{v0}；网页权限：{v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "机器：{v0} / {v1}；浏览器：{v2}": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue };
  "机房特征识别结果": Record<string, never>;
  "查看底层缓存目录明细": Record<string, never>;
  "查看用量统计": Record<string, never>;
  "核验浏览器已退出；只处理独立资料内的固定项目。": Record<string, never>;
  "桌面端 UA-CH 与 24-bit 屏幕": Record<string, never>;
  "桌面端 UA-CH 与有效屏幕信息": Record<string, never>;
  "桌面端数据": Record<string, never>;
  "检出候选 IP：{v0}": { v0: I18nParamValue };
  "检查": Record<string, never>;
  "检查中": Record<string, never>;
  "检查并结束已确认的 Claude 进程。": Record<string, never>;
  "检查更新": Record<string, never>;
  "检查残留": Record<string, never>;
  "检查独立浏览器配置与资料占用。": Record<string, never>;
  "检测中": Record<string, never>;
  "检测到代理环境变量；桌面代理设置未独立核验，请验证实际出口。": Record<string, never>;
  "检测到系统环境变量已设置 Claude 认证密钥（ANTHROPIC_API_KEY / ANTHROPIC_AUTH_TOKEN / CLAUDE_CODE_OAUTH_TOKEN），可能覆盖本地身份凭据。": Record<string, never>;
  "检测到自定义 CLAUDE_CONFIG_DIR；本次仅检查默认目录，自定义目录未纳入清理。": Record<string, never>;
  "检测到自定义 Claude 启动器，未删除或重装。": Record<string, never>;
  "检测到链接，未修改资料。": Record<string, never>;
  "检测失败": Record<string, never>;
  "检测并应用": Record<string, never>;
  "检测成功": Record<string, never>;
  "检测报告版本过旧或无法识别，请重新实测。": Record<string, never>;
  "检测未完成": Record<string, never>;
  "检测未通过": Record<string, never>;
  "检测机器出口": Record<string, never>;
  "检测结果已超过 10 分钟（已过时），请点击「重新实测」更新。": Record<string, never>;
  "检测结果无效，请重试。": Record<string, never>;
  "检测通过": Record<string, never>;
  "正在下载 Claude Code 官方安装器。": Record<string, never>;
  "正在保存当前身份选择。": Record<string, never>;
  "正在保存所选本地登录凭据。": Record<string, never>;
  "正在保存空身份状态。": Record<string, never>;
  "正在保存首选语言：{v0}。": { v0: I18nParamValue };
  "正在关闭定位；需要时请完成系统设置授权。": Record<string, never>;
  "正在删除": Record<string, never>;
  "正在卸载 Claude Code CLI。": Record<string, never>;
  "正在压缩暂存身份文件。": Record<string, never>;
  "正在发现文件、检查配置与钥匙串；凭据内容不进入日志。": Record<string, never>;
  "正在同步关联浏览器资料。": Record<string, never>;
  "正在回滚恢复先前的 Claude Code 原生程序。": Record<string, never>;
  "正在处理…": Record<string, never>;
  "正在完成压缩、认证加密与落盘。": Record<string, never>;
  "正在应用 {v0}，请完成系统管理员授权。": { v0: I18nParamValue };
  "正在恢复未完成的身份切换。": Record<string, never>;
  "正在恢复本地登录凭据。": Record<string, never>;
  "正在恢复身份文件。": Record<string, never>;
  "正在执行净室隔离与出口对齐。": Record<string, never>;
  "正在提交恢复后的身份选择。": Record<string, never>;
  "正在提交身份与浏览器选择。": Record<string, never>;
  "正在更新身份保险库与浏览器绑定。": Record<string, never>;
  "正在核对当前身份。": Record<string, never>;
  "正在核验 Claude Code CLI 版本。": Record<string, never>;
  "正在核验切换后的身份与隔离配置。": Record<string, never>;
  "正在核验当前浏览器的完整资料。": Record<string, never>;
  "正在检查当前身份文件。": Record<string, never>;
  "正在检查文件…": Record<string, never>;
  "正在检查默认 Claude 文件残留。": Record<string, never>;
  "正在正常退出关联浏览器。": Record<string, never>;
  "正在正常退出当前浏览器，CLI 保持运行。": Record<string, never>;
  "正在流式校验已加密身份归档。": Record<string, never>;
  "正在清理：{v0}": { v0: I18nParamValue };
  "正在清除当前本地登录凭据。": Record<string, never>;
  "正在清除待恢复工作区的登录凭据。": Record<string, never>;
  "正在清除所选工作区文件。": Record<string, never>;
  "正在清除所选本地登录凭据。": Record<string, never>;
  "正在直接删除所选本地身份数据。": Record<string, never>;
  "正在结束已识别的 Claude 进程。": Record<string, never>;
  "正在读取浏览器与网络…": Record<string, never>;
  "正在读取身份": Record<string, never>;
  "正在运行：": Record<string, never>;
  "正在重装 Claude Code CLI。": Record<string, never>;
  "正在验收待恢复的身份归档。": Record<string, never>;
  "正在验收未完成的目标归档。": Record<string, never>;
  "正在验收目标身份归档。": Record<string, never>;
  "正常退出浏览器": Record<string, never>;
  "每个身份使用独立网页资料和稳定指纹，切换时自动恢复。首次仍需登录网站。": Record<string, never>;
  "永久删除": Record<string, never>;
  "永久删除当前身份的全部本地浏览器资料，不创建备份。": Record<string, never>;
  "永久删除旧配置备份，避免其中残留账号与认证信息。": Record<string, never>;
  "永久删除此目录中的既有备份与旧清理记录，不保留恢复副本。": Record<string, never>;
  "永久删除这份暂存文件。当前工作区不受影响。": Record<string, never>;
  "没有需要恢复的身份事务。": Record<string, never>;
  "法国 · 巴黎": Record<string, never>;
  "活跃 Claude 会话（保存时将自动结束）": Record<string, never>;
  "活跃 Claude 会话（切换时将自动结束）": Record<string, never>;
  "浏览器与机器出口": Record<string, never>;
  "浏览器仍在启动，请刷新状态。": Record<string, never>;
  "浏览器仍在运行，请保存任务并关闭浏览器窗口。": Record<string, never>;
  "浏览器代理": Record<string, never>;
  "浏览器代理同步被中断，请刷新。": Record<string, never>;
  "浏览器保持关闭，请先恢复身份切换。": Record<string, never>;
  "浏览器出口检测：": Record<string, never>;
  "浏览器启动后立即退出，请检查引擎完整性。": Record<string, never>;
  "浏览器启动失败。": Record<string, never>;
  "浏览器实际版本": Record<string, never>;
  "浏览器已启动，等待起始页上报真实指纹与出口。": Record<string, never>;
  "浏览器操作": Record<string, never>;
  "浏览器操作正在进行。": Record<string, never>;
  "浏览器操作被中断。": Record<string, never>;
  "浏览器操作记录": Record<string, never>;
  "浏览器日志不可用。": Record<string, never>;
  "浏览器时区": Record<string, never>;
  "浏览器未运行": Record<string, never>;
  "浏览器正在使用资料，退出后再清理。": Record<string, never>;
  "浏览器正在运行：打开 Default 实测页，沿用当前进程参数，不改写正在使用的资料。": Record<string, never>;
  "浏览器版本": Record<string, never>;
  "浏览器环境": Record<string, never>;
  "浏览器绑定": Record<string, never>;
  "浏览器联动设置被中断，请刷新。": Record<string, never>;
  "浏览器诊断日志不可用。": Record<string, never>;
  "浏览器语言": Record<string, never>;
  "浏览器资料仍有未清理项目。": Record<string, never>;
  "浏览器资料删除失败。": Record<string, never>;
  "浏览器资料发生变化。": Record<string, never>;
  "浏览器资料发生变化，未执行重置。": Record<string, never>;
  "浏览器资料已与身份同步。": Record<string, never>;
  "浏览器资料选择已变化，请刷新后重试。": Record<string, never>;
  "浏览器资料选择无效。": Record<string, never>;
  "浏览器资料重置未完成；已删除 {v0}/{v1} 个项目，后续未执行。{v2}": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue };
  "浏览器起始页缺失。": Record<string, never>;
  "浏览器身份": Record<string, never>;
  "浏览器身份已变化，请重试。": Record<string, never>;
  "浏览器身份或代理配置已变化，请重试。": Record<string, never>;
  "浏览器配置损坏，未使用默认值覆盖。": Record<string, never>;
  "浏览环境": Record<string, never>;
  "深度扫描": Record<string, never>;
  "深度扫描被中断，请重试。": Record<string, never>;
  "深度重置当前浏览器": Record<string, never>;
  "添加新号 3 步法": Record<string, never>;
  "清理": Record<string, never>;
  "清理完成，未保留副本。": Record<string, never>;
  "清理快照已过期，请重新扫描。": Record<string, never>;
  "清理所选": Record<string, never>;
  "清理所选文件": Record<string, never>;
  "清理执行记录": Record<string, never>;
  "清理未完成": Record<string, never>;
  "清理未完成，请检查剩余文件。": Record<string, never>;
  "清理范围": Record<string, never>;
  "清空当前工作区": Record<string, never>;
  "清空站点数据": Record<string, never>;
  "清空站点数据会删除 Cookie 和会话，不留备份。": Record<string, never>;
  "清除本地登录数据库与网页状态；保留桌面配置、MCP 和其他个人文件。": Record<string, never>;
  "澳大利亚 · 悉尼": Record<string, never>;
  "点「新身份」归档旧号": Record<string, never>;
  "点击开始检测后，检查四个 Claude 服务域名的连通性。": Record<string, never>;
  "点击检测机器出口；配置代理不等于已核验。": Record<string, never>;
  "版本信息": Record<string, never>;
  "独立发行版": Record<string, never>;
  "独立浏览器": Record<string, never>;
  "独立资料与保险库目录": Record<string, never>;
  "琥珀金": Record<string, never>;
  "用受影响的账号登录 claude.ai，按页面指引申诉。": Record<string, never>;
  "用户目录已变化，请重新扫描。": Record<string, never>;
  "用量修正记录": Record<string, never>;
  "用量缓存": Record<string, never>;
  "用量记录": Record<string, never>;
  "电脑环境": Record<string, never>;
  "电脑设置记录": Record<string, never>;
  "界面语言": Record<string, never>;
  "留在工作区": Record<string, never>;
  "留空使用 TUN；指定代理须含端口。": Record<string, never>;
  "登录": Record<string, never>;
  "登录与本地标识": Record<string, never>;
  "登录与身份数据": Record<string, never>;
  "登录凭据 · {v0}": { v0: I18nParamValue };
  "登录凭据已变化，请重新扫描。": Record<string, never>;
  "登录状态、密码与密钥、书签、历史、扩展、设置和缓存将全部移除。": Record<string, never>;
  "登录随身份保存，其他资料由你选择保留或暂存。": Record<string, never>;
  "目录内的文件已经变化，请重新扫描。": Record<string, never>;
  "目录层级过深，已跳过 {v0}。": { v0: I18nParamValue };
  "目录快照不完整，请重新扫描。": Record<string, never>;
  "目录数量达到上限，未展开全部子目录。": Record<string, never>;
  "目录无法完整检查：{v0}：{v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "目录无法完整读取：{v0}：{v1}。请检查权限、退出 Claude 后重新扫描。": { v0: I18nParamValue; v1: I18nParamValue };
  "目标专属代理": Record<string, never>;
  "目标剩余额度": Record<string, never>;
  "目标地区": Record<string, never>;
  "目标地区网络出口": Record<string, never>;
  "目标时区": Record<string, never>;
  "目标时区与语言": Record<string, never>;
  "目标语言": Record<string, never>;
  "目标语言与系统区域": Record<string, never>;
  "目标身份": Record<string, never>;
  "目标身份归档已完整验收。": Record<string, never>;
  "目标：{v0}": { v0: I18nParamValue };
  "目标：{v0}；实际：{v1} · {v2} · {v3} · {v4}": { v0: I18nParamValue; v1: I18nParamValue; v2: I18nParamValue; v3: I18nParamValue; v4: I18nParamValue };
  "直接{v0}": { v0: I18nParamValue };
  "直接删除": Record<string, never>;
  "直接删除中断；请刷新检查剩余数据。": Record<string, never>;
  "直接删除后需重新登录；不读取或保留凭据正文。": Record<string, never>;
  "直接删除失败；此项目可能部分删除，请重新扫描。": Record<string, never>;
  "直接删除已存在的 Claude 备份，不保留恢复副本。": Record<string, never>;
  "直接删除当前身份": Record<string, never>;
  "直接删除未完成；部分数据可能已删除，请刷新检查。": Record<string, never>;
  "直接清理 {v0} 个项目，不保留副本。": { v0: I18nParamValue };
  "真实图形与字体": Record<string, never>;
  "真实设备与 CPU": Record<string, never>;
  "硬件渲染：{v0}；webdriver：{v1}": { v0: I18nParamValue; v1: I18nParamValue };
  "确认": Record<string, never>;
  "确认保存备份": Record<string, never>;
  "确认全清理": Record<string, never>;
  "确认恢复": Record<string, never>;
  "确认暂存并切换": Record<string, never>;
  "确认清理": Record<string, never>;
  "确认直接删除": Record<string, never>;
  "离线额度": Record<string, never>;
  "离线额度单写者引擎": Record<string, never>;
  "移除本地会话或历史；不会删除实际项目文件。": Record<string, never>;
  "稳定指纹种子": Record<string, never>;
  "空身份": Record<string, never>;
  "空身份状态已保存。": Record<string, never>;
  "空身份留出新的本地工作区；永久删除无法恢复。": Record<string, never>;
  "站点数据": Record<string, never>;
  "端口": Record<string, never>;
  "第一步：在「身份管理」点击右上角「新身份」，系统会自动加密归档旧号并切入全新隔离环境。": Record<string, never>;
  "第二步：在内置浏览器（确认环境实测全部通过后）登录已充值的 Claude 网页版账号。": Record<string, never>;
  "等待出口与防封探针实测结果。": Record<string, never>;
  "等待检测回传": Record<string, never>;
  "等待浏览器回报": Record<string, never>;
  "等待系统状态": Record<string, never>;
  "简体中文": Record<string, never>;
  "类型": Record<string, never>;
  "粘贴缓存": Record<string, never>;
  "系统": Record<string, never>;
  "系统代理": Record<string, never>;
  "系统代理已开启。此处仅检查，不改动现有 Clash 路由。": Record<string, never>;
  "系统可能要求授权、重启或重新登录。": Record<string, never>;
  "系统操作失败。": Record<string, never>;
  "系统操作被中断，请刷新当前状态。": Record<string, never>;
  "系统时区": Record<string, never>;
  "系统时区已核验。": Record<string, never>;
  "系统设置": Record<string, never>;
  "系统设置入口无效。": Record<string, never>;
  "系统语言": Record<string, never>;
  "系统语言与区域已应用并核验。": Record<string, never>;
  "系统返回了无法识别的数据。": Record<string, never>;
  "系统返回数据不完整。": Record<string, never>;
  "紧凑图标": Record<string, never>;
  "繁體中文": Record<string, never>;
  "组织检索达到时间或条目上限；未扫描全部文件。": Record<string, never>;
  "组织编号须为 8–100 位字母、数字、横线或下划线。": Record<string, never>;
  "经典布局": Record<string, never>;
  "经典斜纹": Record<string, never>;
  "结束 Claude 进程": Record<string, never>;
  "结束进程被中断，请刷新。": Record<string, never>;
  "结果": Record<string, never>;
  "结果回传成功 {v0}": { v0: I18nParamValue };
  "统计不完整": Record<string, never>;
  "绿色结果仅表示本次已测项目匹配；DNS 和 WebRTC 需另行检查。": Record<string, never>;
  "缓存与日志": Record<string, never>;
  "缓存中包含链接，已停止。": Record<string, never>;
  "网络环境": Record<string, never>;
  "网络诊断": Record<string, never>;
  "网络连接失败": Record<string, never>;
  "网页定位权限": Record<string, never>;
  "网页时区": Record<string, never>;
  "网页语言": Record<string, never>;
  "美国 · 洛杉矶": Record<string, never>;
  "美国 · 纽约": Record<string, never>;
  "美国英语与 en_US 区域已保存。": Record<string, never>;
  "翡翠绿": Record<string, never>;
  "联动浏览器": Record<string, never>;
  "自动化接口状态": Record<string, never>;
  "自动恢复未完成，原身份已暂存。": Record<string, never>;
  "自定义导航高亮、按钮焦点与状态徽章的主色调": Record<string, never>;
  "自定义环境": Record<string, never>;
  "自定义组合，未确定国家": Record<string, never>;
  "至少 ": Record<string, never>;
  "英国 · 伦敦": Record<string, never>;
  "解锁清理钥匙串": Record<string, never>;
  "警告：此操作不可撤销，不会创建新备份。": Record<string, never>;
  "认证": Record<string, never>;
  "设为默认浏览器": Record<string, never>;
  "设备平台 / 版本": Record<string, never>;
  "设备时区": Record<string, never>;
  "设置": Record<string, never>;
  "设置分类": Record<string, never>;
  "设置实际美国出口对应的时区，请完成系统管理员授权。": Record<string, never>;
  "该账号已移入封禁归档区；如需切入 CLI，请先在封禁归档区将其恢复为正常账号。": Record<string, never>;
  "该身份绑定的浏览器正在运行，请先退出浏览器后再同步代理。": Record<string, never>;
  "语言与区域": Record<string, never>;
  "语言与时区跟随机器": Record<string, never>;
  "语言列表纯净度": Record<string, never>;
  "语言或区域无效。": Record<string, never>;
  "语言或时区无效。": Record<string, never>;
  "语言无效。": Record<string, never>;
  "请先在主应用选择目标地区。": Record<string, never>;
  "请先恢复未完成的身份切换。": Record<string, never>;
  "请先扫描当前 Claude 文件残留。": Record<string, never>;
  "请先结束 Claude 进程，再切换身份。": Record<string, never>;
  "请先结束 Claude 进程，再重新扫描并清理文件残留。": Record<string, never>;
  "请在打开的 Windows 设置窗口中手动关闭定位权限。": Record<string, never>;
  "请求超时": Record<string, never>;
  "请选择支持的国家地区。": Record<string, never>;
  "请选择清理项目。": Record<string, never>;
  "读取中…": Record<string, never>;
  "账号与数据": Record<string, never>;
  "账号使用仍须遵守 Anthropic 的条款和支持地区要求。": Record<string, never>;
  "账号信息暂不可读": Record<string, never>;
  "账号信息未识别": Record<string, never>;
  "账号受限怎么办": Record<string, never>;
  "账号邮箱隐私打码": Record<string, never>;
  "资料路径无效。": Record<string, never>;
  "资源目录不可用。": Record<string, never>;
  "赤陶橙": Record<string, never>;
  "起始页会话未更新：{v0}": { v0: I18nParamValue };
  "起始页服务启动失败。": Record<string, never>;
  "起始页服务配置失败。": Record<string, never>;
  "跟随系统": Record<string, never>;
  "路径不在独立浏览资料内。": Record<string, never>;
  "路径已变化或超出当前用户范围。": Record<string, never>;
  "身份": Record<string, never>;
  "身份不存在。": Record<string, never>;
  "身份不属于当前电脑或归档版本无效。": Record<string, never>;
  "身份与浏览器选择已提交。": Record<string, never>;
  "身份保险库与浏览器绑定已更新。": Record<string, never>;
  "身份保险库无法定位。": Record<string, never>;
  "身份保险库无法读取。": Record<string, never>;
  "身份元数据无效。": Record<string, never>;
  "身份凭据无法处理。": Record<string, never>;
  "身份凭据格式不受支持，未修改凭据。": Record<string, never>;
  "身份切换": Record<string, never>;
  "身份切换中断；请使用恢复操作。": Record<string, never>;
  "身份切换完成。": Record<string, never>;
  "身份列表读取被中断。": Record<string, never>;
  "身份删除事务尚未完成，请重新打开身份面板。": Record<string, never>;
  "身份压缩格式无效。": Record<string, never>;
  "身份名称": Record<string, never>;
  "身份名称保存被中断。": Record<string, never>;
  "身份名称需要 1–64 个字符。": Record<string, never>;
  "身份备份中断，请重试。": Record<string, never>;
  "身份密钥无效。": Record<string, never>;
  "身份密钥缺失；不能创建新密钥覆盖已有身份。": Record<string, never>;
  "身份已从目录移除，但暂存文件回收失败；请重新打开面板。": Record<string, never>;
  "身份已删除，关联浏览器资料未完全删除，请检查。": Record<string, never>;
  "身份已联动": Record<string, never>;
  "身份归档不完整。": Record<string, never>;
  "身份归档包含链接或特殊文件。": Record<string, never>;
  "身份归档成员无效。": Record<string, never>;
  "身份归档无法验证，未修改当前身份。": Record<string, never>;
  "身份归档编号无效。": Record<string, never>;
  "身份归档读写或验证失败；请保留暂存文件并重试。": Record<string, never>;
  "身份归档超过安全资源上限。": Record<string, never>;
  "身份待同步": Record<string, never>;
  "身份待核对": Record<string, never>;
  "身份恢复位置已有数据；请使用恢复操作。": Record<string, never>;
  "身份摘要无法保存。": Record<string, never>;
  "身份操作正在进行，请稍后重试。": Record<string, never>;
  "身份操作记录": Record<string, never>;
  "身份数据发生变化；未修改身份。": Record<string, never>;
  "身份数据发生变化；未切换身份。": Record<string, never>;
  "身份数据库无法读写；未提交身份切换。": Record<string, never>;
  "身份数据无法完整读取；未修改任何数据。": Record<string, never>;
  "身份文件不属于当前用户。": Record<string, never>;
  "身份文件已写入压缩流。": Record<string, never>;
  "身份文件无法读取。": Record<string, never>;
  "身份暂存": Record<string, never>;
  "身份未修改，正在撤销切换记录。": Record<string, never>;
  "身份源文件已完整复核，正在落盘归档。": Record<string, never>;
  "身份状态刷新失败，请重新检查。": Record<string, never>;
  "身份状态已保存，浏览器未能重开；请重试打开浏览器。": Record<string, never>;
  "身份目录版本较新，请更新应用。": Record<string, never>;
  "身份策略无法读取。": Record<string, never>;
  "身份管理": Record<string, never>;
  "身份编号无效。": Record<string, never>;
  "身份账号索引无法读取。": Record<string, never>;
  "身份路径包含链接或特殊文件。": Record<string, never>;
  "身份路径无效。": Record<string, never>;
  "身份路径无法检查。": Record<string, never>;
  "身份路径超出允许范围。": Record<string, never>;
  "身份配置不是对象。": Record<string, never>;
  "身份配置不是有效 JSON。": Record<string, never>;
  "身份配置无法保存。": Record<string, never>;
  "身份配置无法读取。": Record<string, never>;
  "软件设置": Record<string, never>;
  "运营商信息或机房分类不足，结果未知": Record<string, never>;
  "运营商未知": Record<string, never>;
  "运行中": Record<string, never>;
  "运行中的关联浏览器会自动重开，未启动则保持关闭；请先保存网页任务。": Record<string, never>;
  "运行中的浏览器会自动重开，未启动则保持关闭；请先保存网页任务。": Record<string, never>;
  "返回本页面点击「刷新」与「保存备份」即可随时一键切号。": Record<string, never>;
  "进程操作记录": Record<string, never>;
  "进程检查": Record<string, never>;
  "进程检查被中断。": Record<string, never>;
  "远端组织设置缓存": Record<string, never>;
  "连接": Record<string, never>;
  "连接失败或代理阻断": Record<string, never>;
  "连接对端不是公网出口 IP；检测成功不代表账号可用。": Record<string, never>;
  "连接对端，不代表出口 IP": Record<string, never>;
  "连接正常": Record<string, never>;
  "退出": Record<string, never>;
  "退出文件凭据登录。凭据内容不会显示。": Record<string, never>;
  "选入异常登录项": Record<string, never>;
  "选择界面的显示语言，切换后立即生效，不改变电脑系统区域设置": Record<string, never>;
  "逐项检测结果": Record<string, never>;
  "逐项清理": Record<string, never>;
  "通用": Record<string, never>;
  "通用浏览器资料": Record<string, never>;
  "逻辑 CPU": Record<string, never>;
  "部分检测未返回结果，请重试。": Record<string, never>;
  "部分系统设置未能核验，请查看电脑设置。": Record<string, never>;
  "部分路径未能检查，请查看扫描提示。": Record<string, never>;
  "部分防封探针异常": Record<string, never>;
  "配置不是有效 JSON，拒绝修改。": Record<string, never>;
  "配置保存失败。": Record<string, never>;
  "配置写入失败。": Record<string, never>;
  "配置权限设置失败。": Record<string, never>;
  "配置残留 · {v0}": { v0: I18nParamValue };
  "配置目录无效。": Record<string, never>;
  "配置编码失败。": Record<string, never>;
  "配置过大或类型不正确：{v0}": { v0: I18nParamValue };
  "配置键发生变化，请重新扫描。": Record<string, never>;
  "配置顶层必须是 JSON 对象。": Record<string, never>;
  "重命名": Record<string, never>;
  "重命名身份": Record<string, never>;
  "重新实测": Record<string, never>;
  "重新打开实测页": Record<string, never>;
  "重新检查": Record<string, never>;
  "重新检测": Record<string, never>;
  "重置桌面端登录和本地状态；服务器上的对话不会被删除。": Record<string, never>;
  "重装 Claude Code CLI": Record<string, never>;
  "钥匙串删除失败": Record<string, never>;
  "钥匙串授权被中断。": Record<string, never>;
  "防封特征与出口纯净度": Record<string, never>;
  "降低页面淡入、工牌悬浮倾斜、弹层过渡与弹簧滚动，仅保留必要加载反馈": Record<string, never>;
  "隐藏邮箱中间字符（如 stu***@example.com），方便录制演示或截图分享": Record<string, never>;
  "需要打开浏览器实测出口。": Record<string, never>;
  "需要管理员授权。": Record<string, never>;
  "需要辅助功能权限，或在系统设置中手动关闭。": Record<string, never>;
  "需重新登录": Record<string, never>;
  "韩国 · 首尔": Record<string, never>;
  "项目已变化，请重新扫描。": Record<string, never>;
  "项目记录": Record<string, never>;
  "额度显示": Record<string, never>;
  "额度来自本地记录与最近一次服务端快照，可能延迟。": Record<string, never>;
  "风控环境读取被中断。": Record<string, never>;
  "风控验证": Record<string, never>;
  "首选语言与区域已保存；安装所需语言包并注销、重新登录后再核验显示语言。": Record<string, never>;
  "首选语言与地区格式已保存，部分应用需重启或注销。": Record<string, never>;
  "香港": Record<string, never>;
  "验证身份归档": Record<string, never>;
  "默认创建新资料，现有资料不会删除。资料隔离不会改变出口 IP。": Record<string, never>;
  "默认已开启智能无感接力：切换账号时自动保留对话历史（支持 claude --resume 续接）、项目、MCP 与 Skills，仅自动清理遥测缓存与日志。非特殊排障无需改动。": Record<string, never>;
}

export type I18nKey = keyof I18nParams;

export type I18nKeyWithParams =
  | "Canvas #{v0} · OfflineAudioContext {v1}Hz 正常"
  | "Claude-Local Browser未随宿主启动：{v0}"
  | "IDC 机房 ({v0})"
  | "ISP 原生特征 ({v0})"
  | "browser.currentBrowserIdentity"
  | "browser.currentCliIdentity"
  | "browser.currentWarmingIdentity"
  | "browser.killSwitch.affectedSlots"
  | "browser.killSwitch.reasonCountryDrift"
  | "browser.observationTitle"
  | "browser.openedAllAccountUsage"
  | "browser.openingUsageProgress"
  | "browserSafety.cliProxyMismatch"
  | "browserSafety.nativeGraphicsMultiBoundHint"
  | "browserSafety.reportRetained"
  | "browserSafety.reportStale"
  | "browserSafety.staleResult"
  | "browserVerify.crossContext.mismatchLine"
  | "browserVerify.crossContext.orientationGeometryMismatch"
  | "browserVerify.crossContext.panelFailedSummary"
  | "browserVerify.crossContext.panelSummary"
  | "browserVerify.crossContext.tamperDetected"
  | "browserVerify.probeElapsed"
  | "cli.versions"
  | "identities.ban.movedFeedback"
  | "identities.ban.noteSavedFeedback"
  | "identities.ban.restoredFeedback"
  | "identities.ban.sectionTitle"
  | "identities.bgDaemonContinuityDesc"
  | "identities.childShellsWarnTitle"
  | "identities.copiedResumeCmd"
  | "identities.copyResumeCmdBtn"
  | "identities.handoffSpec.browserBinding"
  | "identities.handoffSpec.cliProxy"
  | "identities.handoffSpec.fingerprint"
  | "identities.handoffSpec.identity"
  | "identities.handoffSpec.plan"
  | "identities.switchBestTooltip"
  | "identities.warming.mismatchBody"
  | "identities.warming.regionDriftShort"
  | "identities.warming.regionDriftTitle"
  | "identity.count"
  | "identityCard.browserDatePreservedHint"
  | "identityCard.browserResetsPreservedHint"
  | "identityCard.expiryDialogTitle"
  | "identityCard.expiryExpiredTooltip"
  | "identityCard.expirySoonTooltip"
  | "identityCard.expiryTooltip"
  | "identityCard.expiryTooltipWithRecharge"
  | "identityCard.manualResetsCount"
  | "identityCard.planManualActive"
  | "identityCard.rechargedNote"
  | "identityCard.renewalTooltip"
  | "identityCard.resetInferredElapsed"
  | "identityCard.statusCliRunningCount"
  | "identitySearch.age.days"
  | "identitySearch.age.hours"
  | "identitySearch.age.minutes"
  | "localEdition.version"
  | "logs.kpiAvgCost"
  | "logs.kpiAvgTokens"
  | "logs.kpiCacheSaved"
  | "logs.kpiTimedCount"
  | "logs.pageInfo"
  | "logs.rangeInfo"
  | "logs.sessionFilterActive"
  | "logs.toolsBadge"
  | "logs.tzSystem"
  | "logs.unattributedChip"
  | "logs.unattributedOption"
  | "macOS {v0} / {v1} 核"
  | "macOS 钥匙串 / {v0}"
  | "monitor.awaitingResetShort"
  | "monitor.compactNextRelay"
  | "monitor.paceTickTooltip"
  | "monitor.paceTickTooltipNoProj"
  | "network.multiPortCommonPort"
  | "network.multiPortDuplicateGroup"
  | "network.multiPortDuplicatePort"
  | "network.multiPortImported"
  | "quick.failedChecks"
  | "quick.poolReadyShort"
  | "quick.savedCount"
  | "quota.burnEtaHitsBeforeReset"
  | "quota.burnEtaSafeUntilReset"
  | "quota.fable7dValue"
  | "quota.manualResetsExpiringSoon"
  | "quota.paceBaseline"
  | "quota.paceChipAhead"
  | "quota.paceTickLabel"
  | "quota.refreshTokenExpiringSoon"
  | "quotaOnline.batchCancelled"
  | "quotaOnline.batchClause.auth"
  | "quotaOnline.batchClause.cached"
  | "quotaOnline.batchClause.cooldown"
  | "quotaOnline.batchClause.failed"
  | "quotaOnline.batchClause.remaining"
  | "quotaOnline.batchClause.success"
  | "quotaOnline.batchComplete"
  | "quotaOnline.batchDeadlineExceeded"
  | "quotaOnline.batchProgress"
  | "quotaOnline.connectionQueueHint"
  | "quotaOnline.queryingCount"
  | "quotaOnline.retryPending"
  | "quotaOnline.status.cooldownWithTime"
  | "quotaOnline.status.rateLimitedWithTime"
  | "quotaOnline.taskDeadline"
  | "quotaOnline.taskRemaining"
  | "quotaOnline.taskRunning"
  | "quotaOnline.unverifiedTargets"
  | "relay.applyActiveCliBtn"
  | "relay.applyActiveCliLabel"
  | "relay.browserSlotAdoptBtn"
  | "relay.browserSlotLabel"
  | "relay.browserSlotMismatchHint"
  | "relay.browserSlotSyncWithPortBtn"
  | "relay.copiedRelayCmd"
  | "relay.handoffForkSharedExitBlocked"
  | "relay.lockBrowserProxiesBtn"
  | "relay.lockBrowserProxiesHint"
  | "relay.paceAheadBadge"
  | "relay.paceSafeBadge"
  | "relay.proxyCustomPill"
  | "relay.proxyInheritedPill"
  | "relay.reason.awaitingManualReset"
  | "relay.reason.leastUsed"
  | "relay.reason.ordered"
  | "relay.reason.resetHarvest"
  | "relay.reason.rotate"
  | "relay.reason.smart"
  | "relay.recommendHarvestChip"
  | "relay.relaySwitchNow"
  | "relay.resetCardBadge"
  | "relay.resetCardExpiringTitle"
  | "relay.sameExitClusterHint"
  | "relay.sameExitMultiClusterHint"
  | "relay.slotLiveCount"
  | "relay.thresholdDesc"
  | "relay.verifyResetConfirmed"
  | "relay.verifyResetConfirmedDropOnly"
  | "relay.verifyResetPending"
  | "risk.check.browserDnsLock.okDedicated"
  | "risk.check.browserDnsLock.okSocks"
  | "risk.check.browserDnsLock.warnHttpScheme"
  | "risk.check.claudeExit.fail"
  | "risk.check.claudeExit.ok"
  | "risk.check.claudeExit.targetMismatch"
  | "risk.check.exitIspKind.failBroadcast"
  | "risk.check.exitIspKind.failDirtySubnet"
  | "risk.check.exitIspKind.failHosting"
  | "risk.check.exitIspKind.failNonResidential"
  | "risk.check.exitIspKind.failRirMismatch"
  | "risk.check.exitIspKind.okIsp"
  | "risk.check.exitIspKind.unknown"
  | "risk.check.exitIspKind.unknownUnverified"
  | "risk.check.kycRoutingRules.exposedListenerPorts"
  | "risk.check.kycRoutingRules.okFull"
  | "risk.check.kycRoutingRules.sharedListenerTargets"
  | "risk.check.kycRoutingRules.udpListenerPorts"
  | "risk.check.kycRoutingRules.warnIncompleteRules"
  | "risk.check.mihomoDnsLeak.dnsResolverLeaked"
  | "risk.check.mihomoDnsLeak.unlistedMismatch"
  | "risk.check.personaConsistency.countryMismatch"
  | "risk.check.personaConsistency.ipDiffSameCountry"
  | "risk.check.personaConsistency.ok"
  | "risk.check.personaConsistency.unreachable"
  | "risk.checklist.progress"
  | "risk.checklist.step1Desc"
  | "risk.checklist.step4Desc"
  | "risk.cliSecurity.mcpProjectSupplyChain"
  | "risk.cliSecurity.mcpWarn"
  | "risk.cliSecurity.projectProxyConflictsWarn"
  | "risk.cliSecurity.projectSupplyChainWarn"
  | "risk.group.probeProgress"
  | "risk.group.staticProgress"
  | "risk.panoramic.dnsResolverFallback"
  | "risk.panoramic.dnsResolverLeaked"
  | "risk.panoramic.dnsResolverOk"
  | "risk.panoramic.sameExitIp"
  | "risk.panoramic.sameExitSubnet"
  | "risk.panoramic.slotAuditsOmitted"
  | "risk.panoramic.slotAuditsTitle"
  | "risk.panoramic.slotLabelCli"
  | "risk.panoramic.slotLabelCliBrowser"
  | "risk.panoramic.slotLabelWarming"
  | "risk.panoramic.slotStatusRisk"
  | "usage.avgCostPerRequest"
  | "usage.avgTokensPerRequest"
  | "usage.cacheReadSub"
  | "usage.cacheReuseRatioSub"
  | "usage.costCacheSub"
  | "usage.costOutputSub"
  | "usage.costTooltipBreakdown"
  | "usage.earlyLogsScopeNote"
  | "usage.effortCost"
  | "usage.hourRange"
  | "usage.outputDailyAvg"
  | "usage.outputHourlyAvg"
  | "usage.pacePeakCostSub"
  | "usage.pageInfo"
  | "usage.peakCostSub"
  | "usage.peakPeriodBadge"
  | "usage.responseCount"
  | "usage.roiBadge"
  | "usage.roiPeriodTooltip"
  | "usage.roiTooltip"
  | "usage.sessionEfficiencyTooltip"
  | "usage.sessionOutputSub"
  | "usage.sessionTurnsSub"
  | "usage.sortColumn"
  | "usage.trackingSince"
  | "usage.updated"
  | "wakeup.lastAttemptAt"
  | "wakeup.nextPlanAt"
  | "wakeup.retryIn"
  | "wakeup.skippedBannedNote"
  | "wakeup.streakBadge"
  | "wakeup.waitHoursMinutes"
  | "wakeup.waitMinutesSeconds"
  | "wakeup.wakeAllIdle"
  | "wakeup.wokenBatchSuccess"
  | "warming.count"
  | "warming.day"
  | "warming.handoffSpec.card"
  | "warming.handoffSpec.expiry"
  | "warming.handoffSpec.region"
  | "warming.handoffSpec.seedSlot"
  | "warming.moreActions"
  | "{error} 已保留原浏览器选择；浏览器窗口未自动重开，CLI 身份未改变。"
  | "{error} 当前已选择 CLI 浏览器，未能正常关闭新窗口；原浏览器未自动重开，CLI 身份未改变。"
  | "{error} 浏览器启动保护恢复未完成，请刷新后重试；CLI 身份未改变。"
  | "{error} 浏览器恢复未完成，请刷新当前选择；原窗口未自动重开，CLI 身份未改变。"
  | "{v0} (Intl 与时钟一致)"
  | "{v0} (Intl 正常)"
  | "{v0} vs 本地偏移冲突"
  | "{v0} vs 本地时钟冲突"
  | "{v0} · 可在电脑设置中修改。"
  | "{v0} 个文件"
  | "{v0} 临时备份资料未能完全清理；源保险库未修改。"
  | "{v0} 删除失败；已处理 {v1} 项，后续未执行。"
  | "{v0} 原身份已暂存，请使用恢复操作。"
  | "{v0} 已恢复切换前的身份。"
  | "{v0} 序列"
  | "{v0} 条扫描提示"
  | "{v0} 项 · {v1}"
  | "{v0}：{v1} 余下项目未执行。"
  | "{v0}：{v1}（OSStatus {v2}）"
  | "{v0}：包含复合赋值或外部配置引用，未自动展开或改写这些内容。"
  | "上次检测的机器出口：{v0}"
  | "仅 {v0} 系"
  | "出口属性：{v0}；探针：{v1}"
  | "出口检测未完成（{v0}）。请检查 TUN/代理连接后重试。"
  | "发现变量：{v0}。清理启动文件后，请重开终端。"
  | "客户端提示或屏幕异常：{v0}"
  | "已发现 {v0} 个可选项目。"
  | "已发现 {v0} 个文件残留项目。"
  | "已处理 {v0} 项；部分完成，请检查失败记录。"
  | "已暂存 {v0}。"
  | "已检查 {v0} 个目录。"
  | "已清理 {v0} 项。"
  | "已清理 {v0}/{v1} 项；{v2}。"
  | "已清理：{v0}"
  | "已结束 {v0} 个 Claude 进程，可以清理。"
  | "已跳过链接、其他用户或特殊路径：{v0}"
  | "已连接 Claude-Local{v0}"
  | "已连接 · 回报 {v0}"
  | "已选 {v0} 项"
  | "已通过 {v0} / {v1} 项"
  | "引擎：{v0}；实测：{v1}"
  | "文件夹扫描完成：发现 {v0} 个 Claude 清理项目。"
  | "无 STUN 的短时本地候选观察；不覆盖 DNS 或公网 STUN：{v0}"
  | "无法检查 {v0}。"
  | "无法结束 Claude 进程 {v0}。"
  | "时区已修改；{v0}"
  | "时区已核验。{v0}"
  | "本机：{platform} {v0} · {v1} 核；网页上报：{v2} · {v3} 核"
  | "本机：{v0}；浏览器：{v1}；出口：{v2}"
  | "机器定位：{v0}；网页权限：{v1}"
  | "机器：{v0} / {v1}；浏览器：{v2}"
  | "检出候选 IP：{v0}"
  | "正在保存首选语言：{v0}。"
  | "正在应用 {v0}，请完成系统管理员授权。"
  | "正在清理：{v0}"
  | "浏览器资料重置未完成；已删除 {v0}/{v1} 个项目，后续未执行。{v2}"
  | "登录凭据 · {v0}"
  | "目录层级过深，已跳过 {v0}。"
  | "目录无法完整检查：{v0}：{v1}"
  | "目录无法完整读取：{v0}：{v1}。请检查权限、退出 Claude 后重新扫描。"
  | "目标：{v0}"
  | "目标：{v0}；实际：{v1} · {v2} · {v3} · {v4}"
  | "直接{v0}"
  | "直接清理 {v0} 个项目，不保留副本。"
  | "硬件渲染：{v0}；webdriver：{v1}"
  | "结果回传成功 {v0}"
  | "起始页会话未更新：{v0}"
  | "配置残留 · {v0}"
  | "配置过大或类型不正确：{v0}";

export type I18nKeyNoParams = Exclude<I18nKey, I18nKeyWithParams>;

export declare const I18N_KEY_COUNT: 2729;
export declare const I18N_KEY_WITH_PARAMS_COUNT: 297;
export declare const I18N_KEY_NO_PARAMS_COUNT: 2432;
