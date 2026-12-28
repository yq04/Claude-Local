/**
 * [INPUT]: 跨平台虚构宿主上下文、网页观测与跨上下文探针快照（Window/Worker/SharedWorker/ServiceWorker/Iframe）。
 * [OUTPUT]: 红/黄/绿状态、失败原因、断连/未知值、目标时区变化、深度防封指标、9 维跨上下文一致性 / 防篡改 / UTF-8 有界截断回归，以及仅限致命泄露（TUN/受限国/跨国）的断路器判定与迁移阻断原因过滤回归。
 * [POS]: 真实页面与纯核验模型的契约测试，不调用原生权限或外部服务。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {test,expect} from 'bun:test';
import {
  evaluateCrossContextConsistency,
  REQUIRED_CHECK_IDS,
  truncateUtf8Bytes,
  verifyBrowser,
} from './browser-verification';
import {
  filterBlockingMigrationReasons,
  isFatalKillSwitchAlert,
} from './browser-model';
import type {
  BrowserContext,
  CrossContextProbeRecord,
  CrossContextSnapshot,
  KillSwitchState,
  Report,
} from './browser-model';
const context:BrowserContext={ui_language:'zh',exit_services:[],region:{id:'us-la',label:'LA',country:'US',language:'en-US',locale:'en_US',timezone:'America/Los_Angeles'},config:{seed:1,proxy:'',follow_machine:false,language:'en-US',timezone:'America/Los_Angeles',native_graphics:true},machine:{platform:'windows',version:'10.0.26100',cores:8,timezone:'America/Los_Angeles',languages:['en-US'],locale:'en_US',locale_country:'US',location_enabled:false,timezones:[]},engine_version:'148.0.7778.215'};
const report:Report={schema_version:1,language:'en-US',languages:['en-US'],timezone:'America/Los_Angeles',platform:'Win32',platform_version:'10.0.26100',cores:8,user_agent:'fixture',browser_version:'148.0.7778.215',geolocation:'denied',exit:{ip:'203.0.113.1',country:'US',city:'LA',timezone:'America/Los_Angeles',isp:'Comcast Cable',asn:'AS7922',hosting:false},error:'',webrtc_ok:true,webrtc_detail:'local candidates observed',webdriver:false,graphics_ok:true,webgl_renderer:'WebGL device',tz_offset_ok:true,tz_offset_detail:'offset available',media_fingerprint_ok:true,media_fingerprint_detail:'Canvas + AudioContext capability',client_hints_ok:true,client_hints_detail:'desktop hints'};
test('只有全部实测匹配且回传连接有效时才变绿，重测立即变黄',()=>{
 expect(verifyBrowser(context,report,true,'',false).phase).toBe('passed');
 expect(verifyBrowser(context,report,true,'',true).phase).toBe('checking');
 expect(verifyBrowser(context,report,false,'',false).phase).toBe('failed');
 expect(verifyBrowser(context,report,true,'report failed',false).problems).toContain('report failed');
 expect(verifyBrowser(null,null,false,'',false).phase).toBe('failed');
});
test('所有失败都有具体值或原因，未知出口与定位不能显示成功',()=>{
 const result=verifyBrowser({...context,machine:{...context.machine,location_enabled:null}},{...report,cores:4,exit:null,error:'HTTP 429'},true,'',false);
 expect(result.phase).toBe('failed');expect(result.problems).toContain('HTTP 429');
 expect(result.failures.find(row=>row.label==='逻辑 CPU')).toMatchObject({actual:'4',expected:'8'});
 expect(result.failures.find(row=>row.label==='本机定位')?.actual).toBe('尚未核验');
 expect(verifyBrowser({...context,config:{...context.config,timezone:'America/New_York'}},report,true,'',false).phase).toBe('failed');
 for(const [platform,value] of [['macos','MacIntel'],['linux','Linux x86_64']] as const){
  const ctx={...context,machine:{...context.machine,platform}};
  const observed={...report,platform:value};
  expect(verifyBrowser(ctx,observed,true,'',false).phase).toBe('passed');
 }
});

test('跟随机器按有效区域识别台湾并保留简体偏好，不放过实际冲突',()=>{
 const ctx:BrowserContext={...context,region:{id:'tw',label:'Taipei',country:'TW',language:'zh-Hant',locale:'zh_TW',timezone:'Asia/Taipei'},config:{...context.config,follow_machine:true},machine:{...context.machine,timezone:'Asia/Taipei',languages:['zh-Hans-TW','zh-Hant-TW'],locale:'zh_CN@rg=twzzzz',locale_country:'TW'}};
 const observed:Report={...report,language:'zh-Hans-TW',languages:['zh-Hans-TW','zh'],timezone:'Asia/Taipei',exit:{...report.exit!,country:'TW',timezone:'Asia/Taipei'}};
 expect(verifyBrowser(ctx,observed,true,'',false).phase).toBe('passed');
 const scriptMismatch=verifyBrowser(ctx,{...observed,language:'zh-Hant-TW'},true,'',false);
 expect(scriptMismatch.failures.find(row=>row.label==='网页语言')).toMatchObject({ok:false,expected:'zh-Hans-TW'});
 expect(verifyBrowser(ctx,{...observed,exit:{...observed.exit!,country:'CN'}},true,'',false).failures.find(row=>row.label==='出口国家')?.ok).toBe(false);
 expect(verifyBrowser({...ctx,machine:{...ctx.machine,locale_country:'CN'}},observed,true,'',false).failures.find(row=>row.label==='本机区域')?.ok).toBe(false);
 expect(verifyBrowser({...ctx,machine:{...ctx.machine,location_enabled:true}},observed,true,'',false).failures.find(row=>row.label==='本机定位')?.ok).toBe(false);
});
test('目标未知和未读到有效区域保持待测，不能冒充已知冲突或通过',()=>{
 const result=verifyBrowser({...context,region:null},report,true,'',false);
 expect(result.phase).toBe('failed');
 expect(result.checks.find(row=>row.label==='出口国家')?.ok).toBeNull();
 expect(result.checks.find(row=>row.label==='本机区域')?.ok).toBeNull();
 expect(result.checks.find(row=>row.label==='网页语言')?.ok).toBe(true);
 expect(verifyBrowser({...context,machine:{...context.machine,locale_country:''}},report,true,'',false).checks.find(row=>row.label==='本机区域')?.ok).toBeNull();
});
test('手动预设继续检查所选脚本；跟随机器保留原有 en 到 en-US 归一化',()=>{
 const ctx={...context,config:{...context.config,follow_machine:true},machine:{...context.machine,languages:['en']}};
 expect(verifyBrowser(ctx,report,true,'',false).phase).toBe('passed');
 const manual={...context,config:{...context.config,language:'zh-Hant'},machine:{...context.machine,languages:['zh-Hans-TW']}};
 expect(verifyBrowser(manual,{...report,language:'zh-Hans-TW'},true,'',false).checks.find(row=>row.label==='网页语言')?.ok).toBe(false);
});

test('检测结果超过 10 分钟自动判定过时，要求手动重新检测', () => {
 const fresh = Date.now() - 2 * 60 * 1000;
 expect(verifyBrowser(context, report, true, '', false, fresh).phase).toBe('passed');
 const stale = Date.now() - 11 * 60 * 1000;
 const result = verifyBrowser(context, report, true, '', false, stale);
 expect(result.phase).toBe('failed');
 expect(result.problems.some(p => p.includes('10 分钟'))).toBe(true);
});

test('深度防封核验拦截高危 IDC 机房出口、次选中文残留、WebRTC 泄漏、webdriver 暴露与软件渲染', () => {
 const cleanDeep: Report = {
  schema_version: 1,
  ...report,
  languages: ['en-US', 'en'],
  exit: {...report.exit!, isp: 'Comcast Cable', asn: 'AS7922', hosting: false},
  webrtc_ok: true,
  webdriver: false,
  graphics_ok: true,
  webgl_renderer: 'ANGLE (NVIDIA, NVIDIA GeForce RTX 4080 Direct3D11)',
  tz_offset_ok: true,
  tz_offset_detail: 'GMT-7 · Intl 与系统时钟一致',
  media_fingerprint_ok: true,
  media_fingerprint_detail: 'Canvas 2D 正常 · 48000Hz',
  client_hints_ok: true,
  client_hints_detail: '1920×1080 · 24-bit · Desktop',
 };
 expect(verifyBrowser(context, cleanDeep, true, '', false).phase).toBe('passed');
 expect(verifyBrowser(context, cleanDeep, true, '', false).checks.length).toBe(REQUIRED_CHECK_IDS.length);

 const idcReport: Report = {...cleanDeep, exit: {...cleanDeep.exit!, isp: 'Choopa, LLC / Vultr', asn: 'AS20473'}};
 expect(verifyBrowser(context, idcReport, true, '', false).failures.find(row => row.label === '出口 IP 属性')?.ok).toBe(false);

 const zhLeakReport: Report = {...cleanDeep, languages: ['en-US', 'zh-CN']};
 expect(verifyBrowser(context, zhLeakReport, true, '', false).failures.find(row => row.label === '语言列表纯净度')?.ok).toBe(false);

 const webrtcLeakReport: Report = {...cleanDeep, webrtc_ok: false, webrtc_detail: '检出公网候选 IP 198.51.100.8'};
 expect(verifyBrowser(context, webrtcLeakReport, true, '', false).failures.find(row => row.id === 'probe.webrtc')?.ok).toBe(false);

 const webdriverReport: Report = {...cleanDeep, webdriver: true};
 expect(verifyBrowser(context, webdriverReport, true, '', false).failures.find(row => row.id === 'probe.webdriver')?.ok).toBe(false);

 const swiftshaderReport: Report = {...cleanDeep, graphics_ok: false, webgl_renderer: 'Google SwiftShader'};
 expect(verifyBrowser(context, swiftshaderReport, true, '', false).failures.find(row => row.id === 'probe.graphics')?.ok).toBe(false);

 const tzSpoofReport: Report = {...cleanDeep, tz_offset_ok: false, tz_offset_detail: 'GMT-7 vs 本地偏移冲突'};
 expect(verifyBrowser(context, tzSpoofReport, true, '', false).failures.find(row => row.id === 'probe.tz-offset')?.ok).toBe(false);

 const canvasTamperReport: Report = {...cleanDeep, media_fingerprint_ok: false, media_fingerprint_detail: 'Canvas 2D 空白或被阻断'};
 expect(verifyBrowser(context, canvasTamperReport, true, '', false).failures.find(row => row.id === 'probe.canvas-audio')?.ok).toBe(false);

 const clientHintsReport: Report = {...cleanDeep, client_hints_ok: false, client_hints_detail: 'UA-CH 移动设备特征冲突'};
 expect(verifyBrowser(context, clientHintsReport, true, '', false).failures.find(row => row.id === 'probe.client-hints')?.ok).toBe(false);
});

test('fixed required IDs block missing, legacy, and unknown results while full current reports pass',()=>{
 const full=verifyBrowser(context,report,true,'',false);
 expect(full.phase).toBe('passed');
 expect(full.checks).toHaveLength(REQUIRED_CHECK_IDS.length);
 const missing=verifyBrowser(context,{...report,client_hints_ok:undefined,client_hints_detail:undefined},true,'',false);
 expect(missing.phase).toBe('incomplete');
 expect(missing.checks.find(x=>x.id==='probe.client-hints')?.ok).toBeNull();
 const old=verifyBrowser(context,{...report,schema_version:undefined},true,'',false);
 expect(old.phase).toBe('failed');
 expect(old.checks.find(x=>x.id==='probe.webrtc')?.ok).toBeNull();
 const unknownIsp=verifyBrowser(context,{...report,exit:{...report.exit!,hosting:undefined,asn:undefined,isp:'Unlisted carrier'}},true,'',false);
 expect(unknownIsp.phase).toBe('incomplete');
 expect(unknownIsp.checks.find(x=>x.id==='exit.provider')?.ok).toBeNull();
 const noProbes=verifyBrowser(context,{...report,webrtc_ok:undefined,webdriver:undefined,graphics_ok:undefined,tz_offset_ok:undefined,media_fingerprint_ok:undefined,client_hints_ok:undefined},true,'',false);
 expect(noProbes.phase).toBe('incomplete');
 expect(noProbes.checks.filter(x=>x.id.startsWith('probe.')).every(x=>x.ok===null)).toBe(true);
});

test('20 checks with 18 passed and 2 unknown produces incomplete neutral phase without turning green or red', () => {
 const userScenario = verifyBrowser(context, {
  ...report,
  exit: {...report.exit!, hosting: undefined, asn: undefined, isp: 'Unknown ISP'},
  webrtc_ok: null,
  webrtc_detail: '候选收集未完成或接口失败，结果未知',
 }, true, '', false);
 expect(userScenario.phase).toBe('incomplete');
 expect(userScenario.problems).toHaveLength(0);
 expect(userScenario.checks).toHaveLength(20);
 expect(userScenario.checks.filter(c => c.ok === true)).toHaveLength(18);
 expect(userScenario.checks.filter(c => c.ok === null)).toHaveLength(2);
 expect(userScenario.checks.filter(c => c.ok === false)).toHaveLength(0);
 const realFail = verifyBrowser(context, {
  ...report,
  cores: 4,
  exit: {...report.exit!, hosting: undefined, asn: undefined, isp: 'Unknown ISP'},
  webrtc_ok: null,
  webrtc_detail: '候选收集未完成或接口失败，结果未知',
 }, true, '', false);
 expect(realFail.phase).toBe('failed');
 expect(realFail.checks.filter(c => c.ok === false)).toHaveLength(1);
});

function makeSnapshot(overrides: Partial<CrossContextSnapshot> = {}): CrossContextSnapshot {
  return {
    kind: 'window',
    isSecureContext: true,
    platform: 'Win32',
    language: 'en-US',
    languages: ['en-US', 'en'],
    hardwareConcurrency: 8,
    deviceMemory: 8,
    userAgentData: {
      mobile: false,
      platform: 'Windows',
      brands: [{ brand: 'Chromium', version: '148' }],
      highEntropy: {
        platformVersion: '15.0.0',
        uaFullVersion: '148.0.7778.215',
        architecture: 'x86',
        bitness: '64',
        model: '',
      },
    },
    intl: {
      timeZone: 'America/Los_Angeles',
      locale: 'en-US',
      timezoneOffsetMin: -420,
    },
    screen: {
      available: true,
      width: 1920,
      height: 1080,
      orientationType: 'landscape-primary',
      orientationAngle: 0,
    },
    offscreenWebgl: {
      supported: true,
      vendor: 'Google Inc. (NVIDIA)',
      renderer: 'ANGLE (NVIDIA, NVIDIA GeForce RTX 4080 Direct3D11)',
      debugExtension: true,
    },
    nativeIntegrity: {
      ok: true,
      toStringOk: true,
      ownPropTampered: false,
      stackTampered: false,
      details: [],
    },
    ...overrides,
  };
}

function makeAllIsolatedRecords(overrides: Partial<Record<CrossContextProbeRecord['kind'], Partial<CrossContextSnapshot>>> = {}): CrossContextProbeRecord[] {
  const kinds: CrossContextProbeRecord['kind'][] = [
    'worker',
    'shared-worker',
    'service-worker',
    'same-origin-iframe',
    'sandbox-iframe',
  ];
  return kinds.map(kind => {
    const isWorker = kind === 'worker' || kind === 'shared-worker' || kind === 'service-worker';
    const base = makeSnapshot({
      kind,
      screen: isWorker
        ? { available: false, width: null, height: null, orientationType: null, orientationAngle: null }
        : { available: true, width: 1920, height: 1080, orientationType: 'landscape-primary', orientationAngle: 0 },
    });
    return {
      kind,
      status: 'ok',
      snapshot: { ...base, ...(overrides[kind] ?? {}) },
    };
  });
}

test('跨上下文 6 环境一致时通过且保持 20 项核验不变', () => {
  const main = makeSnapshot();
  const records = makeAllIsolatedRecords();
  const evalRes = evaluateCrossContextConsistency(main, records, {
    vendor: main.offscreenWebgl.vendor,
    renderer: main.offscreenWebgl.renderer,
  });
  expect(evalRes.blocking).toBe(false);
  expect(evalRes.status).toBe('passed');
  expect(evalRes.matchedContexts).toBe(5);
  expect(evalRes.unsupportedContexts).toBe(0);
  expect(evalRes.mismatches).toHaveLength(0);
  expect(evalRes.metrics).toHaveLength(9);

  const verified = verifyBrowser(context, report, true, '', false, null, evalRes);
  expect(verified.phase).toBe('passed');
  expect(verified.checks).toHaveLength(20);
});

test('SharedWorker 与 ServiceWorker 降级 unsupported 保持中性不误报阻断', () => {
  const main = makeSnapshot();
  const records = makeAllIsolatedRecords().map(rec =>
    rec.kind === 'shared-worker' || rec.kind === 'service-worker'
      ? { kind: rec.kind, status: 'unsupported' as const, reason: 'policy_disabled', snapshot: null }
      : rec,
  );
  const evalRes = evaluateCrossContextConsistency(main, records);
  expect(evalRes.blocking).toBe(false);
  expect(evalRes.status).toBe('passed');
  expect(evalRes.matchedContexts).toBe(3);
  expect(evalRes.unsupportedContexts).toBe(2);
  expect(evalRes.contextStates['shared-worker'].status).toBe('unsupported');
  expect(evalRes.contextStates['service-worker'].status).toBe('unsupported');
  expect(verifyBrowser(context, report, true, '', false, null, evalRes).phase).toBe('passed');
});

test('硬件、语言、UA-CH 与 Intl 跨上下文漂移触发阻断级告警并拉红 verifyBrowser', () => {
  const cases: {
    kind: CrossContextProbeRecord['kind'];
    patch: Partial<CrossContextSnapshot>;
    metricId: string;
  }[] = [
    { kind: 'worker', patch: { platform: 'Linux x86_64' }, metricId: 'ctx.platform' },
    { kind: 'sandbox-iframe', patch: { language: 'zh-CN', languages: ['zh-CN', 'zh'] }, metricId: 'ctx.languages' },
    { kind: 'worker', patch: { hardwareConcurrency: 4 }, metricId: 'ctx.cores' },
    { kind: 'worker', patch: { deviceMemory: 4 }, metricId: 'ctx.device-memory' },
    {
      kind: 'worker',
      patch: {
        userAgentData: {
          mobile: false,
          platform: 'macOS',
          brands: [{ brand: 'Chromium', version: '148' }],
          highEntropy: null,
        },
      },
      metricId: 'ctx.ua-data',
    },
    {
      kind: 'service-worker',
      patch: { intl: { timeZone: 'Asia/Shanghai', locale: 'zh-CN', timezoneOffsetMin: 480 } },
      metricId: 'ctx.intl',
    },
  ];

  const main = makeSnapshot();
  for (const item of cases) {
    const records = makeAllIsolatedRecords({ [item.kind]: item.patch });
    const evalRes = evaluateCrossContextConsistency(main, records);
    expect(evalRes.blocking).toBe(true);
    expect(evalRes.status).toBe('failed');
    expect(evalRes.mismatches.some(m => m.metricId === item.metricId && m.context === item.kind)).toBe(true);
    const verified = verifyBrowser(context, report, true, '', false, null, evalRes);
    expect(verified.phase).toBe('failed');
    expect(verified.problems).toContain('browserVerify.crossContext.blockingTitle');
  }
});

test('screen.orientation 在 Worker 豁免为不适用，几何矛盾或 iframe 漂移触发阻断', () => {
  const main = makeSnapshot();
  const baseRecords = makeAllIsolatedRecords();
  const baseEval = evaluateCrossContextConsistency(main, baseRecords);
  const screenMetric = baseEval.metrics.find(m => m.id === 'ctx.screen-orientation')!;
  expect(screenMetric.cells.worker.status).toBe('not_applicable');
  expect(screenMetric.cells['shared-worker'].status).toBe('not_applicable');
  expect(screenMetric.cells['service-worker'].status).toBe('not_applicable');
  expect(screenMetric.status).toBe('matched');

  const badMain = makeSnapshot({
    screen: { available: true, width: 1920, height: 1080, orientationType: 'portrait-primary', orientationAngle: 0 },
  });
  const badGeomEval = evaluateCrossContextConsistency(badMain, baseRecords);
  expect(badGeomEval.blocking).toBe(true);
  expect(badGeomEval.mismatches.some(m => m.metricId === 'ctx.screen-orientation' && m.messageKey === 'browserVerify.crossContext.orientationGeometryMismatch')).toBe(true);

  const iframeDriftEval = evaluateCrossContextConsistency(
    main,
    makeAllIsolatedRecords({
      'sandbox-iframe': {
        screen: { available: true, width: 1920, height: 1080, orientationType: 'landscape-secondary', orientationAngle: 180 },
      },
    }),
  );
  expect(iframeDriftEval.blocking).toBe(true);
  expect(iframeDriftEval.mismatches.some(m => m.metricId === 'ctx.screen-orientation' && m.context === 'sandbox-iframe')).toBe(true);
});

test('OffscreenCanvas WebGL 跨上下文不一致或软件渲染拦截，ServiceWorker 缺能力降级不阻断', () => {
  const main = makeSnapshot();
  const swUnsupported = makeAllIsolatedRecords({
    'service-worker': { offscreenWebgl: { supported: false, vendor: '', renderer: '', debugExtension: false } },
  });
  const okEval = evaluateCrossContextConsistency(main, swUnsupported);
  expect(okEval.blocking).toBe(false);
  expect(okEval.metrics.find(m => m.id === 'ctx.offscreen-webgl')?.cells['service-worker'].status).toBe('unsupported');

  const swiftWorker = makeAllIsolatedRecords({
    worker: { offscreenWebgl: { supported: true, vendor: 'Google Inc.', renderer: 'Google SwiftShader', debugExtension: true } },
  });
  const swiftEval = evaluateCrossContextConsistency(main, swiftWorker);
  expect(swiftEval.blocking).toBe(true);
  expect(swiftEval.mismatches.some(m => m.metricId === 'ctx.offscreen-webgl' && m.context === 'worker')).toBe(true);

  const vendorMismatch = makeAllIsolatedRecords({
    'same-origin-iframe': {
      offscreenWebgl: { supported: true, vendor: 'Intel Inc.', renderer: 'Intel(R) UHD Graphics', debugExtension: true },
    },
  });
  expect(evaluateCrossContextConsistency(main, vendorMismatch).blocking).toBe(true);
});

test('Function.prototype.toString 与 Error.stack 防篡改检测拦截注入痕迹', () => {
  const main = makeSnapshot();
  const tamperedRecords = makeAllIsolatedRecords({
    'same-origin-iframe': {
      nativeIntegrity: {
        ok: false,
        toStringOk: false,
        ownPropTampered: true,
        stackTampered: true,
        details: ['navigator.own_platform', 'webgl_getParameter:proxy_or_extension_frame'],
      },
    },
  });
  const evalRes = evaluateCrossContextConsistency(main, tamperedRecords);
  expect(evalRes.blocking).toBe(true);
  expect(evalRes.mismatches.some(m => m.metricId === 'ctx.anti-tamper' && m.context === 'same-origin-iframe')).toBe(true);
});

test('truncateUtf8Bytes 严格保证线缆摘要小于 300 UTF-8 字节', () => {
  const longAscii = 'Cross-context conflict: ' + 'x'.repeat(500);
  const longCjk = '跨上下文一致性告警：' + '测试'.repeat(200);
  const enc = new TextEncoder();
  expect(enc.encode(truncateUtf8Bytes(longAscii, 280)).length).toBeLessThan(300);
  expect(enc.encode(truncateUtf8Bytes(longCjk, 280)).length).toBeLessThan(300);
});

test('超过 140 字符的一致 WebGL 渲染器不误报 ctx.offscreen-webgl 冲突且线缆报告仍受 300B 限制', () => {
  const longRenderer =
    'ANGLE (NVIDIA, NVIDIA GeForce RTX 4090 (0x00002684) Direct3D11 vs_5_0 ps_5_0, D3D11-32.0.15.6636, Extended-Driver-Descriptor-Long-Suffix-0123456789)';
  expect(longRenderer.length).toBeGreaterThan(140);
  const main = makeSnapshot({
    offscreenWebgl: {
      supported: true,
      vendor: 'Google Inc. (NVIDIA)',
      renderer: longRenderer,
      debugExtension: true,
    },
  });
  const records = makeAllIsolatedRecords({
    worker: {
      offscreenWebgl: {
        supported: true,
        vendor: 'Google Inc. (NVIDIA)',
        renderer: longRenderer,
        debugExtension: true,
      },
    },
    'shared-worker': {
      offscreenWebgl: {
        supported: true,
        vendor: 'Google Inc. (NVIDIA)',
        renderer: longRenderer,
        debugExtension: true,
      },
    },
    'service-worker': {
      offscreenWebgl: {
        supported: true,
        vendor: 'Google Inc. (NVIDIA)',
        renderer: longRenderer,
        debugExtension: true,
      },
    },
    'same-origin-iframe': {
      offscreenWebgl: {
        supported: true,
        vendor: 'Google Inc. (NVIDIA)',
        renderer: longRenderer,
        debugExtension: true,
      },
    },
    'sandbox-iframe': {
      offscreenWebgl: {
        supported: true,
        vendor: 'Google Inc. (NVIDIA)',
        renderer: longRenderer,
        debugExtension: true,
      },
    },
  });
  const evalRes = evaluateCrossContextConsistency(main, records, {
    vendor: 'Google Inc. (NVIDIA)',
    renderer: longRenderer,
  });
  expect(evalRes.blocking).toBe(false);
  expect(evalRes.mismatches).toHaveLength(0);
  expect(new TextEncoder().encode(truncateUtf8Bytes(longRenderer, 280)).length).toBeLessThan(300);
});

test('P0-1 浏览器实测核验严拒广播段/非住宅/脏子网/RIR冲突且单源 hosting=false 保持 incomplete', () => {
  const singleSourceUnverified = verifyBrowser(
    context,
    {...report, exit: {ip: '203.0.113.1', country: 'US', city: 'LA', timezone: 'America/Los_Angeles', isp: 'Unlisted carrier', hosting: false}},
    true,
    '',
    false,
  );
  expect(singleSourceUnverified.phase).toBe('incomplete');
  expect(singleSourceUnverified.checks.find(r => r.id === 'exit.provider')?.ok).toBeNull();

  const broadcastBlocked = verifyBrowser(
    context,
    {...report, exit: {ip: '198.51.100.79', country: 'US', city: 'LA', timezone: 'America/Los_Angeles', isp: 'VERIZON-BUSINESS', asn: 'AS2914', hosting: false, is_broadcast: true, is_residential: false, subnet_proxy_count: 12, rir: 'RIPE'}},
    true,
    '',
    false,
  );
  expect(broadcastBlocked.phase).toBe('failed');
  expect(broadcastBlocked.checks.find(r => r.id === 'exit.provider')?.ok).toBe(false);
  expect(broadcastBlocked.checks.length).toBe(REQUIRED_CHECK_IDS.length);

  const rirMismatchBlocked = verifyBrowser(
    context,
    {...report, exit: {...report.exit!, rir: 'RIPE'}},
    true,
    '',
    false,
  );
  expect(rirMismatchBlocked.phase).toBe('failed');
  expect(rirMismatchBlocked.checks.find(r => r.id === 'exit.provider')?.ok).toBe(false);
});

test('断路器与代理迁移仅拦截 TUN/受限国/跨国致命泄露，绝不因纯净度/ASN/广播段/机房或探测超时阻断', () => {
  const baseKs: KillSwitchState = {
    enabled: true,
    triggered: true,
    closed_slots: [],
  };
  expect(isFatalKillSwitchAlert(null)).toBe(false);
  expect(isFatalKillSwitchAlert(undefined)).toBe(false);
  expect(isFatalKillSwitchAlert({...baseKs, triggered: false, reason_code: 'tun_dropped'})).toBe(false);
  expect(isFatalKillSwitchAlert({...baseKs, reason_code: 'tun_dropped'})).toBe(true);
  expect(isFatalKillSwitchAlert({...baseKs, reason_code: 'country_drift', expected_country: 'US', observed_country: 'SG'})).toBe(true);
  expect(isFatalKillSwitchAlert({...baseKs, reason_code: null})).toBe(true);
  for (const legacyReason of ['exit_non_residential', 'exit_broadcast', 'exit_datacenter', 'exit_asn_drift']) {
    expect(isFatalKillSwitchAlert({...baseKs, reason_code: legacyReason})).toBe(false);
  }

  expect(filterBlockingMigrationReasons(null)).toEqual([]);
  expect(
    filterBlockingMigrationReasons([
      'exit_broadcast',
      'exit_non_residential',
      'exit_dirty_subnet',
      'exit_rir_conflict',
      'exit_hosting',
      'cross_asn',
      'cross_city',
      'probe_unreachable',
    ]),
  ).toEqual([]);
  expect(
    filterBlockingMigrationReasons([
      'exit_broadcast',
      'exit_unsupported_country',
      'cross_asn',
      'cross_country',
    ]),
  ).toEqual(['exit_unsupported_country', 'cross_country']);
});
