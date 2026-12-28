/**
 * [INPUT]: 原生浏览器配置、网络防漏断路器状态、机器快照和起始页实际观测（含跨执行上下文探针快照）。
 * [OUTPUT]: 不含令牌的浏览器/CLI 归属摘要、冻结回切账号与当前槽位、有效时区/语言、出口分类来源（只读参考诊断）、仅限致命泄露（TUN/受限国/跨国）的断路器判定与代理迁移阻断过滤（`isFatalKillSwitchAlert` / `filterBlockingMigrationReasons`，`BrowserConfig.acknowledged_purity_ip` 仅保留向后兼容反序列化）、跨上下文一致性类型契约与有界观测契约（保持 Report 23 线缆字段不变）。
 * [POS]: 浏览器页面与宿主的边界，不持有凭据或执行清理。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
export type BrowserConfig={seed:number;proxy:string;follow_machine:boolean;language:string;timezone:string;native_graphics:boolean;acknowledged_purity_ip?:string|null};
export type SlotKillSwitchAlert = {
  reason_code: string;
  expected_country?: string | null;
  observed_country?: string | null;
  triggered_at: number;
  observed_ip?: string | null;
  closed_slots: string[];
  failed_slots: string[];
};

export interface KillSwitchState {
  enabled: boolean;
  triggered: boolean;
  reason_code?: string | null;
  expected_country?: string | null;
  observed_country?: string | null;
  triggered_at?: number | null;
  closed_slots: string[];
  failed_slots?: string[];
  triggered_slot?: string | null;
  slot_alerts?: Record<string, SlotKillSwitchAlert>;
  observed_ip?: string | null;
}
export type Machine={platform:string;version:string;cores:number;timezone:string;languages:string[];locale:string;locale_country?:string;location_enabled:boolean|null;timezones:string[]};
export type HostingError='rate_limited'|'timeout'|'http_error'|'network_error'|'invalid_response'|'ip_mismatch'|'response_too_large';
export type ExitPurityRiskReason='broadcast'|'non_residential'|'dirty_subnet'|'rir_geo_mismatch'|'hosting';
export type Exit={ip:string;country:string;city:string;timezone:string;isp:string;asn?:string;hosting?:boolean;hosting_source?:'ipquery'|'ippure'|'ripe'|'proxycheck'|'multi_source'|'asn_catalog'|'geo_api'|string;hosting_error?:HostingError;is_broadcast?:boolean;is_residential?:boolean;subnet_proxy_count?:number;rir?:string;fraud_score?:number};
export type ExitBaseline={ip:string;asn?:string|null;city?:string|null;country?:string|null;rir?:string|null;is_residential?:boolean|null;is_broadcast?:boolean|null;subnet_proxy_count?:number|null;observed_at?:number|null};
export type PuritySignals={is_broadcast?:boolean;is_residential?:boolean;subnet_proxy_count?:number;rir?:string;fraud_score?:number;bgp_asn?:string;proxycheck_proxy?:boolean;proxycheck_hosting?:boolean;fallback_asn?:string;sources_responded?:number};
export type ProxyMigrationAssessment={proxy_changed:boolean;requires_confirmation:boolean;reasons:string[];previous_baseline?:ExitBaseline|null;target_exit?:Exit|null;probe_error?:string|null};
export type Report={schema_version?:number;language:string;languages:string[];timezone:string;platform:string;cores:number;user_agent:string;platform_version:string;browser_version:string;geolocation:string;exit:Exit|null;error:string;webrtc_ok?:boolean|null;webrtc_detail?:string;webrtc_reason?:'complete'|'non_local_candidate'|'constructor_error'|'setup_error'|'offer_error'|'description_error'|'negotiation_timeout'|'gathering_timeout';webrtc_elapsed_ms?:number;webdriver?:boolean;graphics_ok?:boolean;webgl_renderer?:string;tz_offset_ok?:boolean|null;tz_offset_detail?:string;media_fingerprint_ok?:boolean|null;media_fingerprint_detail?:string;client_hints_ok?:boolean|null;client_hints_detail?:string};
export type BrowserIdentity={linked:boolean;status:'linked'|'draft'|'empty'|'unlinked'|'mismatch'|'unknown'|'warming';name:string|null;email:string|null;organization:string|null;cli_proxy?:string|null};
export type BrowserContext={identity?:BrowserIdentity;ui_language:'zh'|'en';exit_services:string[];exit_classification_service?:string;exit_purity_path?:string;region:{id:string;label:string;country:string;language:string;locale:string;timezone:string}|null;config:BrowserConfig;machine:Machine;engine_version:string};
export type BrowserState=BrowserContext&{engine_ready:boolean;running:boolean;profile:string;active_browser_slot?:string;bound_relay_record_id?:string;cli_identity?:BrowserIdentity|null;cli_expected_identity?:string|null;identity_linked?:boolean;cache:{path:string;bytes:number;login:boolean}[];cache_error:string;report:Report|null;report_received_at:number|null;machine_exit:Exit|null;checks:{id:string;title:string;status:'ok'|'mismatch'|'pending';detail:string}[]};

export type CrossContextKind =
  | 'window'
  | 'worker'
  | 'shared-worker'
  | 'service-worker'
  | 'same-origin-iframe'
  | 'sandbox-iframe';

export type CrossContextProbeStatus = 'matched' | 'mismatch' | 'unsupported' | 'pending';
export type CrossContextCellStatus = 'matched' | 'mismatch' | 'unsupported' | 'not_applicable' | 'pending';

export interface NativeIntegrityResult {
  ok: boolean;
  toStringOk: boolean;
  ownPropTampered: boolean;
  stackTampered: boolean;
  details: string[];
}

export interface CrossContextUserAgentData {
  mobile: boolean;
  platform: string;
  brands: { brand: string; version: string }[];
  highEntropy: {
    platformVersion: string;
    uaFullVersion: string;
    architecture: string;
    bitness: string;
    model: string;
  } | null;
}

export interface CrossContextScreen {
  available: boolean;
  width: number | null;
  height: number | null;
  orientationType: string | null;
  orientationAngle: number | null;
}

export interface CrossContextOffscreenWebgl {
  supported: boolean;
  vendor: string;
  renderer: string;
  debugExtension: boolean;
}

export interface CrossContextSnapshot {
  kind: CrossContextKind;
  isSecureContext: boolean;
  platform: string;
  language: string;
  languages: string[];
  hardwareConcurrency: number | null;
  deviceMemory: number | null;
  userAgentData: CrossContextUserAgentData | null;
  intl: {
    timeZone: string;
    locale: string;
    timezoneOffsetMin: number;
  };
  screen: CrossContextScreen;
  offscreenWebgl: CrossContextOffscreenWebgl;
  nativeIntegrity: NativeIntegrityResult;
}

export interface CrossContextProbeRecord {
  kind: Exclude<CrossContextKind, 'window'>;
  status: 'ok' | 'unsupported';
  reason?: string;
  snapshot: CrossContextSnapshot | null;
}

export type CrossContextMetricId =
  | 'ctx.platform'
  | 'ctx.languages'
  | 'ctx.cores'
  | 'ctx.device-memory'
  | 'ctx.ua-data'
  | 'ctx.intl'
  | 'ctx.screen-orientation'
  | 'ctx.offscreen-webgl'
  | 'ctx.anti-tamper';

export interface CrossContextMismatch {
  metricId: CrossContextMetricId;
  context: CrossContextKind;
  messageKey: string;
  values: Record<string, string | number>;
}

export interface CrossContextMetricResult {
  id: CrossContextMetricId;
  labelKey: string;
  scope: 'all' | 'secure' | 'window_iframe_only';
  scopeKey: string;
  baseline: string;
  status: 'matched' | 'mismatch' | 'unsupported';
  cells: Record<CrossContextKind, { status: CrossContextCellStatus; value: string }>;
  mismatches: CrossContextMismatch[];
}

export interface CrossContextEvaluation {
  status: 'checking' | 'passed' | 'failed';
  blocking: boolean;
  matchedContexts: number;
  unsupportedContexts: number;
  contextStates: Record<CrossContextKind, { status: CrossContextProbeStatus; reason?: string }>;
  metrics: CrossContextMetricResult[];
  mismatches: CrossContextMismatch[];
}

const DATACENTER_ASNS = new Set([
    'AS174', 'AS906', 'AS1299', 'AS2914', 'AS3214', 'AS3257', 'AS3356', 'AS3491',
    'AS4785', 'AS6453', 'AS6762', 'AS6939', 'AS8068', 'AS8075', 'AS8100', 'AS8987',
    'AS9002', 'AS9009', 'AS11854', 'AS11878', 'AS12876', 'AS13335', 'AS14061', 'AS14618',
    'AS15169', 'AS16265', 'AS16276', 'AS16509', 'AS16625', 'AS20473', 'AS20940', 'AS21859',
    'AS24940', 'AS25820', 'AS28753', 'AS30633', 'AS31898', 'AS32097', 'AS33387', 'AS35916',
    'AS36007', 'AS36351', 'AS36352', 'AS37963', 'AS38895', 'AS40021', 'AS40065', 'AS40676',
    'AS42708', 'AS45090', 'AS45102', 'AS46844', 'AS47583', 'AS51167', 'AS53667', 'AS54113',
    'AS54290', 'AS54574', 'AS60068', 'AS60781', 'AS62567', 'AS63949', 'AS132203', 'AS202053',
    'AS209242', 'AS212238', 'AS213230', 'AS396982', 'AS398101', 'AS398493',
]);

const RESIDENTIAL_ASNS = new Set([
    'AS209', 'AS577', 'AS701', 'AS812', 'AS852', 'AS2516', 'AS2527',
    'AS2856', 'AS3215', 'AS3320', 'AS3462', 'AS3758', 'AS4181', 'AS4657', 'AS4713',
    'AS4760', 'AS5089', 'AS5607', 'AS5650', 'AS6079', 'AS6128', 'AS6167', 'AS6389',
    'AS7015', 'AS7016', 'AS7018', 'AS7029', 'AS7473', 'AS7843', 'AS7922', 'AS8047',
    'AS9269', 'AS9506', 'AS10796', 'AS10910', 'AS11232', 'AS11351', 'AS11404', 'AS11426',
    'AS11427', 'AS11492', 'AS11858', 'AS12083', 'AS12271', 'AS12322', 'AS13630', 'AS13977',
    'AS14593', 'AS14654', 'AS16591', 'AS17676', 'AS19108', 'AS20001', 'AS20055', 'AS20057',
    'AS20115', 'AS21707', 'AS21928', 'AS22394', 'AS22561', 'AS22773', 'AS30036', 'AS30600',
    'AS33363', 'AS33651', 'AS33657', 'AS33668', 'AS40127', 'AS46375', 'AS394925',
]);

const HOSTING_ISP_RE = /(?:^|[^a-z0-9])(amazon|aws|ec2|google\s*cloud|gcp|microsoft|azure|digitalocean|linode|akamai|vultr|choopa|constant\s*company|hetzner|ovh|m247|contabo|leaseweb|datacamp|cdn77|cloudflare|fastly|oracle\s*cloud|alibaba|aliyun|tencent|zenlayer|sharktech|multacom|psychz|quadranet|colocrossing|velocity\s*servers?|tzulo|hostpapa|hostinger|cogent|hurricane\s*electric|softlayer|ibm\s*cloud|nocix|wholesale\s*internet|scaleway|online\s*s\.?a\.?s|upcloud|kamatera|bandwagon|it7\s*networks?|hostwinds|racknerd|buyvm|frantech|dmit|cloudie|v\.ps|xtom|kurun|cera|ceranetworks|glesys|internap|ipxo|netutils|internet\s+utilities|abuseradar|datacenter|data\s*center|hosting(?:\s*networks?)?|vps|idc|colocation|(?:cloud|dedicated)\s*(?:servers?|networks?)|servers?)(?=$|[^a-z0-9])/i;

const RESIDENTIAL_ISP_RE = /(?:^|[^a-z0-9])(rcn(?:\s+(?:corporation|telecom))?|astound(?:\s+broadband)?|wave\s+broadband|grande\s+communications|comcast|xfinity|charter(?:\s+communications)?|spectrum|time\s+warner\s+cable|bright\s+house|at\s*&\s*t|att\s+(?:internet|services|mobility)|sbc\s+internet|bellsouth|verizon\s+fios|fios|cellco|mci\s+communications|cox(?:\s+communications)?|optimum|altice|cablevision|suddenlink|frontier(?:\s+communications)?|centurylink|quantum\s+fiber|qwest|windstream|kinetic(?:\s+by\s+windstream)?|mediacom|breezeline|atlantic\s+broadband|wideopenwest|wow!\s+internet|knology|sparklight|cable\s+one|ziply(?:\s+fiber)?|google\s+fiber|sonic(?:\.net|\s+telecom)|consolidated\s+communications|fidium|tds\s+telecom|brightspeed|midco(?:ntinent)?|armstrong(?:\s+(?:cable|utilities|telephone))?|altafiber|cincinnati\s+bell|metronet|starry|ting\s+(?:fiber|internet)|hawaiian\s+telcom|general\s+communication|gci\s+communications?|t-mobile|starlink|ntt\s+(?:communications|docomo|ocn)|ocn|kddi|softbank|so-net|chunghwa(?:\s+telecom)?|hinet|hkt|hkbn|netvigator|british\s+telecom|bt\s+group|virgin\s+media|sky\s+(?:broadband|uk)|deutsche\s+telekom|orange\s+s\.?a\.?|free\s+sas|proxad|bell\s+canada|rogers(?:\s+communications)?|telus(?:\s+communications)?|singtel|starhub)(?=$|[^a-z0-9])/i;

const RIR_EXPECTED_BY_COUNTRY: Record<string, 'ARIN' | 'RIPE' | 'APNIC' | 'LACNIC' | 'AFRINIC'> = {
    US: 'ARIN', CA: 'ARIN',
    GB: 'RIPE', UK: 'RIPE', DE: 'RIPE', FR: 'RIPE', NL: 'RIPE', IE: 'RIPE', ES: 'RIPE', IT: 'RIPE',
    SE: 'RIPE', NO: 'RIPE', FI: 'RIPE', DK: 'RIPE', CH: 'RIPE', AT: 'RIPE', BE: 'RIPE', PL: 'RIPE',
    CZ: 'RIPE', PT: 'RIPE', RO: 'RIPE', BG: 'RIPE', GR: 'RIPE', HU: 'RIPE', SK: 'RIPE', HR: 'RIPE',
    SI: 'RIPE', LT: 'RIPE', LV: 'RIPE', EE: 'RIPE', LU: 'RIPE', IS: 'RIPE', UA: 'RIPE', TR: 'RIPE',
    IL: 'RIPE', AE: 'RIPE',
    JP: 'APNIC', SG: 'APNIC', AU: 'APNIC', NZ: 'APNIC', TW: 'APNIC', KR: 'APNIC', HK: 'APNIC',
    MO: 'APNIC', CN: 'APNIC', MY: 'APNIC', TH: 'APNIC', VN: 'APNIC', ID: 'APNIC', PH: 'APNIC', IN: 'APNIC',
    BR: 'LACNIC', MX: 'LACNIC', AR: 'LACNIC', CL: 'LACNIC', CO: 'LACNIC', PE: 'LACNIC', UY: 'LACNIC',
    EC: 'LACNIC', VE: 'LACNIC', CR: 'LACNIC', PA: 'LACNIC',
    ZA: 'AFRINIC', NG: 'AFRINIC', KE: 'AFRINIC', EG: 'AFRINIC', MA: 'AFRINIC', GH: 'AFRINIC', TZ: 'AFRINIC',
};

export function normalizeRir(raw?: string | null): 'ARIN' | 'RIPE' | 'APNIC' | 'LACNIC' | 'AFRINIC' | null {
    const clean = (raw || '').trim().toUpperCase();
    if (clean === 'ARIN') return 'ARIN';
    if (clean === 'RIPE' || clean === 'RIPENCC' || clean === 'RIPE NCC' || clean === 'RIPE-NCC') return 'RIPE';
    if (clean === 'APNIC') return 'APNIC';
    if (clean === 'LACNIC') return 'LACNIC';
    if (clean === 'AFRINIC') return 'AFRINIC';
    return null;
}

export function hasRirGeoConflict(country?: string | null, rir?: string | null): boolean {
    const normRir = normalizeRir(rir);
    const cc = (country || '').trim().toUpperCase();
    if (!normRir || cc.length !== 2) return false;
    const expected = RIR_EXPECTED_BY_COUNTRY[cc];
    return Boolean(expected && expected !== normRir);
}

export function extractCanonicalAsn(exit?: Pick<Exit, 'isp' | 'asn'> | null): string | null {
    if (!exit) return null;
    const raw = `${exit.asn || ''} ${exit.isp || ''}`;
    const match = raw.match(/\bAS(\d{1,10})\b/i);
    return match ? `AS${match[1]}` : null;
}

export function isDatacenterAsn(raw?: string | null): boolean {
    const asn = extractCanonicalAsn({ asn: raw || undefined, isp: '' });
    return Boolean(asn && DATACENTER_ASNS.has(asn));
}

function isGoogleFiberExit(combined: string, asn: string | null): boolean {
    return asn === 'AS16591' || /\bgoogle\s+fiber\b|\bgfiber\b/i.test(combined);
}

function isHardDatacenterExit(exit: Pick<Exit, 'isp' | 'asn' | 'hosting'>): boolean {
    if (exit.hosting === true) return true;
    const asn = extractCanonicalAsn(exit);
    if (asn && DATACENTER_ASNS.has(asn)) return true;
    const combined = `${exit.isp || ''} ${exit.asn || ''}`.trim();
    if (!combined) return false;
    if (HOSTING_ISP_RE.test(combined)) return true;
    if (!isGoogleFiberExit(combined, asn) && /\bgoogle\s+llc\b/i.test(combined)) return true;
    return false;
}

export type ExitPurityFields = Pick<
    Exit,
    'isp' | 'asn' | 'hosting' | 'is_broadcast' | 'is_residential' | 'subnet_proxy_count' | 'rir'
> & { country?: string };

export function getExitPurityRiskReason(exit?: ExitPurityFields | null): ExitPurityRiskReason | null {
    if (!exit) return null;
    if (exit.is_broadcast === true) return 'broadcast';
    if (exit.is_residential === false) return 'non_residential';
    if (typeof exit.subnet_proxy_count === 'number' && exit.subnet_proxy_count > 0) return 'dirty_subnet';
    if (hasRirGeoConflict(exit.country, exit.rir)) return 'rir_geo_mismatch';
    if (isHardDatacenterExit(exit)) return 'hosting';
    return null;
}

function matchesResidentialCatalog(exit: Pick<Exit, 'isp' | 'asn'>): boolean {
    const asn = extractCanonicalAsn(exit);
    const isp = (exit.isp || '').trim();
    if (/verizon[\s-]+business/i.test(isp)) {
        const isFiosDba = asn === 'AS701' && /(?:mci\s+communications|\bfios\b)/i.test(isp);
        if (!isFiosDba) return false;
    }
    if (asn && RESIDENTIAL_ASNS.has(asn)) return true;
    if (!isp) return false;
    return RESIDENTIAL_ISP_RE.test(isp);
}

export function classifyExitIsp(exit?: ExitPurityFields | null): 'isp' | 'hosting' | 'unknown' {
    if (!exit) return 'unknown';
    if (getExitPurityRiskReason(exit) !== null) return 'hosting';
    if (exit.is_residential === true) return 'isp';
    if (exit.hosting === false && matchesResidentialCatalog(exit)) return 'isp';
    return 'unknown';
}

export function classifyBrowserExitIsp(exit?: ExitPurityFields | null): 'isp' | 'hosting' | 'unknown' {
    if (!exit) return 'unknown';
    if (getExitPurityRiskReason(exit) !== null) return 'hosting';
    if (exit.is_residential === true) return 'isp';
    if (matchesResidentialCatalog(exit)) return 'isp';
    return 'unknown';
}

const LEGACY_PURITY_KILL_SWITCH_REASONS = new Set([
    'exit_non_residential',
    'exit_broadcast',
    'exit_datacenter',
    'exit_asn_drift',
]);

const NON_BLOCKING_MIGRATION_REASONS = new Set([
    'exit_broadcast',
    'exit_non_residential',
    'exit_dirty_subnet',
    'exit_rir_conflict',
    'exit_hosting',
    'cross_asn',
    'cross_city',
    'probe_unreachable',
]);

/**
 * Only fatal route/region leaks (TUN drop, restricted country, cross-country drift, or generic
 * fatal route anomaly) trigger the Companion Browser kill-switch banner. Legacy purity/ASN
 * reason codes never block or render kill-switch banners.
 */
export function isFatalKillSwitchAlert(ks?: KillSwitchState | null): boolean {
    if (!ks?.triggered) return false;
    const reason = (ks.reason_code || '').trim();
    if (reason && LEGACY_PURITY_KILL_SWITCH_REASONS.has(reason)) return false;
    return true;
}

/**
 * Filters proxy-migration assessment reasons down to genuinely fatal region blocks
 * (restricted/unsupported exit countries and cross-country switches), ignoring
 * residential-purity / broadcast / datacenter / ASN / city heuristics so user-chosen
 * proxies in supported countries are never blocked by secondary purity gates.
 */
export function filterBlockingMigrationReasons(reasons?: readonly string[] | null): string[] {
    if (!Array.isArray(reasons)) return [];
    return reasons.filter(reason => {
        const clean = (reason || '').trim();
        return Boolean(clean) && !NON_BLOCKING_MIGRATION_REASONS.has(clean);
    });
}

export function effectiveBrowserTarget({config, machine}: Pick<BrowserContext, 'config' | 'machine'>) {
    if (!config.follow_machine) return {timezone: config.timezone, language: config.language};
    const first = machine.languages[0] || 'en-US';
    return {
        timezone: machine.timezone,
        language: first === 'en' ? 'en-US' : first,
    };
}

export function windowsUaPlatformVersion(raw: string): string | null {
    const trimmed = (raw || '').trim();
    if (!trimmed) return null;
    const parts = trimmed.split('.');
    if (parts.length < 2 || parts.length > 4) return null;
    if (!parts.every(p => /^\d+$/.test(p))) return null;
    const major = Number(parts[0]);
    const minor = Number(parts[1]);
    if (parts.length === 2) {
        return major >= 10 && minor === 0 ? '10.0.0' : null;
    }
    const build = Number(parts[2]);
    if (parts.length === 3 && minor === 0 && build === 0) {
        return [1, 2, 3, 4, 5, 6, 7, 8, 10, 13, 14, 15, 19].includes(major) ? `${major}.0.0` : null;
    }
    if (major < 10 || minor !== 0) return null;
    if (build >= 26100) return '19.0.0';
    if (build >= 22621) return '15.0.0';
    if (build >= 22000) return '13.0.0';
    if (build >= 19041) return '10.0.0';
    if (build >= 18362) return '8.0.0';
    if (build >= 17763) return '7.0.0';
    if (build >= 17134) return '6.0.0';
    if (build >= 16299) return '5.0.0';
    if (build >= 15063) return '4.0.0';
    if (build >= 14393) return '3.0.0';
    if (build >= 10586) return '2.0.0';
    return '1.0.0';
}

export function matchesBrowserEngineVersion(reported: string, engineVersion: string): boolean {
    const rep = (reported || '').trim();
    const eng = (engineVersion || '').trim();
    if (!rep || !eng) return false;
    if (rep === eng) return true;
    const repParts = rep.split('.');
    const engParts = eng.split('.');
    if (repParts.length === 4 && engParts.length === 4 && repParts.every(p => /^\d+$/.test(p)) && engParts.every(p => /^\d+$/.test(p))) {
        return repParts[0] === engParts[0] && repParts[1] === engParts[1] && repParts[2] === engParts[2];
    }
    return false;
}

export function matchesDevice(machine: Pick<Machine, 'platform'|'version'|'cores'>, report: Pick<Report, 'platform'|'platform_version'|'cores'>) {
    const platform=report.platform.toLowerCase();
    const matched=machine.platform==='windows' ? platform==='win32' : platform.includes(machine.platform==='linux'?'linux':'mac');
    const verOk =
        machine.platform === 'linux' ||
        report.platform_version === machine.version ||
        (machine.platform === 'windows' && windowsUaPlatformVersion(machine.version) === report.platform_version);
    return matched && report.cores===machine.cores && verOk;
}
