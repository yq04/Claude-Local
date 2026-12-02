// [INPUT]: Fixed MV3 extension, pinned Chromium, and synthetic API fixtures.
// [OUTPUT]: Local assertions for pairing, one-shot delivery, and payload allowlisting.
// [POS]: Synthetic browser bridge regression; never signs in or contacts a real account.
// [PROTOCOL]: Update scripts/CLAUDE.md when changing this test.
import assert from 'node:assert/strict';
import {mkdtemp,readFile,rm} from 'node:fs/promises';
import {createServer} from 'node:http';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {runInNewContext} from 'node:vm';

const root=fileURLToPath(new URL('../',import.meta.url));
const extension=resolve(root,'browser-runtime/quota-bridge');
const executablePath=resolve(root,'browser-runtime/WindowsBrowser/chrome.exe');
const {chromium}=await import(pathToFileURL(resolve(root,'node_modules/playwright-core/index.mjs')).href);
const nonce='0123456789abcdef0123456789abcdef0123456789abcdef';
const account='11111111-1111-4111-8111-111111111111';
const organization='22222222-2222-4222-8222-222222222222';
const otherOrganization='33333333-3333-4333-8333-333333333333';
const email='private@example.invalid';
const quotaIdentity=createHash('sha256').update(JSON.stringify([account,email,organization])).digest('hex');
let received=[];const receivedOrigins=[];
const retryNonce='222233334444555566667777888899990000aaaabbbbcccc';
const httpErrNonce='33334444555566667777888899990000aaaabbbbccccdddd';
let retryHits=0;let httpErrHits=0;
const server=createServer((request,response)=>{
  if(request.method==='OPTIONS'){
    response.writeHead(204,{'Access-Control-Allow-Origin':request.headers.origin||'null','Access-Control-Allow-Methods':'POST','Access-Control-Allow-Headers':'content-type'});response.end();return;
  }
  if(/^\/[a-f0-9]{48}\/browser\.html$/.test(request.url)){response.writeHead(200,{'Content-Type':'text/html'});response.end('<!doctype html><title>fixture</title>');return;}
  if(/^\/[a-f0-9]{48}\/quota-sync$/.test(request.url)&&request.method==='POST'){
    if(request.url===`/${retryNonce}/quota-sync`){
      retryHits+=1;
      if(retryHits===1){
        request.socket.destroy();
        return;
      }
    }
    if(request.url===`/${httpErrNonce}/quota-sync`){
      httpErrHits+=1;
      response.writeHead(500,{'Access-Control-Allow-Origin':request.headers.origin||'null'});
      response.end('server error');
      return;
    }
    let body='';request.setEncoding('utf8');request.on('data',chunk=>body+=chunk);request.on('end',()=>{
      try{received.push(JSON.parse(body));receivedOrigins.push(request.headers.origin);response.writeHead(200,{'Access-Control-Allow-Origin':request.headers.origin||'null','Content-Type':'application/json'});response.end('{"ok":true}');}
      catch{response.writeHead(400);response.end();}
    });return;
  }
  response.writeHead(404);response.end();
});
await new Promise(resolveListen=>server.listen(0,'127.0.0.1',resolveListen));
const port=server.address().port;
const profile=await mkdtemp(join(tmpdir(),'claude-local-quota-bridge-'));
let context;
try{
  context=await chromium.launchPersistentContext(profile,{
    executablePath,headless:true,ignoreHTTPSErrors:true,
    args:[`--disable-extensions-except=${extension}`,`--load-extension=${extension}`,'--no-first-run','--no-default-browser-check']
  });
  const workers=context.serviceWorkers()[0]||await context.waitForEvent('serviceworker',{timeout:15000});
  assert.ok(workers.url().endsWith('/background.v2.js'),`expected versioned background.v2.js worker, got ${workers.url()}`);
  const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
  const claudeUrl='https://claude.ai/settings/usage';
  let outbound;
  const paired=await workers.evaluate(async({nonce,localUrl,quotaIdentity})=>{
    const sender={id:chrome.runtime.id,frameId:0,tab:{id:7,url:localUrl}};
    const subframeRejected=await pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:1,tab:{id:7,url:localUrl}});
    return {
      subframeRejected,
      first:await pair({nonce,quotaIdentity},sender),
      duplicate:await pair({nonce,quotaIdentity},sender)
    };
  },{nonce,localUrl,quotaIdentity});
  assert.deepEqual(paired,{subframeRejected:{paired:false},first:{paired:true,protocolVersion:2},duplicate:{paired:false}});
  const queried=[];
  const fakeResponses={
    '/api/account':{account:{uuid:account,email_address:email},unrelated:'drop'},
    '/api/account_profile':null,
    '/api/organizations':[{uuid:otherOrganization,name:'Private Other Organization'},{id:organization,name:'Private Organization'}],
    [`/api/organizations/${organization}/subscription_details`]:null,
    [`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`]:{five_hour:{utilization:23,resets_at:'2027-01-01T00:00:00Z',private:'drop'},seven_day:{utilization:44,resets_at:'2027-01-05T00:00:00Z'},cedar_ember:{eligible:true,grants:[{resets_left:3,starts_at:'2026-01-01T00:00:00Z',ends_at:'2028-01-01T00:00:00Z',paused:false,secret:'must-not-leak'}],private:'drop'}}
  };
  const content=await readFile(join(extension,'content.js'),'utf8');
  const windowObj={};
  windowObj.top=windowObj;
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,setTimeout,clearTimeout,TextDecoder,location:{href:claudeUrl,origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:''},
    fetch:async path=>{queried.push(path);return {ok:Object.hasOwn(fakeResponses,path)&&fakeResponses[path]!==null,json:async()=>fakeResponses[path]};},
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:7,url:claudeUrl}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        outbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<30&&!outbound;i++)await new Promise(resolveWait=>setTimeout(resolveWait,10));
  assert.equal(outbound?.kind,'claude-local-quota-snapshot');

  // Negative check 1: Forged location.hash without tab-bound claim must never trigger fetch or match.
  const forgedQueried=[];
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,setTimeout,clearTimeout,TextDecoder,
    location:{href:`${claudeUrl}#claude-local-sync=${nonce}`,origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:`#claude-local-sync=${nonce}`},
    fetch:async path=>{forgedQueried.push(path);return {ok:false};},
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:7,url:claudeUrl}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      return {matched:null};
    }}},
    encodeURIComponent
  });
  assert.equal(forgedQueried.length,0,'forged location.hash without paired tab claim must not fetch');

  // Negative check 2: Non-zero frameId must be rejected by claimTabTask / matchCandidates / deliver.
  const subframeClaim=await workers.evaluate(async({claudeUrl})=>{
    return claimTabTask({},{id:chrome.runtime.id,frameId:1,tab:{id:7,url:claudeUrl}});
  },{claudeUrl});
  assert.deepEqual(subframeClaim,{nonce:null});

  const mismatchNonce='abcdef0123456789abcdef0123456789abcdef0123456789';
  const mismatchHash=createHash('sha256').update(JSON.stringify([account,email,otherOrganization])).digest('hex');
  const mismatch=await workers.evaluate(async({nonce,hash,port,account,email,organization})=>{
    const local=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${hash}`;
    const sender={id:chrome.runtime.id,frameId:0,tab:{id:8,url:local}};
    await pair({nonce,quotaIdentity:hash},sender);
    return matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[account],emails:[email],organizationUuids:[organization]},
      {id:chrome.runtime.id,frameId:0,tab:{id:8,url:'https://claude.ai/settings/usage'}});
  },{nonce:mismatchNonce,hash:mismatchHash,port,account,email,organization});
  assert.deepEqual(mismatch,{matched:null},'unbound identity fingerprint must not select an organization');
  const differentMember='44444444-4444-4444-8444-444444444444';
  const memberMismatch=await workers.evaluate(async({nonce,hash,port,differentMember,email,organization})=>{
    const local=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${hash}`;
    await pair({nonce,quotaIdentity:hash},{id:chrome.runtime.id,frameId:0,tab:{id:9,url:local}});
    return matchCandidates({kind:'claude-local-quota-candidates',nonce,
      accountUuids:[differentMember],emails:[email],organizationUuids:[organization]},
      {id:chrome.runtime.id,frameId:0,tab:{id:9,url:'https://claude.ai/settings/usage'}});
  },{nonce:'bcdef0123456789abcdef0123456789abcdef0123456789a',hash:quotaIdentity,port,differentMember,email,organization});
  assert.deepEqual(memberMismatch,{matched:null},'same organization with another member must not match');
  const missingAccount=await workers.evaluate(async({nonce,hash,port,email,organization})=>{
    const local=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${hash}`;
    await pair({nonce,quotaIdentity:hash},{id:chrome.runtime.id,frameId:0,tab:{id:10,url:local}});
    return matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[],emails:[email],organizationUuids:[organization]},
      {id:chrome.runtime.id,frameId:0,tab:{id:10,url:'https://claude.ai/settings/usage'}});
  },{nonce:'cdef0123456789abcdef0123456789abcdef0123456789ab',hash:quotaIdentity,port,email,organization});
  assert.deepEqual(missingAccount,{matched:null},'organization and email without account UUID must not match');
  const snapshot=outbound.snapshot;
  assert.equal(received.length,1,'paired flow should post once');
  assert.equal(receivedOrigins[0],'chrome-extension://ejcmmmehjkifepdoejgbaleeogcfagjg','The real extension callback must supply the fixed origin required by the native receiver');
  const body=received[0];
  assert.deepEqual(Object.keys(body).sort(),['account_uuid','nonce','organization_uuid','usage']);
  assert.equal(body.subscription_details,undefined,'subscription 403 must not discard successful usage');
  assert.deepEqual(body.usage,{five_hour:{utilization:23,resets_at:'2027-01-01T00:00:00Z'},seven_day:{utilization:44,resets_at:'2027-01-05T00:00:00Z'},cedar_ember:{eligible:true,grants:[{resets_left:3,starts_at:'2026-01-01T00:00:00Z',ends_at:'2028-01-01T00:00:00Z',paused:false}]}});
  assert.equal(body.account_uuid,account);assert.equal(body.organization_uuid,organization);
  assert.ok(queried.includes(`/api/organizations/${organization}/subscription_details`));
  assert.ok(queried.includes(`/api/organizations/${organization}/kyc_status`));
  assert.ok(queried.includes(`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`));
  assert.ok(!queried.some((path)=>path.includes(otherOrganization)),'unmatched organization must never be queried');
  assert.ok(!JSON.stringify(body).includes('secret'));
  assert.ok(new URL(workers.url()).host,'MV3 extension should be loaded');

  const kycNonce='1111222233334444555566667777888899990000aaaabbbb';
  const kycLocalUrl=`http://127.0.0.1:${port}/${kycNonce}/browser.html#quota-sync=${kycNonce}&quota_identity=${quotaIdentity}`;
  const kycClaudeUrl='https://claude.ai/settings/usage';
  const kycPair=await workers.evaluate(async({nonce,localUrl,quotaIdentity})=>{
    const sender={id:chrome.runtime.id,frameId:0,tab:{id:11,url:localUrl}};
    return pair({nonce,quotaIdentity},sender);
  },{nonce:kycNonce,localUrl:kycLocalUrl,quotaIdentity});
  assert.deepEqual(kycPair,{paired:true,protocolVersion:2});

  let kycOutbound;
  const kycQueried=[];
  const kycResponses={
    '/api/account':{account:{uuid:account,email_address:email}},
    '/api/account_profile':null,
    '/api/organizations':[{id:organization,name:'Private Organization'}],
    [`/api/organizations/${organization}/subscription_details`]:null,
    [`/api/organizations/${organization}/kyc_status`]:{
      status:'not_required',
      check_kind:'identity',
      vendor_inquiry_id:'secret-id',
      vendor_inquiry_url:'https://secret.invalid/v'
    },
    [`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`]:{
      five_hour:{utilization:23,resets_at:'2027-01-01T00:00:00Z'}
    }
  };
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,setTimeout,clearTimeout,TextDecoder,location:{href:kycClaudeUrl,origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:''},
    fetch:async path=>{kycQueried.push(path);return {ok:Object.hasOwn(kycResponses,path)&&kycResponses[path]!==null,json:async()=>kycResponses[path]};},
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:11,url:kycClaudeUrl}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        kycOutbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<30&&!kycOutbound;i++)await new Promise(resolveWait=>setTimeout(resolveWait,10));
  assert.equal(kycOutbound?.kind,'claude-local-quota-snapshot');
  assert.deepEqual(JSON.parse(JSON.stringify(kycOutbound?.snapshot?.kyc_status)),{status:'not_required',check_kind:'identity'});
  assert.equal(received.length,2,'second paired flow should post once');
  const kycBody=received[1];
  assert.deepEqual(Object.keys(kycBody).sort(),['account_uuid','kyc_status','nonce','organization_uuid','usage']);
  assert.deepEqual(kycBody.kyc_status,{status:'not_required',check_kind:'identity'});
  assert.ok(kycQueried.includes(`/api/organizations/${organization}/kyc_status`));
  assert.ok(!JSON.stringify(kycBody).includes('vendor_inquiry'));
  assert.ok(!JSON.stringify(kycBody).includes('secret'));
  assert.ok(!JSON.stringify(kycOutbound).includes('secret'));

  // G6 check 1: Transient connection drop (TypeError in fetch) retries with backoff and delivers once, while blocking replay.
  const retryPair=await workers.evaluate(async({nonce,port,quotaIdentity,account,email,organization})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    const tabSender={id:chrome.runtime.id,frameId:0,tab:{id:12,url:localUrl}};
    const pairedRes=await pair({nonce,quotaIdentity},tabSender);
    const claudeSender={id:chrome.runtime.id,frameId:0,tab:{id:12,url:'https://claude.ai/settings/usage'}};
    const claimed=await claimTabTask({},claudeSender);
    const matched=await matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[account],emails:[email],organizationUuids:[organization]},claudeSender);
    const deliverRes=await deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,account_uuid:account,organization_uuid:organization,usage:{five_hour:{utilization:15,resets_at:'2027-01-01T00:00:00Z'}}}},claudeSender);
    const replayRes=await deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,account_uuid:account,organization_uuid:organization,usage:{five_hour:{utilization:15,resets_at:'2027-01-01T00:00:00Z'}}}},claudeSender);
    return {pairedRes,claimed,matched,deliverRes,replayRes};
  },{nonce:retryNonce,port,quotaIdentity,account,email,organization});
  assert.deepEqual(retryPair.pairedRes,{paired:true,protocolVersion:2});
  assert.deepEqual(retryPair.claimed,{nonce:retryNonce});
  assert.deepEqual(retryPair.deliverRes,{ok:true});
  assert.deepEqual(retryPair.replayRes,{ok:false});
  assert.equal(retryHits,2,'transient connection drop must trigger bounded retry and succeed on second attempt');
  assert.equal(received.length,3,'retried delivery must be recorded once');

  // G6 check 2: HTTP 500 response must NOT retry and must return { ok: false }.
  const httpErrPair=await workers.evaluate(async({nonce,port,quotaIdentity,account,email,organization})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    await pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:13,url:localUrl}});
    const claudeSender={id:chrome.runtime.id,frameId:0,tab:{id:13,url:'https://claude.ai/settings/usage'}};
    await claimTabTask({},claudeSender);
    await matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[account],emails:[email],organizationUuids:[organization]},claudeSender);
    return deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,account_uuid:account,organization_uuid:organization,usage:{five_hour:{utilization:15,resets_at:'2027-01-01T00:00:00Z'}}}},claudeSender);
  },{nonce:httpErrNonce,port,quotaIdentity,account,email,organization});
  assert.deepEqual(httpErrPair,{ok:false});
  assert.equal(httpErrHits,1,'HTTP 5xx response must not be retried');

  // SPA rewrite check 1: /settings/usage -> /new#settings/usage mid-flight (claim on /settings/usage, match & deliver on /new#settings/usage)
  const spaNonce='4444555566667777888899990000aaaabbbbccccddddeeee';
  const spaResult=await workers.evaluate(async({nonce,port,quotaIdentity,account,email,organization})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    await pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:14,url:localUrl}});
    // Ordinary /new chat page (no #settings/usage) must NOT claim the tab task
    const plainNewClaim=await claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:14,url:'https://claude.ai/new'}});
    // /new#settings/usage MUST claim, match, and deliver
    const spaSender={id:chrome.runtime.id,frameId:0,tab:{id:14,url:'https://claude.ai/new#settings/usage'}};
    const spaClaim=await claimTabTask({},spaSender);
    const spaMatch=await matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[account],emails:[email],organizationUuids:[organization]},spaSender);
    const spaDeliver=await deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,account_uuid:account,organization_uuid:organization,usage:{five_hour:{utilization:8,resets_at:'2027-01-01T00:00:00Z'},cedar_ember:{eligible:true,grants:[{resets_left:3,starts_at:'2026-01-01T00:00:00Z',ends_at:'2028-01-01T00:00:00Z',paused:false}]}}}},spaSender);
    const postDeliverClaim=await claimTabTask({},spaSender);
    return {plainNewClaim,spaClaim,spaMatch,spaDeliver,postDeliverClaim};
  },{nonce:spaNonce,port,quotaIdentity,account,email,organization});
  assert.deepEqual(spaResult.plainNewClaim,{nonce:null},'ordinary /new without #settings/usage must not claim task');
  assert.deepEqual(spaResult.spaClaim,{nonce:spaNonce},'/new#settings/usage must be able to claim task');
  assert.deepEqual(spaResult.spaMatch,{matched:{account_uuid:account,organization_uuid:organization}});
  assert.deepEqual(spaResult.spaDeliver,{ok:true},'deliver on /new#settings/usage must succeed');
  assert.deepEqual(spaResult.postDeliverClaim,{nonce:null},'tab claim must be consumed after delivery');
  assert.equal(received.length,4,'SPA-rewritten /new#settings/usage flow must deliver once');

  // SPA rewrite check 2: allowlisted failure delivery must NOT be silently dropped when URL already changed to /new#settings/usage
  const spaFailNonce='555566667777888899990000aaaabbbbccccddddeeeeffff';
  const spaFailRes=await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    await pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:15,url:localUrl}});
    const claim=await claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:15,url:'https://claude.ai/settings/usage'}});
    const deliverFail=await deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,failure:'web_access_denied'}},{id:chrome.runtime.id,frameId:0,tab:{id:15,url:'https://claude.ai/new#settings/usage'}});
    return {claim,deliverFail};
  },{nonce:spaFailNonce,port,quotaIdentity});
  assert.deepEqual(spaFailRes.claim,{nonce:spaFailNonce});
  assert.deepEqual(spaFailRes.deliverFail,{ok:true},'allowlisted failure callback on /new#settings/usage must be delivered');
  assert.equal(received.at(-1).failure,'web_access_denied');

  // Challenge reload non-burn check: claiming on initial load (e.g. Cloudflare challenge) without deliver keeps ticket alive for post-challenge reload
  const cfNonce='66667777888899990000aaaabbbbccccddddeeeeffff1111';
  const cfRes=await workers.evaluate(async({nonce,port,quotaIdentity,account,email,organization})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    await pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:localUrl}});
    const firstClaim=await claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:'https://claude.ai/settings/usage'}});
    const secondClaim=await claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:'https://claude.ai/new#settings/usage'}});
    const matched=await matchCandidates({kind:'claude-local-quota-candidates',nonce,accountUuids:[account],emails:[email],organizationUuids:[organization]},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:'https://claude.ai/new#settings/usage'}});
    const delivered=await deliver({kind:'claude-local-quota-snapshot',nonce,snapshot:{nonce,account_uuid:account,organization_uuid:organization,usage:{five_hour:{utilization:12,resets_at:'2027-01-01T00:00:00Z'}}}},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:'https://claude.ai/new#settings/usage'}});
    const thirdClaim=await claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:16,url:'https://claude.ai/new#settings/usage'}});
    return {firstClaim,secondClaim,matched,delivered,thirdClaim};
  },{nonce:cfNonce,port,quotaIdentity,account,email,organization});
  assert.deepEqual(cfRes.firstClaim,{nonce:cfNonce});
  assert.deepEqual(cfRes.secondClaim,{nonce:cfNonce},'undelivered claim must survive Cloudflare challenge reload');
  assert.deepEqual(cfRes.delivered,{ok:true});
  assert.deepEqual(cfRes.thirdClaim,{nonce:null},'post-delivery claim must return null');

  // Regression check 1: Normal claude.ai 200 OK page embedding Cloudflare jsd/main.js MUST NOT swallow Round-1 403 error into 45s timeout.
  const jsdNonce='7777888899990000aaaabbbbccccddddeeeeffff11112222';
  const jsdPair=await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:17,url:localUrl}});
  },{nonce:jsdNonce,port,quotaIdentity});
  assert.deepEqual(jsdPair,{paired:true,protocolVersion:2});
  let jsdOutbound;
  await runInNewContext(content,{
    window:windowObj,
    document:{
      title:'New session - Claude',
      readyState:'complete',
      getElementById:()=>null,
      querySelector:sel=>sel.includes('challenge-platform')?{tagName:'SCRIPT'}:null
    },
    URL,AbortController,setTimeout,clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/new#settings/usage',origin:'https://claude.ai',pathname:'/new',search:'',hash:'#settings/usage'},
    fetch:async ()=>({ok:false,status:403,headers:{get:()=>null}}),
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:17,url:'https://claude.ai/new#settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        jsdOutbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<30&&!jsdOutbound;i++)await new Promise(resolveWait=>setTimeout(resolveWait,10));
  assert.equal(jsdOutbound?.snapshot?.failure,'web_access_denied','passive jsd script on normal claude.ai page must not swallow 403 into deadline_exceeded');

  // Regression check 2: claude.ai v2 /api/account?parts=identity + memberships + ?cedar_ember=1&skip_spend=1 fallback.
  const v2Nonce='888899990000aaaabbbbccccddddeeeeffff111122223333';
  const v2Pair=await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:18,url:localUrl}});
  },{nonce:v2Nonce,port,quotaIdentity});
  assert.deepEqual(v2Pair,{paired:true,protocolVersion:2});
  let v2Outbound;
  const v2Queried=[];
  const v2Responses={
    '/api/account?parts=identity':{
      uuid:account,
      email_address:email,
      memberships:[{organization:{uuid:organization,name:'V2 Org'}}]
    },
    [`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`]:{
      five_hour:{utilization:0,resets_at:null},
      seven_day:{utilization:27,resets_at:'2027-01-05T00:00:00Z'}
    },
    [`/api/organizations/${organization}/usage?cedar_ember=1&skip_spend=1`]:{
      five_hour:{utilization:0,resets_at:null},
      seven_day:{utilization:27,resets_at:'2027-01-05T00:00:00Z'},
      cedar_ember:{eligible:true,grants:[{resets_left:4,ends_at:'2028-01-01T00:00:00Z'}]}
    }
  };
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,setTimeout,clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/new#settings/usage',origin:'https://claude.ai',pathname:'/new',search:'',hash:'#settings/usage'},
    fetch:async path=>{
      v2Queried.push(path);
      if(!Object.hasOwn(v2Responses,path))return {ok:false,status:404,headers:{get:()=>null}};
      return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>v2Responses[path]};
    },
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:18,url:'https://claude.ai/new#settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        v2Outbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<30&&!v2Outbound;i++)await new Promise(resolveWait=>setTimeout(resolveWait,10));
  assert.equal(v2Outbound?.kind,'claude-local-quota-snapshot');
  assert.equal(v2Outbound?.snapshot?.usage?.cedar_ember?.grants?.[0]?.resets_left,4,'cedar_ember=1 fallback must supply reset cards');
  assert.ok(v2Queried.includes('/api/account?parts=identity'),'must fall back to /api/account?parts=identity when bare /api/account fails');
  assert.ok(v2Queried.includes(`/api/organizations/${organization}/usage?cedar_ember=1&skip_spend=1`),'must query cedar_ember=1 when at_wall omits cedar_ember');

  // Regression check 3 (P1-1): stale worker returning { paired: true } (missing or != 2 protocolVersion)
  // must NOT navigate to claude.ai, must render local notice, and must POST narrow bridge-diagnostic.
  for(const staleResp of [{paired:true},{paired:true,protocolVersion:1}]){
    const staleNonce='9999aaaabbbbccccddddeeeeffff11112222333344445555';
    const staleLocalUrl=`http://127.0.0.1:${port}/${staleNonce}/browser.html#quota-sync=${staleNonce}&quota_identity=${quotaIdentity}`;
    const assignedUrls=[];
    const diagPosts=[];
    let renderedAttr=null;
    const fakeBody={replaceChildren:node=>{renderedAttr=node.attrs?.['data-bridge-version-mismatch']||null;}};
    const fakeDoc={
      body:fakeBody,
      readyState:'complete',
      title:'',
      createElement:tag=>({
        tag,attrs:{},textContent:'',children:[],
        setAttribute(k,v){this.attrs[k]=v;},
        append(...items){this.children.push(...items);}
      })
    };
    await runInNewContext(content,{
      window:windowObj,
      document:fakeDoc,
      URL,URLSearchParams,AbortController,setTimeout,clearTimeout,TextDecoder,
      location:{href:staleLocalUrl,origin:`http://127.0.0.1:${port}`,pathname:`/${staleNonce}/browser.html`,search:'',hash:`#quota-sync=${staleNonce}&quota_identity=${quotaIdentity}`,assign:u=>assignedUrls.push(u)},
      fetch:async (u,init)=>{diagPosts.push({url:u,init});return {ok:true,status:200};},
      chrome:{runtime:{sendMessage:async ()=>staleResp}},
      encodeURIComponent
    });
    for(let i=0;i<30&&!diagPosts.length;i++)await new Promise(r=>setTimeout(r,10));
    assert.deepEqual(assignedUrls,[],'stale protocolVersion must never navigate to claude.ai');
    assert.equal(renderedAttr,'true','stale protocolVersion must render local mismatch notice');
    assert.equal(diagPosts.length,1);
    assert.equal(diagPosts[0].url,`http://127.0.0.1:${port}/${staleNonce}/bridge-diagnostic`);
    assert.equal(diagPosts[0].init.method,'POST');
    assert.equal(diagPosts[0].init.headers['Content-Type'],'application/json');
    assert.deepEqual(JSON.parse(diagPosts[0].init.body),{nonce:staleNonce,reason:'bridge_version_mismatch'});
  }

  // Regression check 4 (P1-2): non-reloading cf-mitigated: challenge performs one bounded safe recheck
  // without burning ticket, and leaves ticket unburned if challenge persists on recheck.
  const cfRecheckNonce='aaaa1111222233334444555566667777888899990000bbbb';
  const cfRecheckPair=await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:19,url:localUrl}});
  },{nonce:cfRecheckNonce,port,quotaIdentity});
  assert.deepEqual(cfRecheckPair,{paired:true,protocolVersion:2});
  let cfRecheckOutbound;
  let cfAccountCalls=0;
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,
    setTimeout:(fn,ms)=>setTimeout(fn,Math.min(ms,25)),
    clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/settings/usage',origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:''},
    fetch:async path=>{
      if(path==='/api/account'){
        cfAccountCalls+=1;
        if(cfAccountCalls===1){
          return {ok:false,status:403,headers:{get:k=>k.toLowerCase()==='cf-mitigated'?'challenge':null}};
        }
        return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({account:{uuid:account,email_address:email}})};
      }
      if(path==='/api/organizations')return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>[{uuid:organization}]};
      if(path===`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`)return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({five_hour:{utilization:11,resets_at:'2027-01-01T00:00:00Z'}})};
      return {ok:false,status:404,headers:{get:()=>null}};
    },
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:19,url:'https://claude.ai/settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        cfRecheckOutbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<40&&!cfRecheckOutbound;i++)await new Promise(r=>setTimeout(r,15));
  assert.equal(cfAccountCalls,3,'1 CF-mitigated attempt + 1 recheck identity + 1 post-usage identity recheck');
  assert.equal(cfRecheckOutbound?.snapshot?.usage?.five_hour?.utilization,11);

  const cfPersistNonce='bbbb1111222233334444555566667777888899990000cccc';
  await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:20,url:localUrl}});
  },{nonce:cfPersistNonce,port,quotaIdentity});
  let cfPersistOutbound=null;
  let cfPersistCalls=0;
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,
    setTimeout:(fn,ms)=>setTimeout(fn,Math.min(ms,25)),
    clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/settings/usage',origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:''},
    fetch:async path=>{
      if(path==='/api/account')cfPersistCalls+=1;
      return {ok:false,status:403,headers:{get:k=>k.toLowerCase()==='cf-mitigated'?'challenge':null}};
    },
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:20,url:'https://claude.ai/settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){cfPersistOutbound=message;return {ok:true};}
      return {paired:false};
    }}},
    encodeURIComponent
  });
  await new Promise(r=>setTimeout(r,120));
  assert.equal(cfPersistCalls,2,'persistent cf-mitigated challenge should stop after 1 bounded recheck');
  assert.equal(cfPersistOutbound,null,'persistent cf-mitigated challenge must never burn ticket with failure callback');
  const stillAliveClaim=await workers.evaluate(async()=>claimTabTask({},{id:chrome.runtime.id,frameId:0,tab:{id:20,url:'https://claude.ai/settings/usage'}}));
  assert.deepEqual(stillAliveClaim,{nonce:cfPersistNonce},'ticket must remain unburned after persistent cf challenge');

  // Regression check 5 (P1-2 hardening):
  // (a) /api/account 404 -> /api/account?parts=identity returning cf-mitigated: challenge must preserve cfMitigated and recover on recheck
  // (b) usage-stage /usage?at_wall=1 returning cf-mitigated: challenge must recover on recheck without burning ticket
  const cfFallbackNonce='cccc1111222233334444555566667777888899990000dddd';
  await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:21,url:localUrl}});
  },{nonce:cfFallbackNonce,port,quotaIdentity});
  let cfFallbackOutbound=null;
  let cfFallbackIdentityHits=0;
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,
    setTimeout:(fn,ms)=>setTimeout(fn,Math.min(ms,25)),
    clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/new#settings/usage',origin:'https://claude.ai',pathname:'/new',search:'',hash:'#settings/usage'},
    fetch:async path=>{
      if(path==='/api/account')return {ok:false,status:404,headers:{get:()=>null}};
      if(path==='/api/account?parts=identity'){
        cfFallbackIdentityHits+=1;
        if(cfFallbackIdentityHits===1){
          return {ok:false,status:403,headers:{get:k=>k.toLowerCase()==='cf-mitigated'?'challenge':null}};
        }
        return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({uuid:account,email_address:email,memberships:[{organization:{uuid:organization}}]})};
      }
      if(path===`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`)return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({five_hour:{utilization:19,resets_at:'2027-01-01T00:00:00Z'}})};
      return {ok:false,status:404,headers:{get:()=>null}};
    },
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:21,url:'https://claude.ai/new#settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        cfFallbackOutbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<40&&!cfFallbackOutbound;i++)await new Promise(r=>setTimeout(r,15));
  assert.equal(cfFallbackIdentityHits,3,'fallback /api/account?parts=identity cf-mitigated must trigger bounded recheck and complete sync');
  assert.equal(cfFallbackOutbound?.snapshot?.usage?.five_hour?.utilization,19);

  const cfUsageNonce='dddd1111222233334444555566667777888899990000eeee';
  await workers.evaluate(async({nonce,port,quotaIdentity})=>{
    const localUrl=`http://127.0.0.1:${port}/${nonce}/browser.html#quota-sync=${nonce}&quota_identity=${quotaIdentity}`;
    return pair({nonce,quotaIdentity},{id:chrome.runtime.id,frameId:0,tab:{id:22,url:localUrl}});
  },{nonce:cfUsageNonce,port,quotaIdentity});
  let cfUsageOutbound=null;
  let cfUsageHits=0;
  await runInNewContext(content,{
    window:windowObj,
    URL,AbortController,
    setTimeout:(fn,ms)=>setTimeout(fn,Math.min(ms,25)),
    clearTimeout,TextDecoder,
    location:{href:'https://claude.ai/settings/usage',origin:'https://claude.ai',pathname:'/settings/usage',search:'',hash:''},
    fetch:async path=>{
      if(path==='/api/account')return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({account:{uuid:account,email_address:email}})};
      if(path==='/api/organizations')return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>[{uuid:organization}]};
      if(path===`/api/organizations/${organization}/usage?at_wall=1&skip_spend=1`){
        cfUsageHits+=1;
        if(cfUsageHits===1){
          return {ok:false,status:403,headers:{get:k=>k.toLowerCase()==='cf-mitigated'?'challenge':null}};
        }
        return {ok:true,status:200,headers:{get:k=>k.toLowerCase()==='content-type'?'application/json':null},json:async()=>({five_hour:{utilization:29,resets_at:'2027-01-01T00:00:00Z'}})};
      }
      return {ok:false,status:404,headers:{get:()=>null}};
    },
    chrome:{runtime:{sendMessage:async message=>{
      const sender={id:workers.url().match(/^chrome-extension:\/\/([^/]+)/)[1],frameId:0,tab:{id:22,url:'https://claude.ai/settings/usage'}};
      if(message.kind==='claude-local-quota-claim')return workers.evaluate(({msg,sender})=>claimTabTask(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-candidates')return workers.evaluate(({msg,sender})=>matchCandidates(msg,sender),{msg:message,sender});
      if(message.kind==='claude-local-quota-snapshot'){
        cfUsageOutbound=message;
        return workers.evaluate(({msg,sender})=>deliver(msg,sender),{msg:message,sender});
      }
      return {paired:false};
    }}},
    encodeURIComponent
  });
  for(let i=0;i<40&&!cfUsageOutbound;i++)await new Promise(r=>setTimeout(r,15));
  assert.equal(cfUsageHits,2,'usage-stage cf-mitigated challenge must recover on bounded recheck without burning ticket');
  assert.equal(cfUsageOutbound?.snapshot?.usage?.five_hour?.utilization,29);

  console.log('Synthetic MV3 quota bridge passed: background.v2.js + protocolVersion=2 handshake/mismatch diagnostic, duplicate pairing rejected, SPA /new#settings/usage + challenge reload/recheck + jsd non-swallow + v2 fallback + bounded network retry verified, and filtered snapshot delivered once.');
}finally{
  if(context)await context.close();
  await new Promise(resolveClose=>server.close(resolveClose));
  await rm(profile,{recursive:true,force:true});
}
