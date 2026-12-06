/**
 * [INPUT]: 现有隔离 Playwright 引擎、Vite 本机地址与虚构出口/宿主响应。
 * [OUTPUT]: 顶部身份卡/双语与真实 browser.html 的通过/失败/未完成；同IP分类补充、来源/限流/错配、分阶段RTC、跨上下文6环境9维一致性矩阵与无误报及旧目标未知的DOM回归。
 * [POS]: 身份 UI 回归共用引擎的伴生页验证，不截图、不调用真实宿主或外网。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import type {Browser} from 'playwright-core';
export async function testBrowserVerification(browser:Browser,base:string) {
 const context=await browser.newContext({locale:'en-US',timezoneId:'America/Los_Angeles'});
 await context.addInitScript(()=>{
  const query=navigator.permissions.query.bind(navigator.permissions);
  navigator.permissions.query=(options:PermissionDescriptor)=>options.name==='geolocation'?Promise.resolve({state:'denied'} as PermissionStatus):query(options);
  // The DOM fixture controls measurements; the collector itself has fake-RTC
  // tests. Never depend on the workstation's real candidate gathering here.
  (window as any).RTCPeerConnection=class {
   onicecandidate:any=null;onicegatheringstatechange:any=null;iceGatheringState='new';
   createDataChannel(){} async createOffer(){return {};}
   async setLocalDescription(){if(!(window as any).__rtcIncomplete){this.iceGatheringState='complete';this.onicegatheringstatechange?.({});}}
   close(){}
  };
 });
 const page=await context.newPage();page.setDefaultTimeout(10000);
 const nativePolicy=readFileSync(new URL('../src-tauri/src/browser/server.rs',import.meta.url),'utf8').match(/connect-src ([^;]+);/);
 assert(nativePolicy,'Production browser network policy must exist.');
 let release!:()=>void;const gate=new Promise<void>(resolve=>{release=resolve;});
 let first=true, failure=false, unknown=false, partial=false, mismatch=false, broadcastPurity=false, multiProviderMode:'fixture'|'ipquery-direct'|'fallback-ipinfo'='fixture', language='zh', reports=0, classifications=0, fallbackHits=0;
 let identity={linked:true,status:'linked',name:'Fixture identity',email:'fixture@example.invalid' as string|null,organization:'Fixture team' as string|null};
 await context.route('**/*',async route=>{
  const url=route.request().url();
  if(url===base+'/browser.html'){
   const response=await route.fetch();
   return route.fulfill({response,headers:{...response.headers(),'Content-Security-Policy':`connect-src ${nativePolicy[1]};`}});
  }
  if(url==='https://api.ipquery.io/?format=json'){
   if(multiProviderMode==='ipquery-direct'){
    return route.fulfill({status:200,headers:{'Access-Control-Allow-Origin':'*'},json:{ip:'203.0.113.1',isp:{asn:'AS6079',org:'RCN',isp:'RCN'},location:{country_code:'US',city:'Fixture',timezone:'America/Los_Angeles'},risk:{is_datacenter:false}}});
   }
   return route.fulfill({status:429,headers:{'Access-Control-Allow-Origin':'*'},json:{error:'rate limit'}});
  }
  if(url==='https://ipinfo.io/json'){
   fallbackHits++;
   return route.fulfill({status:200,headers:{'Access-Control-Allow-Origin':'*'},json:{ip:'203.0.113.1',country:'US',city:'Fixture',timezone:'America/Los_Angeles',org:'AS6079 RCN'}});
  }
  if(url==='https://api.ipquery.io/203.0.113.1?format=json'){
   classifications++;
   return route.fulfill({status:partial?429:200,headers:{'Access-Control-Allow-Origin':'*'},json:partial?{}:{ip:mismatch?'203.0.113.2':'203.0.113.1',risk:{is_datacenter:false}}});
  }
  if(!url.startsWith(base+'/'))return route.abort();
  if(url===base+'/context'){
   if(first){first=false;await gate;}
   const observed=await page.evaluate(async()=>{
    const high=await (navigator as any).userAgentData?.getHighEntropyValues(['platformVersion','uaFullVersion']);
    return {platform:navigator.platform.toLowerCase().includes('mac')?'macos':navigator.platform==='Win32'?'windows':'linux',version:high?.platformVersion||'',cores:navigator.hardwareConcurrency,engine:high?.uaFullVersion||navigator.userAgent.match(/(?:Chrome|Chromium)\/([\d.]+)/)?.[1]||''};
   });
   const exitServices=multiProviderMode==='fixture'
    ?[base+'/fixture-exit']
    :['https://api.ipquery.io/?format=json','https://ipinfo.io/json'];
   return route.fulfill({json:{identity,ui_language:language,exit_services:exitServices,exit_classification_service:'https://api.ipquery.io/',exit_purity_path:'purity',region:unknown?null:{id:'us-la',country:'US',language:'en-US',locale:'en_US',timezone:'America/Los_Angeles'},config:{follow_machine:false,language:'en-US',timezone:'America/Los_Angeles'},machine:{platform:observed.platform,version:observed.version,cores:observed.cores,timezone:'America/Los_Angeles',languages:['en-US'],locale:'en_US',locale_country:'US',location_enabled:false},engine_version:observed.engine}});
  }
  if(url.startsWith(base+'/purity?ip=')){
   if(broadcastPurity){
    return route.fulfill({json:{is_residential:false,is_broadcast:true,subnet_proxy_count:12,rir:'RIPE',bgp_asn:'AS2914',sources_responded:3}});
   }
   return route.fulfill({json:(partial||mismatch)?{}:{is_residential:true,is_broadcast:false,rir:'ARIN',sources_responded:1}});
  }
  if(url===base+'/fixture-exit')return route.fulfill({json:{ip:'203.0.113.1',country_code:failure?'JP':'US',city:'Fixture',timezone:'America/Los_Angeles',org:'Fixture carrier'}});
  if(url===base+'/report'){reports++;return route.fulfill({json:{ok:true}});}
  return route.continue();
 });
 try{
  await page.goto(base+'/browser.html',{waitUntil:'domcontentloaded',timeout:30000});
  await page.waitForFunction(()=>document.querySelector('[data-verification]')?.getAttribute('data-verification')==='checking');
  assert.equal(await page.locator('.verification-signal i').first().evaluate(node=>getComputedStyle(node).animationName),'verification-ripple');
  release();
  await page.waitForFunction(()=>['passed','failed','incomplete'].includes(document.querySelector('[data-verification]')?.getAttribute('data-verification')||''));
  assert.equal(await page.locator('[data-verification]').getAttribute('data-verification'),'passed',`Unexpected checks: ${await page.locator('.verification-check:not(.ok) h2').allTextContents()}`);
  assert.equal(await page.locator('.verification-check.failed').count(),0);assert(reports>0);
  assert(classifications>0,'Missing hosting must trigger same-IP classification.');
  await page.getByText('多源纯净度',{exact:true}).waitFor();
  await page.getByText('ARIN',{exact:true}).waitFor();
  const badge=page.getByRole('region',{name:'浏览器身份',exact:true});
  await badge.getByRole('heading',{name:'Fixture identity',exact:true}).waitFor();
  assert.match(await badge.innerText(),/fixture@example.invalid/);assert.match(await badge.innerText(),/身份已联动/);
  assert(await page.evaluate(()=>!!(document.querySelector('.verification-identity')!.compareDocumentPosition(document.querySelector('.verification-banner')!)&Node.DOCUMENT_POSITION_FOLLOWING)));
  const scopeAlignment=await page.evaluate(()=>{const idRect=document.querySelector('.verification-identity')!.getBoundingClientRect();const scopeRect=document.querySelector('.verification-scope')!.getBoundingClientRect();return Math.abs(idRect.left-scopeRect.left);});
  assert(scopeAlignment<=1,`Expected verification-scope left margin to align with verification-identity, delta=${scopeAlignment}`);

  await page.waitForFunction(()=>{const img=document.querySelector('.verification-brand img') as HTMLImageElement;return img?.complete&&img.naturalWidth>0;});
  assert(await page.locator('.verification-banner').evaluate(node=>node.getBoundingClientRect().height<=150));
  assert(await page.locator('.browser-start').evaluate(node=>node.getBoundingClientRect().width>=window.innerWidth-40));
  await page.waitForFunction(()=>getComputedStyle(document.querySelector('[data-verification]')!).backgroundColor==='rgb(228, 245, 233)');
  failure=true;
  await page.getByRole('button',{name:'重新实测',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('[data-verification]')?.getAttribute('data-verification')==='failed');
  const country=page.locator('.verification-check.failed').filter({has:page.getByRole('heading',{name:'出口国家',exact:true})});
  assert.match(await country.innerText(),/JP/);assert.match(await country.innerText(),/US/);
  await page.waitForFunction(()=>getComputedStyle(document.querySelector('[data-verification]')!).backgroundColor==='rgb(255, 241, 240)');
  failure=false;unknown=true;
  await page.getByRole('button',{name:'重新实测',exact:true}).click();
  await page.locator('.verification-check.pending').filter({has:page.getByRole('heading',{name:'出口国家',exact:true})}).waitFor();
  assert.equal(await page.locator('.verification-check.pending').count(),2);
  assert.equal(await page.locator('.verification-check.failed').count(),0);
  assert.equal(await page.locator('[data-verification]').getAttribute('data-verification'),'failed','Missing target configuration still requires action.');
  assert.equal(await page.locator('.verification-check.pending').first().getByLabel('尚未核验',{exact:true}).innerText(),'—');
  unknown=false;partial=true;
  await page.evaluate(()=>(window as any).__rtcIncomplete=true);
  await page.getByRole('button',{name:'重新实测',exact:true}).click();
  await page.getByRole('heading',{name:'检测未完成',exact:true}).waitFor();
  assert.equal(await page.locator('.verification-check.ok').count(),18);
  assert.equal(await page.locator('.verification-check.pending').count(),2);
  assert.equal(await page.locator('.verification-check.failed').count(),0);
  assert.equal(await page.locator('[data-verification]').getAttribute('data-verification'),'incomplete');
  await page.getByText('机房分类服务限流；出口信息已保留，请稍后重测。',{exact:true}).waitFor();
  await page.waitForFunction(()=>getComputedStyle(document.querySelector('[data-verification]')!).backgroundColor==='rgb(255, 248, 223)');
  partial=false;mismatch=true;await page.evaluate(()=>(window as any).__rtcIncomplete=false);
  await page.getByRole('button',{name:'重新实测',exact:true}).click();
  await page.getByRole('heading',{name:'检测未完成',exact:true}).waitFor();
  await page.getByText('机房分类响应与当前出口不一致，未采用。',{exact:true}).waitFor();
  assert.equal(await page.locator('.verification-check.ok').count(),19);
  assert.equal(await page.locator('.verification-check.pending').count(),1);
  mismatch=false;
  unknown=false;language='en';
  await page.getByRole('button',{name:'重新实测',exact:true}).click();
  await page.getByRole('heading',{name:'Checks passed',exact:true}).waitFor();
  await page.getByRole('button',{name:'Run check',exact:true}).waitFor();
  assert.match(await page.locator('.verification-identity').innerText(),/Identity linked/);
  identity={linked:true,status:'mismatch',name:'Archived identity A',email:null,organization:null};
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.locator('.verification-identity').getByText('Identity out of sync',{exact:true}).waitFor();
  assert.equal(await page.locator('.verification-identity').getAttribute('data-identity'),'mismatch');
  assert.equal(await page.locator('.verification-identity').getByText('fixture@example.invalid',{exact:true}).count(),0);
  identity={linked:true,status:'empty',name:'',email:null,organization:null};
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.locator('.verification-identity').getByRole('heading',{name:'Empty identity',exact:true}).waitFor();
  identity={linked:false,status:'unlinked',name:'',email:null,organization:null};
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.locator('.verification-identity').getByText('Not linked',{exact:true}).waitFor();
  assert.equal(await page.locator('.verification-identity.linked').count(),0);
  await page.getByRole('heading',{name:'Checks passed',exact:true}).waitFor();

  // Production CSP multi-provider checks: direct ipquery.io and 429 fallback to ipinfo.io.
  const prevClassifications=classifications;
  multiProviderMode='ipquery-direct';
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.getByRole('heading',{name:'Checks passed',exact:true}).waitFor();
  assert.equal(await page.locator('.verification-check.ok').count(),20);
  assert.equal(classifications,prevClassifications,'Direct api.ipquery.io response already includes hosting classification.');

  multiProviderMode='fallback-ipinfo';
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.getByRole('heading',{name:'Checks passed',exact:true}).waitFor();
  assert.equal(await page.locator('.verification-check.ok').count(),20);
  assert.equal(fallbackHits,1,'Rate-limited api.ipquery.io must fall back to ipinfo.io under production CSP.');
  assert.equal(classifications,prevClassifications,'Rate-limited api.ipquery.io must not be re-queried for supplementary classification.');

  // Cross-context consistency panel & anti-tamper matrix assertions (6 contexts, 9 metrics, zero false positives).
  const crossPanel=page.locator('[data-cross-context-panel]');
  await crossPanel.waitFor();
  assert.equal(await crossPanel.locator('[data-context-kind]').count(),6);
  assert.equal(await crossPanel.locator('[data-cross-context-metric]').count(),9);
  assert.equal(await page.locator('[data-cross-context-blocking="true"]').count(),0);
  assert.equal(await crossPanel.locator('[data-context-kind="window"]').getAttribute('data-context-status'),'matched');
  assert.equal(await crossPanel.locator('[data-cross-context-metric="ctx.screen-orientation"] [data-cell-context="worker"]').getAttribute('data-cell-status'),'not_applicable');

  // Multi-source purity blocking regression: leased RIPE broadcast exit flips verification page red.
  broadcastPurity=true;
  await page.getByRole('button',{name:'Run check',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('[data-verification]')?.getAttribute('data-verification')==='failed');
  assert.equal(await page.locator('.verification-check.failed').count(),1);
  broadcastPurity=false;

  return 13;
 } finally {release();await context.close();}
}
