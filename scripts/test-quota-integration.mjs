// [INPUT]: A fresh bundled Chromium profile, fixed MV3 bridge and HTTPS/local synthetic responses.
// [OUTPUT]: Real-navigation evidence for pairing, service-worker restart, identity recheck and precise bounded failure callbacks.
// [POS]: End-to-end browser bridge test; all Claude-origin requests are intercepted and no user profile is opened.
// [PROTOCOL]: Keep this test synthetic and isolated; update scripts/CLAUDE.md when its scope changes.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {access,appendFile,copyFile,mkdir,mkdtemp,readdir,readFile,rm,writeFile} from 'node:fs/promises';
import {createServer} from 'node:http';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath,pathToFileURL} from 'node:url';

const root=fileURLToPath(new URL('../',import.meta.url));
const resourceManifest=JSON.parse(await readFile(resolve(root,'scripts/runtime-resources.json'),'utf8'));
const executablePath=resolve(root,'browser-runtime/WindowsBrowser/chrome.exe');
const {chromium}=await import(pathToFileURL(resolve(root,'node_modules/playwright-core/index.mjs')).href);
const account='11111111-1111-4111-8111-111111111111';
const organization='22222222-2222-4222-8222-222222222222';
const otherOrganization='33333333-3333-4333-8333-333333333333';
const email='synthetic@example.invalid';
const quotaIdentity=createHash('sha256').update(JSON.stringify([account,email,organization])).digest('hex');
const callbacks=[];
const diagnostics=[];
const pages=new Map();
let nextTicket=1;
let serverRequests=0;
const server=createServer((request,response)=>{
  serverRequests++;
  const path=new URL(request.url,'http://127.0.0.1').pathname;
  if(request.method==='OPTIONS'){
    response.writeHead(204,{'Access-Control-Allow-Origin':'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg','Access-Control-Allow-Methods':'POST, OPTIONS','Access-Control-Allow-Headers':'content-type'});response.end();return;
  }
  if(path.endsWith('/browser.html')){
    response.writeHead(200,{
      'Content-Type':'text/html; charset=utf-8',
      'Cache-Control':'no-store',
      'Content-Security-Policy':"default-src 'none'; connect-src 'self'; frame-ancestors 'none'"
    });
    response.end('<!doctype html><title>Claude-Local synthetic pairing</title>');return;
  }
  if(path.endsWith('/bridge-diagnostic')&&request.method==='POST'){
    let raw='';request.setEncoding('utf8');request.on('data',chunk=>raw+=chunk);request.on('end',()=>{
      try{diagnostics.push({path,origin:request.headers.origin,contentType:request.headers['content-type'],body:JSON.parse(raw)});response.writeHead(200,{'Content-Type':'application/json'});response.end('{"ok":true}');}
      catch{response.writeHead(400);response.end();}
    });return;
  }
  if(path.endsWith('/quota-sync')&&request.method==='POST'){
    let raw='';request.setEncoding('utf8');request.on('data',chunk=>raw+=chunk);request.on('end',()=>{
      try{callbacks.push({path,origin:request.headers.origin,body:JSON.parse(raw)});response.writeHead(200,{'Content-Type':'application/json'});response.end('{"ok":true}');}
      catch{response.writeHead(400);response.end();}
    });return;
  }
  response.writeHead(404);response.end();
});
await new Promise(done=>server.listen(0,'127.0.0.1',done));
const port=server.address().port;
const profile=await mkdtemp(join(tmpdir(),'claude-local-quota-integration-'));
const ledgerRoot=await mkdtemp(join(tmpdir(),'claude-local-quota-ledger-'));
const installedRoot=join(profile,'installed-resources');
for(const [source,target] of Object.entries(resourceManifest.resources)){
  const targetPath=join(installedRoot,target);
  await mkdir(resolve(targetPath,'..'),{recursive:true});
  const sourcePath=resolve(root,'scripts',source);
  await copyFile(sourcePath,targetPath);
  const sourceHash=createHash('sha256').update(await readFile(sourcePath)).digest('hex');
  const installedHash=createHash('sha256').update(await readFile(targetPath)).digest('hex');
  assert.equal(installedHash,sourceHash,`installed resource must match source: ${target}`);
}
const extension=join(installedRoot,'browser-runtime','quota-bridge');
await appendFile(join(extension,'background.v2.js'),`\nchrome.runtime.onMessage.addListener((message,sender)=>{\n  const key='__testQuotaMessages';\n  void chrome.storage.session.get(key).then(state=>chrome.storage.session.set({[key]:[...(state[key]||[]).slice(-19),{kind:message?.kind,tabUrl:sender.tab?.url||'',url:sender.url||''}]}));\n});\n`);
let context;
try{
  context=await chromium.launchPersistentContext(profile,{
    executablePath,headless:true,ignoreHTTPSErrors:true,
    args:[`--disable-extensions-except=${extension}`,`--load-extension=${extension}`,'--no-first-run','--no-default-browser-check','--disable-background-networking','--no-proxy-server']
  });
  if(!context.serviceWorkers().length)await context.waitForEvent('serviceworker',{timeout:15000});
  let challenge=false;
  let changeIdentityAfterUsage=false;
  let usageMode='normal';
  let pageMode='static';
  let cfChallengeRemaining=0;
  let cfInterstitialActive=false;
  let cfApiOnlyRemaining=0;
  let v2UsageSplit=false;
  let identityCalls=0;
  let navigationControl=null;
  let workerRestartPromise;
  let restartStage='idle';
  const browserCdp=await context.browser().newBrowserCDPSession();
  await browserCdp.send('Target.setDiscoverTargets',{discover:true});
  const queried=[];
  const routeEntries=[];
  const pageDiagnostics=[];
  let routeFailure=null;
  await context.route('**/*',async route=>{try{
    const url=new URL(route.request().url());
    let frameUrl='no-associated-frame';
    try{frameUrl=route.request().frame().url();}catch{}
    routeEntries.push(`${frameUrl} -> ${url.href}`);
    if(url.protocol==='chrome-extension:'){await route.continue();return;}
    if(url.protocol==='http:'&&url.hostname==='127.0.0.1'){
      if(url.pathname.endsWith('/browser.html')){
        await route.fulfill({status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},body:'<!doctype html><title>Claude-Local synthetic pairing</title>'});return;
      }
      await route.continue();return;
    }
    if(url.origin!=='https://claude.ai'){await route.abort();return;}
    queried.push(url.pathname+url.search);
    if(url.pathname==='/settings/usage'||url.pathname==='/new'){
      let restartWorker=false;
      if(navigationControl){
        const control=navigationControl;navigationControl=null;
        routeEntries.push(`control:${control.nonce}:restart=${control.restartWorker}:expire=${control.expire}`);
        const worker=context.serviceWorkers()[0];
        const stored=await worker.evaluate(async nonce=>chrome.storage.session.get(nonce),control.nonce);
        assert.ok(stored[control.nonce],'pairing ticket should be in extension session storage before HTTPS navigation');
        if(control.expire){
          stored[control.nonce].expiresAt=Date.now()-1;
          await worker.evaluate(async ({nonce,value})=>chrome.storage.session.set({[nonce]:value}),{nonce:control.nonce,value:stored[control.nonce]});
        }
        restartWorker=control.restartWorker;
        if(control.delayMs)await new Promise(resolveDelay=>setTimeout(resolveDelay,control.delayMs));
        if(restartWorker){
          restartStage='locating worker';
          const {targetInfos}=await browserCdp.send('Target.getTargets');
          const target=targetInfos.find(item=>item.type==='service_worker'&&item.url.endsWith('/background.v2.js'));
          assert.ok(target,'MV3 service worker target should be active before the restart test');
          restartStage='closing worker';
          await browserCdp.send('Target.closeTarget',{targetId:target.targetId});
          restartStage='waiting for old worker to stop';
          await waitForTargetState(browserCdp,target.targetId,false);
          restartStage='resuming navigation';
          await route.fulfill({status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},body:'<!doctype html><title>Synthetic usage page</title>'});
          restartStage='waiting for replacement worker';
          const replacement=await waitForTargetState(browserCdp,target.targetId,true);
          workerRestartPromise=Promise.resolve(replacement.targetId);
          restartStage=`restarted as ${replacement.targetId}`;
          return;
        }
      }
      else routeEntries.push('settings:no-control');
      if(cfChallengeRemaining>0){
        cfChallengeRemaining-=1;
        cfInterstitialActive=true;
        await route.fulfill({
          status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},
          body:'<!doctype html><title>Just a moment...</title><div id="challenge-running"></div><script>setTimeout(()=>{location.assign("/new#settings/usage");},350);</script>'
        });
        return;
      }
      cfInterstitialActive=false;
      if(pageMode==='spa_replace_immediate'){
        await route.fulfill({
          status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},
          body:'<!doctype html><head><script>history.replaceState(null,"","/new#settings/usage");</script></head><title>New session - Claude</title>'
        });
        return;
      }
      if(pageMode==='spa_replace_midflight'){
        await route.fulfill({
          status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},
          body:'<!doctype html><title>New session - Claude</title><script>setTimeout(()=>{history.replaceState(null,"","/new#settings/usage");},120);</script>'
        });
        return;
      }
      await route.fulfill({status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},body:'<!doctype html><title>Synthetic usage page</title>'});
      return;
    }
    if(url.pathname==='/api/account'){
      if(cfInterstitialActive){
        await route.fulfill({status:403,contentType:'text/html',headers:{'cf-mitigated':'challenge'},body:'<html>Just a moment...</html>'});return;
      }
      if(cfApiOnlyRemaining>0){
        cfApiOnlyRemaining-=1;
        await route.fulfill({status:403,contentType:'text/html',headers:{'cf-mitigated':'challenge'},body:'<html>Just a moment...</html>'});return;
      }
      if(pageMode==='spa_replace_midflight')await new Promise(resolveDelay=>setTimeout(resolveDelay,260));
      if(v2UsageSplit&&!url.searchParams.get('parts')){
        await route.fulfill({status:404,contentType:'application/json',body:'{}'});return;
      }
      identityCalls++;
      const changed=changeIdentityAfterUsage&&identityCalls>1;
      await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
        account:{uuid:changed?'44444444-4444-4444-8444-444444444444':account,email_address:email},
        ...(v2UsageSplit?{memberships:[{organization:{uuid:organization}}]}:{})
      })});return;
    }
    if(url.pathname==='/api/account_profile'){
      await route.fulfill({status:200,contentType:'application/json',body:'{}'});return;
    }
    if(url.pathname==='/api/organizations'){
      if(v2UsageSplit){
        await route.fulfill({status:404,contentType:'application/json',body:'{}'});return;
      }
      await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify([{uuid:otherOrganization},{uuid:organization}])});return;
    }
    if(url.pathname.endsWith('/subscription_details')){
      await route.fulfill({status:403,contentType:'text/html',body:'challenge'});return;
    }
    if(url.pathname.endsWith('/usage')){
      if(challenge){await route.fulfill({status:200,contentType:'text/html',body:'<html>challenge</html>'});return;}
      if(usageMode==='timeout'){
        await new Promise(resolveDelay=>setTimeout(resolveDelay,6000));
        await route.fulfill({status:200,contentType:'application/json',body:'{}'});return;
      }
      if(usageMode==='oversized'){
        await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({usage:'x'.repeat(600*1024)})});return;
      }
      if(v2UsageSplit&&url.searchParams.get('at_wall')==='1'){
        await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
          five_hour:{utilization:0,resets_at:null},
          seven_day:{utilization:27,resets_at:'2027-01-05T00:00:00Z'}
        })});return;
      }
      await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
        five_hour:{utilization:23,resets_at:'2027-01-01T00:00:00Z',private:'drop'},
        seven_day:{utilization:44,resets_at:'2027-01-05T00:00:00Z'},
        cedar_ember:{eligible:true,grants:[{resets_left:v2UsageSplit?4:3,starts_at:'2026-01-01T00:00:00Z',ends_at:'2028-01-01T00:00:00Z',paused:false,secret:'drop'}],private:'drop'}
      })});return;
    }
    await route.fulfill({status:404,contentType:'application/json',body:'{}'});
  }catch(error){routeFailure=String(error);await route.abort().catch(()=>{});}});

  async function navigate(ticket,{expire=false,delayMs=0,restartWorker=false}={}){
    const nonce=(nextTicket++).toString(16).padStart(48,'0');
    const hash=createHash('sha256').update(JSON.stringify([account,email,organization])).digest('hex');
    const page=await context.newPage();pages.set(ticket,page);
    page.on('request',request=>pageDiagnostics.push(`${ticket}:request:${request.url()}`));
    page.on('console',message=>pageDiagnostics.push(`${ticket}:console:${message.type()}:${message.text().slice(0,240)}`));
    page.on('pageerror',error=>pageDiagnostics.push(`${ticket}:pageerror:${String(error).slice(0,240)}`));
    const pageCdp=await context.newCDPSession(page);
    await pageCdp.send('Network.enable');
    await pageCdp.send('Network.setCacheDisabled',{cacheDisabled:true});
    await pageCdp.send('Runtime.enable');
    pageCdp.on('Runtime.exceptionThrown',event=>pageDiagnostics.push(`${ticket}:exception:${event.exceptionDetails.text.slice(0,240)}`));
    navigationControl={nonce,expire,delayMs,restartWorker};
    const local=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${hash}`;
    try{await page.goto(local,{waitUntil:'commit',timeout:45000});}
    catch(error){throw new Error(`${String(error)}; serverRequests=${serverRequests}; routeFailure=${routeFailure||'none'}`);}
    return {page,nonce};
  }

  const normal=await navigate('normal-flow');
  try{await waitFor(()=>callbacks.length>=1,12_000);}
  catch(error){
    const worker=context.serviceWorkers()[0];
    const observed=worker?await worker.evaluate(async()=>chrome.storage.session.get('__testQuotaMessages')):{};
    throw new Error(`${String(error)}; page=${normal.page.url()}; queries=${queried.join(',')||'none'}; observed=${JSON.stringify(observed)}; pageDiagnostics=${JSON.stringify(pageDiagnostics)}; routeFailure=${routeFailure||'none'}`);
  }
  await waitFor(()=>callbacks.length>=1,12_000);
  assert.equal(normal.page.url(),'https://claude.ai/settings/usage','navigation URL must contain zero #claude-local-sync fragment');
  assert.equal(await normal.page.evaluate(()=>location.hash),'','page JS must see zero location.hash');
  assert.equal(callbacks[0].origin,'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg');
  assert.deepEqual(Object.keys(callbacks[0].body).sort(),['account_uuid','nonce','organization_uuid','usage']);
  assert.equal(callbacks[0].body.account_uuid,account);
  assert.equal(callbacks[0].body.organization_uuid,organization,'only the fingerprint-matched organization may be selected');
  assert.ok(!JSON.stringify(callbacks[0].body).includes('drop'));
  assert.ok(!queried.some(path=>path.includes(otherOrganization)),'the unmatched organization must not be queried');
  const observedAtMs=Date.now();
  const normalized={
    account_uuid:callbacks[0].body.account_uuid,
    organization_uuid:callbacks[0].body.organization_uuid,
    billing_date_kind:'unknown',billing_date:null,
    manual_resets_remaining:3,manual_resets_valid_until:Math.floor(observedAtMs/1000)+6*60*60,
    metadata_observed_at_ms:observedAtMs,
    usage:Object.fromEntries(Object.entries(callbacks[0].body.usage||{})
      .filter(([name])=>name==='five_hour'||name==='seven_day')),
  };
  const python=spawnSync('python',[resolve(root,'scripts/test-quota-ledger-integration.py'),ledgerRoot],{
    input:JSON.stringify(normalized),encoding:'utf8',timeout:15000,
    env:{...process.env,CLAUDE_LOCAL_RESOURCE_ROOT:installedRoot},
  });
  assert.equal(python.status,0,python.stderr||'synthetic Python quota ledger import failed');
  const persisted=JSON.parse(python.stdout);
  assert.equal(persisted.result.status,'updated');
  assert.equal(persisted.metadata.manual_resets_remaining,3);
  assert.equal(persisted.metadata.manual_resets_valid_until,normalized.manual_resets_valid_until);
  assert.equal(persisted.quota_windows.five_hour.utilization,23);

  const beforeRestart=callbacks.length;
  const restartFlow=await navigate('worker-restart',{restartWorker:true});
  try{await waitForValue(()=>workerRestartPromise,12000,`MV3 worker restart at ${restartStage} (${routeFailure||'no route error'}; requests=${queried.join(',')||'none'})`);}
  catch(error){
    const worker=context.serviceWorkers()[0];
    const observed=worker?await worker.evaluate(async()=>chrome.storage.session.get('__testQuotaMessages')):{};
    throw new Error(`${String(error)}; stage=${restartStage}; routeFailure=${routeFailure||'none'}; page=${restartFlow.page.url()}; observed=${JSON.stringify(observed)}; routeEntries=${JSON.stringify(routeEntries)}; pageDiagnostics=${JSON.stringify(pageDiagnostics)}`);
  }
  assert.ok(await workerRestartPromise,'MV3 worker should restart with a new target after the test-only close');
  await waitFor(()=>callbacks.length>beforeRestart,12000);
  assert.equal(restartFlow.page.url(),'https://claude.ai/settings/usage');
  assert.equal(await restartFlow.page.evaluate(()=>location.hash),'');

  const beforeExpiry=callbacks.length;
  const expired=await navigate('expired-ticket',{expire:true});
  await new Promise(resolveDelay=>setTimeout(resolveDelay,1200));
  assert.equal(callbacks.length,beforeExpiry,'expired pairing ticket must not deliver a snapshot');
  await expired.page.close();

  challenge=true;identityCalls=0;
  const beforeChallenge=callbacks.length;
  const challenged=await navigate('challenge-response');
  await waitFor(()=>callbacks.length>beforeChallenge,8000);
  assert.equal(callbacks.at(-1).body.failure,'invalid_response','challenge HTML cannot be treated as authorized usage');
  await challenged.page.close();

  challenge=false;changeIdentityAfterUsage=true;identityCalls=0;
  const beforeMismatch=callbacks.length;
  const changed=await navigate('identity-changed');
  await waitFor(()=>callbacks.length>beforeMismatch,8000);
  assert.equal(callbacks.at(-1).body.failure,'identity_changed','identity change during collection must be rejected');
  await changed.page.close();

  changeIdentityAfterUsage=false;identityCalls=0;usageMode='oversized';
  const beforeOversized=callbacks.length;
  const oversized=await navigate('oversized-response');
  await waitFor(()=>callbacks.length>beforeOversized,8000);
  assert.equal(callbacks.at(-1).body.failure,'invalid_response','oversized response bodies must fail closed');
  await oversized.page.close();

  usageMode='timeout';identityCalls=0;
  const beforeTimeout=callbacks.length;
  const timedOut=await navigate('timed-out-response');
  await waitFor(()=>callbacks.length>beforeTimeout,9000);
  assert.equal(callbacks.at(-1).body.failure,'request_timeout','request deadline must produce a failure callback');
  await timedOut.page.close();

  // Real Chromium MV3 SPA rewrite check 1: immediate history.replaceState("/new#settings/usage") before Round 1 completes
  usageMode='normal';pageMode='spa_replace_immediate';identityCalls=0;
  const beforeSpaImmediate=callbacks.length;
  const spaImmediate=await navigate('spa-replace-immediate');
  await waitFor(()=>callbacks.length>beforeSpaImmediate,10_000);
  assert.equal(spaImmediate.page.url(),'https://claude.ai/new#settings/usage');
  assert.equal(callbacks.at(-1).body.account_uuid,account);
  assert.equal(callbacks.at(-1).body.usage.cedar_ember.grants[0].resets_left,3);
  await spaImmediate.page.close();

  // Real Chromium MV3 SPA rewrite check 2: mid-flight history.replaceState("/new#settings/usage") while /api/account is in flight
  pageMode='spa_replace_midflight';identityCalls=0;
  const beforeSpaMidflight=callbacks.length;
  const spaMidflight=await navigate('spa-replace-midflight');
  await waitFor(()=>callbacks.length>beforeSpaMidflight,10_000);
  assert.equal(spaMidflight.page.url(),'https://claude.ai/new#settings/usage');
  assert.equal(callbacks.at(-1).body.account_uuid,account);
  assert.equal(callbacks.at(-1).body.usage.five_hour.utilization,23);
  await spaMidflight.page.close();

  // Real Chromium MV3 Cloudflare interstitial check: 403 challenge page must NOT burn ticket; post-challenge navigation to /new#settings/usage completes sync once, and subsequent reload does NOT replay.
  pageMode='static';cfChallengeRemaining=1;identityCalls=0;
  const beforeCf=callbacks.length;
  const cfFlow=await navigate('cf-interstitial-reload');
  await waitFor(()=>callbacks.length>beforeCf,10_000);
  assert.equal(cfFlow.page.url(),'https://claude.ai/new#settings/usage');
  assert.equal(callbacks.at(-1).body.account_uuid,account);
  assert.equal(callbacks.at(-1).body.usage.cedar_ember.grants[0].resets_left,3);
  const countAfterCf=callbacks.length;
  await cfFlow.page.reload({waitUntil:'domcontentloaded'});
  await new Promise(resolveDelay=>setTimeout(resolveDelay,400));
  assert.equal(callbacks.length,countAfterCf,'reloading /new#settings/usage after delivery must not replay');
  await cfFlow.page.close();

  // Real Chromium MV3 claude.ai v2 split check: /api/account?parts=identity + memberships + ?cedar_ember=1&skip_spend=1
  v2UsageSplit=true;pageMode='spa_replace_immediate';identityCalls=0;
  const beforeV2=callbacks.length;
  const v2Flow=await navigate('v2-cedar-ember-split');
  await waitFor(()=>callbacks.length>beforeV2,10_000);
  assert.equal(v2Flow.page.url(),'https://claude.ai/new#settings/usage');
  assert.equal(callbacks.at(-1).body.account_uuid,account);
  assert.equal(callbacks.at(-1).body.usage.seven_day.utilization,27);
  assert.equal(callbacks.at(-1).body.usage.cedar_ember.grants[0].resets_left,4);
  await v2Flow.page.close();

  // Real Chromium MV3 P1-2 check: non-reloading cf-mitigated: challenge completes via bounded safe recheck without burning ticket
  v2UsageSplit=false;pageMode='static';cfApiOnlyRemaining=1;identityCalls=0;
  const beforeCfRecheck=callbacks.length;
  const cfRecheckFlow=await navigate('cf-api-only-recheck');
  await waitFor(()=>callbacks.length>beforeCfRecheck,10_000);
  assert.equal(cfRecheckFlow.page.url(),'https://claude.ai/settings/usage');
  assert.equal(callbacks.at(-1).body.account_uuid,account);
  assert.equal(callbacks.at(-1).body.usage.five_hour.utilization,23);
  await cfRecheckFlow.page.close();

  for(const page of pages.values())if(!page.isClosed())await page.close();
  pages.clear();
  await context.close();
  context=null;

  // P0-5 Scenario A: Legacy v0.2.0 (1.0.0 + background.js without claim) warms persistent profile & ScriptCache,
  // then in-place upgrade to 2.0.0 + background.v2.js activates background.v2.js on FIRST launch and completes
  // /new#settings/usage + cedar_ember + kyc_status sync.
  await runInPlaceUpgradeRegression({deleteScriptCacheOnly:false});

  // P0-5 Scenario B: Legacy profile damaged by deleting ONLY Default/Service Worker/ScriptCache
  // self-heals on FIRST launch after upgrading to 2.0.0 + background.v2.js.
  await runInPlaceUpgradeRegression({deleteScriptCacheOnly:true});

  // P1-1 Scenario C: Real Chromium protocolVersion mismatch between stale v1 worker and new content.js
  // fast-fails via same-origin POST /{token}/bridge-diagnostic under production CSP without navigating to claude.ai.
  await runProtocolMismatchRegression();

  console.log('Synthetic quota integration passed: real MV3 navigation, in-place v0.2.0->v2 upgrade & ScriptCache damage self-heal, protocol mismatch diagnostic fast-fail, SPA /new#settings/usage rewrites, CF challenge reload & non-reload recheck, v2 cedar_ember fallback, worker stop/restart, one-org fingerprint match, expiry, challenge/identity rejection, timeout and body cap.');
}finally{
  for(const page of pages.values())if(!page.isClosed())await page.close();
  if(context)await context.close();
  await new Promise(done=>server.close(done));
  await rm(profile,{recursive:true,force:true});
  await rm(ledgerRoot,{recursive:true,force:true});
}

async function runInPlaceUpgradeRegression({deleteScriptCacheOnly}){
  const sourceBridgeDir=resolve(root,'browser-runtime/quota-bridge');
  const currentManifest=JSON.parse(await readFile(join(sourceBridgeDir,'manifest.json'),'utf8'));
  const upgradeProfile=await mkdtemp(join(tmpdir(),deleteScriptCacheOnly?'claude-local-quota-damaged-':'claude-local-quota-upgrade-'));
  const upgradeExt=join(upgradeProfile,'quota-bridge');
  let phaseCtx=null;
  try{
    await mkdir(upgradeExt,{recursive:true});
    const legacyManifest={
      manifest_version:3,
      name:currentManifest.name,
      version:'1.0.0',
      description:currentManifest.description,
      key:currentManifest.key,
      permissions:['storage'],
      host_permissions:['https://claude.ai/*','http://127.0.0.1/*'],
      content_scripts:[
        {matches:['http://127.0.0.1/*/browser.html'],js:['content.js'],run_at:'document_idle',all_frames:false},
        {matches:['https://claude.ai/settings/usage*'],js:['content.js'],run_at:'document_idle',all_frames:false}
      ],
      background:{service_worker:'background.js'}
    };
    const legacyBackground=`"use strict";
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message?.kind === "claude-local-quota-pair") {
    sendResponse({ paired: true });
    return true;
  }
});
`;
    const legacyContent=`"use strict"; /* simulated v0.2.0 legacy content script */`;
    await writeFile(join(upgradeExt,'manifest.json'),JSON.stringify(legacyManifest,null,2),'utf8');
    await writeFile(join(upgradeExt,'background.js'),legacyBackground,'utf8');
    await writeFile(join(upgradeExt,'content.js'),legacyContent,'utf8');

    // Phase 1: Warm persistent profile with simulated v0.2.0 extension so Service Worker Database + ScriptCache persist on disk.
    phaseCtx=await chromium.launchPersistentContext(upgradeProfile,{
      executablePath,headless:true,ignoreHTTPSErrors:true,
      args:[`--disable-extensions-except=${upgradeExt}`,`--load-extension=${upgradeExt}`,'--no-first-run','--no-default-browser-check','--disable-background-networking','--no-proxy-server']
    });
    const legacyWorker=phaseCtx.serviceWorkers()[0]||await phaseCtx.waitForEvent('serviceworker',{timeout:15000});
    assert.equal(legacyWorker.url(),'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg/background.js','legacy warmup must activate v0.2.0 background.js with fixed extension ID');
    await legacyWorker.evaluate(async()=>chrome.storage.session.set({legacyWarmup:true}));
    const warmPage=await phaseCtx.newPage();
    await warmPage.goto('about:blank');
    await new Promise(r=>setTimeout(r,300));
    await warmPage.close();
    await phaseCtx.close();
    phaseCtx=null;

    const swDbPath=join(upgradeProfile,'Default','Service Worker','Database');
    const swScriptCachePath=join(upgradeProfile,'Default','Service Worker','ScriptCache');
    await access(swDbPath);
    await access(swScriptCachePath);
    assert.ok((await readdir(swScriptCachePath)).length>0,'legacy warmup must persist real ScriptCache entries on disk');

    if(deleteScriptCacheOnly){
      // Simulate pre-P0-2 cache-clear damage: delete ONLY ScriptCache while leaving Database intact.
      await rm(swScriptCachePath,{recursive:true,force:true});
    }

    // Phase 2: In-place extension upgrade (mirroring deploy-local.ps1: overwrite manifest/content/background.v2.js and remove retired background.js).
    await rm(join(upgradeExt,'background.js'),{force:true});
    for(const file of ['manifest.json','background.v2.js','content.js']){
      await copyFile(join(sourceBridgeDir,file),join(upgradeExt,file));
    }

    // Phase 3: Relaunch on the SAME profile — FIRST launch must activate background.v2.js and complete full sync.
    phaseCtx=await chromium.launchPersistentContext(upgradeProfile,{
      executablePath,headless:true,ignoreHTTPSErrors:true,
      args:[`--disable-extensions-except=${upgradeExt}`,`--load-extension=${upgradeExt}`,'--no-first-run','--no-default-browser-check','--disable-background-networking','--no-proxy-server']
    });
    const upgradedWorker=phaseCtx.serviceWorkers()[0]||await phaseCtx.waitForEvent('serviceworker',{timeout:15000});
    assert.equal(upgradedWorker.url(),'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg/background.v2.js','first launch after upgrade must activate background.v2.js');
    assert.ok(!phaseCtx.serviceWorkers().some(w=>w.url().endsWith('/background.js')),'retired background.js worker must not remain active');

    await phaseCtx.route('**/*',async route=>{
      const url=new URL(route.request().url());
      if(url.protocol==='chrome-extension:'||(url.protocol==='http:'&&url.hostname==='127.0.0.1')){
        await route.continue();return;
      }
      if(url.origin!=='https://claude.ai'){await route.abort();return;}
      if(url.pathname==='/settings/usage'||url.pathname==='/new'){
        await route.fulfill({
          status:200,contentType:'text/html',headers:{'Cache-Control':'no-store'},
          body:'<!doctype html><head><script>history.replaceState(null,"","/new#settings/usage");</script></head><title>New session - Claude</title>'
        });return;
      }
      if(url.pathname==='/api/account'){
        if(!url.searchParams.get('parts')){
          await route.fulfill({status:404,contentType:'application/json',body:'{}'});return;
        }
        await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
          uuid:account,email_address:email,memberships:[{organization:{uuid:organization}}]
        })});return;
      }
      if(url.pathname===`/api/organizations/${organization}/kyc_status`){
        await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
          status:'NOT_REQUIRED',check_kind:'identity',vendor_inquiry_id:'secret-drop',vendor_inquiry_url:'https://secret.invalid'
        })});return;
      }
      if(url.pathname===`/api/organizations/${organization}/usage`){
        if(url.searchParams.get('at_wall')==='1'){
          await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
            five_hour:{utilization:14,resets_at:'2027-01-01T00:00:00Z'},
            seven_day:{utilization:31,resets_at:'2027-01-05T00:00:00Z'}
          })});return;
        }
        await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
          five_hour:{utilization:14,resets_at:'2027-01-01T00:00:00Z'},
          seven_day:{utilization:31,resets_at:'2027-01-05T00:00:00Z'},
          cedar_ember:{eligible:true,grants:[{resets_left:4,ends_at:'2028-01-01T00:00:00Z'}]}
        })});return;
      }
      await route.fulfill({status:404,contentType:'application/json',body:'{}'});
    });

    const beforeCount=callbacks.length;
    const nonce=(nextTicket++).toString(16).padStart(48,'0');
    const page=await phaseCtx.newPage();
    await page.goto(`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`,{waitUntil:'commit',timeout:30000});
    await waitFor(()=>callbacks.length>beforeCount,12_000);
    const cb=callbacks.at(-1);
    assert.equal(page.url(),'https://claude.ai/new#settings/usage');
    assert.equal(cb.origin,'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg');
    assert.equal(cb.body.account_uuid,account);
    assert.equal(cb.body.organization_uuid,organization);
    assert.equal(cb.body.usage.cedar_ember.grants[0].resets_left,4);
    assert.deepEqual(cb.body.kyc_status,{status:'not_required',check_kind:'identity'});
    assert.ok(!JSON.stringify(cb.body).includes('secret'));
    assert.ok(!JSON.stringify(cb.body).includes('vendor_inquiry'));
    await page.close();
  }finally{
    if(phaseCtx)await phaseCtx.close();
    await rm(upgradeProfile,{recursive:true,force:true});
  }
}

async function runProtocolMismatchRegression(){
  const sourceBridgeDir=resolve(root,'browser-runtime/quota-bridge');
  const currentManifest=JSON.parse(await readFile(join(sourceBridgeDir,'manifest.json'),'utf8'));
  const mismatchProfile=await mkdtemp(join(tmpdir(),'claude-local-quota-mismatch-'));
  const mismatchExt=join(mismatchProfile,'quota-bridge');
  let mismatchCtx=null;
  try{
    await mkdir(mismatchExt,{recursive:true});
    const mixedManifest={
      ...currentManifest,
      version:'1.0.0',
      background:{service_worker:'background.js'}
    };
    const staleWorkerCode=`"use strict";
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message?.kind === "claude-local-quota-pair") {
    sendResponse({ paired: true });
    return true;
  }
});
`;
    await writeFile(join(mismatchExt,'manifest.json'),JSON.stringify(mixedManifest,null,2),'utf8');
    await writeFile(join(mismatchExt,'background.js'),staleWorkerCode,'utf8');
    await copyFile(join(sourceBridgeDir,'content.js'),join(mismatchExt,'content.js'));

    mismatchCtx=await chromium.launchPersistentContext(mismatchProfile,{
      executablePath,headless:true,ignoreHTTPSErrors:true,
      args:[`--disable-extensions-except=${mismatchExt}`,`--load-extension=${mismatchExt}`,'--no-first-run','--no-default-browser-check','--disable-background-networking','--no-proxy-server']
    });
    if(!mismatchCtx.serviceWorkers().length)await mismatchCtx.waitForEvent('serviceworker',{timeout:15000});
    let claudeAttempts=0;
    await mismatchCtx.route('**/*',async route=>{
      const url=new URL(route.request().url());
      if(url.protocol==='chrome-extension:'||(url.protocol==='http:'&&url.hostname==='127.0.0.1')){
        await route.continue();return;
      }
      if(url.origin==='https://claude.ai')claudeAttempts+=1;
      await route.abort();
    });
    const beforeDiag=diagnostics.length;
    const beforeCb=callbacks.length;
    const nonce=(nextTicket++).toString(16).padStart(48,'0');
    const page=await mismatchCtx.newPage();
    await page.goto(`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`,{waitUntil:'domcontentloaded',timeout:15000});
    await waitFor(()=>diagnostics.length>beforeDiag,5000);
    const diag=diagnostics.at(-1);
    assert.equal(diag.path,`/${nonce}/bridge-diagnostic`);
    assert.equal(diag.origin,`http://127.0.0.1:${port}`);
    assert.equal(diag.contentType,'application/json');
    assert.deepEqual(diag.body,{nonce,reason:'bridge_version_mismatch'});
    assert.equal(claudeAttempts,0,'protocol mismatch must never navigate to claude.ai');
    assert.equal(callbacks.length,beforeCb,'protocol mismatch must never post to /quota-sync');
    assert.ok(page.url().startsWith(`http://127.0.0.1:${port}/${nonce}/browser.html`));
    await page.waitForSelector('[data-bridge-version-mismatch="true"]',{timeout:3000});
    await page.close();
  }finally{
    if(mismatchCtx)await mismatchCtx.close();
    await rm(mismatchProfile,{recursive:true,force:true});
  }
}

async function waitFor(predicate,timeoutMs){
  const started=Date.now();
  while(Date.now()-started<timeoutMs){if(await predicate())return;await new Promise(resolveDelay=>setTimeout(resolveDelay,25));}
  assert.fail('timed out waiting for synthetic quota bridge callback');
}
async function waitForValue(value,timeoutMs,label){
  const started=Date.now();
  while(Date.now()-started<timeoutMs){const result=value();if(result!==undefined)return result;await new Promise(resolveDelay=>setTimeout(resolveDelay,20));}
  assert.fail(`timed out waiting for ${label}`);
}
async function waitForTargetState(session,previousTargetId,expectReplacement,timeoutMs=10000){
  const started=Date.now();
  while(Date.now()-started<timeoutMs){
    const {targetInfos}=await session.send('Target.getTargets');
    const workers=targetInfos.filter(item=>item.type==='service_worker'&&item.url.endsWith('/background.v2.js'));
    if(expectReplacement){
      const replacement=workers[0];
      if(replacement)return replacement;
    }else if(!workers.some(item=>item.targetId===previousTargetId))return true;
    await new Promise(resolveDelay=>setTimeout(resolveDelay,25));
  }
  assert.fail(expectReplacement?'timed out waiting for a new MV3 worker target':'timed out waiting for the old MV3 worker target to stop');
}
