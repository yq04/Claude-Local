/**
 * [INPUT]: 注入 HTTP 地理/分类响应、限流/超时/错误及合成 IPv4/IPv6。
 * [OUTPUT]: 地理备援、同 IP 严格布尔补充分类、32KiB上限和故障不覆盖地理结果的回归。
 * [POS]: 网络规则验证；不访问外网、不启动浏览器、不修改用户资料。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {test,expect} from 'bun:test';
import {parseExit,probeBrowserExit} from './browser-network';
import {classifyExitIsp} from './browser-model';
test('主服务限流后经同一浏览器请求备用服务',async()=>{
  const calls:string[]=[];
  const request=(async(url:string)=>{calls.push(String(url));return calls.length===1?new Response('',{status:429}):Response.json({ip:'203.0.113.1',country_code:'US',timezone:'America/New_York',org:'fixture'});});
  const exit=await probeBrowserExit(['https://primary.test/','https://backup.test/json/'],request);
  expect(calls.length).toBe(2);expect(exit.timezone).toBe('America/New_York');expect(exit.ip).toBe('203.0.113.1');
});
test('无效 IP 与失败响应不能被当作核验成功，保留 HTTP 原因',async()=>{
  expect(()=>parseExit({success:true,ip:'999.2.3.4',country_code:'US'})).toThrow();
  expect(()=>parseExit({success:false,ip:'203.0.113.1',country_code:'US'})).toThrow();
  for(const invalid of ['2001:db8::1]:80/evil','2001:db8::1]?x=1','2001:db8::1]#frag','[::1]@evil.test'])expect(()=>parseExit({ip:invalid,country_code:'JP'})).toThrow();
  expect(parseExit({ip:'2001:db8::1',country_code:'JP',timezone:'Asia/Tokyo'}).ip).toBe('2001:db8::1');
  const request=(async()=>new Response('',{status:429}));
  await expect(probeBrowserExit(['https://primary.test/','https://backup.test/'],request)).rejects.toThrow('HTTP 429');
});

test('出口解析提取 ASN 与机房 hosting 标识并区分 ISP 宽带与 IDC 机房',()=>{
  const residential=parseExit({ip:'203.0.113.10',country_code:'US',timezone:{id:'America/Los_Angeles'},connection:{asn:7922,isp:'Comcast Cable Communications'}});
  expect(residential.asn).toBe('AS7922');
  expect(classifyExitIsp(residential)).toBe('unknown');
  expect(classifyExitIsp({...residential,hosting:false})).toBe('isp');
  // P0-1 #3: single-source hosting=false without residential ASN/ISP or multi-source is_residential=true MUST NOT greenwash to 'isp'.
  expect(classifyExitIsp({...residential,isp:'',asn:undefined,hosting:false})).toBe('unknown');
  expect(classifyExitIsp({...residential,isp:'',asn:undefined,hosting:false,is_residential:true})).toBe('isp');
  const datacenter=parseExit({ip:'203.0.113.20',country_code:'US',timezone:'America/New_York',asn:'AS14061',org:'DigitalOcean, LLC'});
  expect(datacenter.asn).toBe('AS14061');
  expect(classifyExitIsp(datacenter)).toBe('hosting');
  const flagged=parseExit({ip:'203.0.113.30',country_code:'US',timezone:'America/New_York',org:'Custom Network',security:{hosting:true}});
  expect(flagged.hosting).toBe(true);
  expect(classifyExitIsp(flagged)).toBe('hosting');
});

const classifier='https://api.ipquery.io/';
const baseExit={ip:'203.0.113.10',country_code:'JP',city:'Tokyo',timezone:'Asia/Tokyo',connection:{asn:12345,isp:'Unlisted fixture carrier'}};
test('缺少机房字段时沿浏览器路由补充同 IP 分类并保留地理数据',async()=>{
  const calls:{url:string;options?:RequestInit}[]=[];
  const request=async(url:string,options?:RequestInit)=>{
    calls.push({url,options});
    return Response.json(calls.length===1?baseExit:{ip:baseExit.ip,risk:{is_datacenter:false},location:{country_code:'US'},isp:{org:'Ignored'}});
  };
  const exit=await probeBrowserExit(['https://primary.test/'],request,classifier);
  expect(calls.map(c=>c.url)).toEqual(['https://primary.test/',`${classifier}${baseExit.ip}?format=json`]);
  expect(calls[1].options).toMatchObject({credentials:'omit',referrerPolicy:'no-referrer',redirect:'error',cache:'no-store'});
  expect(calls[1].options?.signal).toBeInstanceOf(AbortSignal);
  expect(exit).toMatchObject({ip:baseExit.ip,country:'JP',city:'Tokyo',timezone:'Asia/Tokyo',isp:'Unlisted fixture carrier',asn:'AS12345',hosting:false,hosting_source:'ipquery'});
  expect(exit.hosting_error).toBeUndefined();
  // Unlisted carrier with single-source hosting=false stays 'unknown' until multi-source residential confirmation.
  expect(classifyExitIsp(exit)).toBe('unknown');
  expect(classifyExitIsp({...exit,is_residential:true})).toBe('isp');
});
test('明确机房标识不再查询，缺少分类目录的旧调用不新增请求',async()=>{
  for(const hosting of [true,false,undefined]){
    let calls=0;
    const exit=await probeBrowserExit(['https://primary.test/'],async()=>{calls++;return Response.json({...baseExit,hosting});},hosting===undefined?undefined:classifier);
    expect(calls).toBe(1);expect(exit.hosting).toBe(hosting);expect(exit.hosting_source).toBeUndefined();
  }
});
test('分类只接受相同 IPv6 地址与布尔字段',async()=>{
  let calls=0;
  const exit=await probeBrowserExit(['https://primary.test/'],async()=>Response.json(++calls===1?{...baseExit,ip:'2001:db8::1'}:{ip:'2001:0db8:0000:0000:0000:0000:0000:0001',risk:{is_datacenter:true}}),classifier);
  expect(exit.ip).toBe('2001:db8::1');expect(exit.hosting).toBe(true);expect(exit.hosting_source).toBe('ipquery');
});
test('分类故障仅留下受控原因，保留地理成功且不更换服务重试',async()=>{
  const cases:[()=>Response|Promise<Response>,string][]=[
    [()=>new Response('private external body',{status:429}),'rate_limited'],
    [()=>new Response('private external body',{status:503}),'http_error'],
    [()=>{throw new DOMException('private timeout message','TimeoutError');},'timeout'],
    [()=>{throw new TypeError('CORS private external message');},'network_error'],
    [()=>new Response('malformed private external body'),'invalid_response'],
    [()=>Response.json({ip:'203.0.113.11',risk:{is_datacenter:false}}),'ip_mismatch'],
    [()=>Response.json({ip:baseExit.ip,risk:{is_datacenter:'false'}}),'invalid_response'],
    [()=>Response.json({ip:baseExit.ip,risk:{}}),'invalid_response'],
    [()=>new Response('x'.repeat(32769)),'response_too_large'],
  ];
  for(const [reply,code] of cases){
    let calls=0;
    const exit=await probeBrowserExit(['https://primary.test/','https://unused.test/'],async()=>++calls===1?Response.json(baseExit):reply(),classifier);
    expect(calls).toBe(2);expect(exit).toMatchObject({ip:baseExit.ip,country:'JP',timezone:'Asia/Tokyo',hosting_error:code});
    expect(exit.hosting).toBeUndefined();expect(exit.hosting_source).toBeUndefined();expect(classifyExitIsp(exit)).toBe('unknown');
    expect(JSON.stringify(exit)).not.toContain('private');
  }
});

// ----- Windows 原生网页回报不能落入 Mac 分支或以错误版本通过 -----
test('Windows 设备核验接受真实 Win32 与标准 UA-CH UniversalApiContract 版本，拒绝其他平台、CPU 与不匹配版本', async () => {
    const {matchesDevice, matchesBrowserEngineVersion}=await import('./browser-model');
    const machine={platform:'windows',version:'10.0.26100',cores:4};
    const report={platform:'Win32',platform_version:'10.0.26100',cores:4};
    expect(matchesDevice(machine,report)).toBe(true);
    expect(matchesDevice(machine,{...report,platform_version:'19.0.0'})).toBe(true);
    expect(matchesDevice({platform:'windows',version:'10.0.22631.0',cores:4},{...report,platform_version:'15.0.0'})).toBe(true);
    expect(matchesDevice(machine,{...report,platform:'MacIntel'})).toBe(false);
    expect(matchesDevice(machine,{...report,platform:'Darwin'})).toBe(false);
    expect(matchesDevice(machine,{...report,cores:8})).toBe(false);
    expect(matchesDevice(machine,{...report,platform_version:'15.0.0'})).toBe(false);
    expect(matchesBrowserEngineVersion('148.0.7778.179','148.0.7778.215')).toBe(true);
    expect(matchesBrowserEngineVersion('148.0.7778.218','148.0.7778.215')).toBe(true);
    expect(matchesBrowserEngineVersion('147.0.7778.179','148.0.7778.215')).toBe(false);
});

test('多源地理响应（ipquery.io / ipinfo.io / api.ip.sb / get.geojs.io）准确解析并拒绝错误载荷',()=>{
  const ipq=parseExit({
    ip:'203.0.113.51',
    isp:{asn:'AS6079',org:'RCN',isp:'RCN'},
    location:{country:'United States',country_code:'US',city:'Ashburn',timezone:'America/New_York'},
    risk:{is_datacenter:false},
  });
  expect(ipq).toEqual({ip:'203.0.113.51',country:'US',city:'Ashburn',timezone:'America/New_York',isp:'RCN',asn:'AS6079',hosting:false});

  const ipinfo=parseExit({
    ip:'203.0.113.52',
    city:'Ashburn',
    country:'US',
    org:'AS6079 RCN',
    timezone:'America/New_York',
  });
  expect(ipinfo).toEqual({ip:'203.0.113.52',country:'US',city:'Ashburn',timezone:'America/New_York',isp:'RCN',asn:'AS6079'});

  const ipsb=parseExit({
    ip:'203.0.113.53',
    country_code:'US',
    country:'United States',
    city:'Ashburn',
    timezone:'America/New_York',
    asn:6079,
    isp:'Astound Broadband',
    organization:'Astound Broadband',
    asn_organization:'RCN',
  });
  expect(ipsb).toEqual({ip:'203.0.113.53',country:'US',city:'Ashburn',timezone:'America/New_York',isp:'Astound Broadband',asn:'AS6079'});

  const geojs=parseExit({
    ip:'203.0.113.54',
    country_code:'US',
    city:'Los Angeles',
    timezone:'America/Los_Angeles',
    asn:0,
    organization_name:'Fixture Broadband',
    organization:'AS0 Fixture Broadband',
  });
  expect(geojs).toEqual({ip:'203.0.113.54',country:'US',city:'Los Angeles',timezone:'America/Los_Angeles',isp:'Fixture Broadband'});
  expect(geojs.asn).toBeUndefined();

  expect(()=>parseExit({ip:'203.0.113.55',country:'United States'})).toThrow();
  expect(()=>parseExit({ip:'203.0.113.55',country_code:'USA',country:'US'})).toThrow();
  expect(()=>parseExit({ip:'203.0.113.55',country:'US',error:{title:'Rate limit exceeded'}})).toThrow();
});

test('api.ipquery.io 主服务单次返回全量地理与分类；其 429 时无缝切至备用源且不重复请求分类服务',async()=>{
  const directCalls:string[]=[];
  const directExit=await probeBrowserExit(
    ['https://api.ipquery.io/?format=json','https://ipinfo.io/json'],
    async(url:string)=>{
      directCalls.push(url);
      return Response.json({
        ip:'203.0.113.60',
        isp:{asn:'AS6079',org:'RCN',isp:'RCN'},
        location:{country_code:'US',city:'Ashburn',timezone:'America/New_York'},
        risk:{is_datacenter:false},
      });
    },
    classifier,
  );
  expect(directCalls).toEqual(['https://api.ipquery.io/?format=json']);
  expect(directExit).toMatchObject({ip:'203.0.113.60',country:'US',city:'Ashburn',timezone:'America/New_York',asn:'AS6079',isp:'RCN',hosting:false,hosting_source:'ipquery'});

  const fallbackCalls:string[]=[];
  const fallbackExit=await probeBrowserExit(
    ['https://api.ipquery.io/?format=json','https://ipinfo.io/json'],
    async(url:string)=>{
      fallbackCalls.push(url);
      if(fallbackCalls.length===1)return new Response('rate limit',{status:429});
      return Response.json({ip:'203.0.113.61',country:'US',city:'Ashburn',timezone:'America/New_York',org:'AS12345 Unlisted Carrier'});
    },
    classifier,
  );
  expect(fallbackCalls).toEqual(['https://api.ipquery.io/?format=json','https://ipinfo.io/json']);
  expect(fallbackExit).toMatchObject({ip:'203.0.113.61',country:'US',city:'Ashburn',timezone:'America/New_York',asn:'AS12345',isp:'Unlisted Carrier',hosting_error:'rate_limited'});
  expect(fallbackExit.hosting).toBeUndefined();

  const htmlAndNetErr=probeBrowserExit(
    ['https://api.ipquery.io/?format=json','https://ipinfo.io/json','https://api.ip.sb/geoip'],
    async(url:string)=>{
      if(url.includes('ipquery'))return new Response('<html>Just a moment...</html>',{status:200});
      if(url.includes('ipinfo'))throw new TypeError('Failed to fetch');
      throw new DOMException('timed out','TimeoutError');
    },
    classifier,
  );
  await expect(htmlAndNetErr).rejects.toThrow('api.ipquery.io：出口检测返回无效数据；ipinfo.io：网络连接失败；api.ip.sb：请求超时');
});

test('P0-1 收紧住宅白名单、阻断 Tier-1 骨干网/广播段/非住宅/脏子网/RIR 冲突并合并本地多源验纯',async()=>{
  const {classifyBrowserExitIsp,getExitPurityRiskReason,hasRirGeoConflict}=await import('./browser-model');
  const {mergeExitPuritySignals}=await import('./browser-network');

  // Exact :7901-style European RIPE IPXO / Verizon-Business / NTT America AS2914 broadcast block MUST be hard-blocked.
  const leasedBroadcast={
    ip:'198.51.100.79',
    country:'US',
    city:'Los Angeles',
    timezone:'America/Los_Angeles',
    isp:'VERIZON-BUSINESS',
    asn:'AS2914',
    hosting:false,
    is_broadcast:true,
    is_residential:false,
    subnet_proxy_count:12,
    rir:'RIPE',
  };
  expect(classifyExitIsp(leasedBroadcast)).toBe('hosting');
  expect(classifyBrowserExitIsp(leasedBroadcast)).toBe('hosting');
  expect(getExitPurityRiskReason(leasedBroadcast)).toBe('broadcast');

  // Tier-1 transit ASNs and commercial lease keywords MUST all classify as hosting.
  for(const asn of ['AS2914','AS3356','AS1299','AS6453','AS3257','AS6762','AS3491','AS9002']){
    expect(classifyBrowserExitIsp({country:'US',isp:'NTT America',asn,hosting:false})).toBe('hosting');
  }
  for(const isp of ['IPXO LLC','NetUtils Corp','Internet Utilities Inc','AbuseRadar Network']){
    expect(classifyBrowserExitIsp({country:'US',isp,asn:'AS64512',hosting:false})).toBe('hosting');
  }

  // Tightened residential whitelist: bare NTT / Verizon-Business / UUNET / bare PCCW MUST NOT pass as residential.
  expect(classifyBrowserExitIsp({country:'US',isp:'NTT America, Inc.',asn:'AS64512',hosting:false})).toBe('unknown');
  expect(classifyBrowserExitIsp({country:'US',isp:'VERIZON-BUSINESS',asn:'AS64512',hosting:false})).toBe('unknown');
  expect(classifyBrowserExitIsp({country:'US',isp:'UUNET Technologies',asn:'AS702',hosting:false})).toBe('unknown');
  expect(classifyBrowserExitIsp({country:'HK',isp:'PCCW Global',asn:'AS64512',hosting:false})).toBe('unknown');
  // Legitimate residential carriers still pass.
  expect(classifyBrowserExitIsp({country:'US',isp:'MCI Communications Services, Inc. d/b/a Verizon Business',asn:'AS701',hosting:false})).toBe('isp');
  expect(classifyBrowserExitIsp({country:'JP',isp:'NTT Communications Corporation',asn:'AS4713',hosting:false})).toBe('isp');
  expect(classifyBrowserExitIsp({country:'HK',isp:'HKT Limited',asn:'AS4760',hosting:false})).toBe('isp');

  // RIR/GeoIP mismatch and dirty subnet triggers.
  expect(hasRirGeoConflict('US','RIPE')).toBe(true);
  expect(hasRirGeoConflict('US','ARIN')).toBe(false);
  expect(getExitPurityRiskReason({country:'US',isp:'Comcast Cable',asn:'AS7922',hosting:false,rir:'RIPE'})).toBe('rir_geo_mismatch');
  expect(getExitPurityRiskReason({country:'US',isp:'Comcast Cable',asn:'AS7922',hosting:false,subnet_proxy_count:3})).toBe('dirty_subnet');

  // Local purity signal merge overrides misleading single-source hosting=false.
  const merged=mergeExitPuritySignals(
    {ip:'198.51.100.79',country:'US',city:'Los Angeles',timezone:'America/Los_Angeles',isp:'VERIZON-BUSINESS',hosting:false},
    {is_broadcast:true,is_residential:false,subnet_proxy_count:12,rir:'RIPE',bgp_asn:'AS2914',fraud_score:65,sources_responded:3},
  );
  expect(merged).toMatchObject({asn:'AS2914',hosting:true,hosting_source:'multi_source',is_broadcast:true,is_residential:false,subnet_proxy_count:12,rir:'RIPE',fraud_score:65});
  expect(classifyExitIsp(merged)).toBe('hosting');
});

test('P0-1 回归：AS701 VERIZON-BUSINESS 拦截、hosting_error 清理、Tier-1 bgp_asn 覆盖与稀疏信号不误置 hosting_source',async()=>{
  const {classifyBrowserExitIsp}=await import('./browser-model');
  const {mergeExitPuritySignals}=await import('./browser-network');

  // Bare VERIZON-BUSINESS / Verizon Business MUST NOT pass as residential even when ASN is AS701.
  expect(classifyBrowserExitIsp({country:'US',isp:'VERIZON-BUSINESS',asn:'AS701',hosting:false})).toBe('unknown');
  expect(classifyBrowserExitIsp({country:'US',isp:'Verizon Business',asn:'AS701',hosting:false})).toBe('unknown');
  // Genuine ARIN Verizon FiOS DBA on AS701 still passes.
  expect(classifyBrowserExitIsp({country:'US',isp:'MCI Communications Services, Inc. d/b/a Verizon Business',asn:'AS701',hosting:false})).toBe('isp');
  expect(classifyBrowserExitIsp({country:'US',isp:'Verizon Fios',asn:'AS701',hosting:false})).toBe('isp');

  // When ipquery returned hosting_error (e.g. 429) and /purity detects risk, hosting_error MUST be deleted so Report::valid() accepts the report.
  const mergedWithErr=mergeExitPuritySignals(
    {ip:'198.51.100.79',country:'US',city:'Los Angeles',timezone:'America/Los_Angeles',isp:'VERIZON-BUSINESS',asn:'AS701',hosting_error:'rate_limited'},
    {is_broadcast:true,is_residential:false,bgp_asn:'AS2914',sources_responded:2},
  );
  expect(mergedWithErr?.asn).toBe('AS2914');
  expect(mergedWithErr?.hosting).toBe(true);
  expect(mergedWithErr?.hosting_error).toBeUndefined();
  expect(mergedWithErr?.hosting_source).toBe('multi_source');

  // Sparse non-hosting bgp_asn or proxycheck_proxy:false without Report::valid() purity fields MUST NOT attach hosting_source.
  const sparseMerged=mergeExitPuritySignals(
    {ip:'203.0.113.42',country:'US',city:'San Jose',timezone:'America/Los_Angeles',isp:'Comcast Cable',asn:'AS7922'},
    {bgp_asn:'AS7922',proxycheck_proxy:false,sources_responded:1},
  );
  expect(sparseMerged?.hosting).toBeUndefined();
  expect(sparseMerged?.hosting_source).toBeUndefined();
});
