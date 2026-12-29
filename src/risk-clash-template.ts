/**
 * [INPUT]: Mihomo TCP/本地端口、槽位策略组与可选备注和双跳选项。
 * [OUTPUT]: 单一真源 Claude/KYC/反欺诈与 MCP（`modelcontextprotocol.io`）域名（含 `DESKTOP_SUPPORT_DOMAINS`）、官方 AS399358 IPv4/IPv6 CIDR（`ANTHROPIC_OFFICIAL_IPV4_CIDRS` / `ANTHROPIC_OFFICIAL_IPV6_CIDRS`）与 NO_PROXY 保护清单（桌面/移动/CLI 审计与 AI 提示词共用）、含 Windows NCSI/NTP `fake-ip-filter` 的桌面防泄露模板及 2–12 槽位的只读监听、规则与双跳合并 YAML，以及端口/策略组校验结果。
 * [POS]: 网络配置与风控页共享的纯模板与规则单一真源模块，不读取配置或写入系统。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
export const DEFAULT_DEDICATED_LISTENER_PORT = 7899;

export function isValidBridgePort(port: number): boolean {
  return Number.isInteger(port) && port >= 1024 && port <= 65535;
}

export const ANTHROPIC_CORE_DOMAINS = [
  'claude.ai',
  'a-cdn.claude.ai',
  'claude.com',
  'anthropic.com',
  'anthropic-api.com',
  'segment.com',
  'clau.de',
  'ant.dev',
  'antspace.dev',
  'anthropic.dev',
  'anthropic.team',
  'claude.app',
  'claude.dev',
  'claude.new',
  'claude.site',
  'claudeusercontent.com',
  'claudemcpclient.com',
  'claudemcpcontent.com',
  'claudepages.dev',
  'claudestudio.com',
  'claudeacademy.com',
  'chatbotclaude.com',
  'claude-media.com',
  'servd-anthropic-website.b-cdn.net',
  'anthropic-com.ghost.io',
  'anthropic.auth0.com',
  'anthropic.com.cdn.cloudflare.net',
  'claude.ai.cdn.cloudflare.net',
  'claude.com.cdn.cloudflare.net',
] as const;

export const PROTECTED_NO_PROXY_DOMAINS = [
  ...ANTHROPIC_CORE_DOMAINS,
  'datadoghq.com',
] as const;

export const ANTHROPIC_SERVICE_DOMAINS = [
  'http-intake.logs.us5.datadoghq.com',
  'us5.datadoghq.com',
  'datadoghq.com',
  'browser-intake-us5-datadoghq.com',
  'browser-intake-datadoghq.com',
  'datadoghq.eu',
  'ddog-gov.com',
  'growthbook.io',
  'storage.googleapis.com',
  'withpersona.com',
  'persona.com',
  'persona.org',
  'personacustomer.com',
  'persona-cdn.com',
  'yoti.com',
  'stripe.com',
  'stripe.network',
  'stripecdn.com',
  'stripe.global',
  'paypal.com',
  'paypalobjects.com',
  'paypal-mktg.com',
  'braintreegateway.com',
  'braintree-api.com',
  'challenges.cloudflare.com',
  'hcaptcha.com',
  'arkoselabs.com',
  'funcaptcha.com',
  'workos.com',
  'authkit.app',
  'sift.com',
  'siftscience.com',
  'hexagon-cdn.com',
  'hexagon-analytics.com',
  'sentry.io',
  'sentry.dev',
  'segment.io',
  'intercom.io',
  'intercom.com',
  'intercomcdn.com',
  'intercomassets.com',
  'intercom-messenger.com',
  'usefathom.com',
  'statsig.anthropic.com',
  'statsig.com',
  'statsigapi.net',
  'featuregates.org',
  'prodregistryv2.org',
  'beyondwickedmapping.org',
  'modelcontextprotocol.io',
] as const;

export const DESKTOP_SUPPORT_DOMAINS = [
  'openai.com',
  'chatgpt.com',
  'oaistatic.com',
  'oaiusercontent.com',
  'auth0.com',
  'ipquery.io',
  'ipinfo.io',
  'ip.sb',
  'geojs.io',
  'ipwho.is',
  'ippure.com',
] as const;

const MULTI_PORT_CLASH_DOMAINS = [
  ...ANTHROPIC_CORE_DOMAINS,
  ...ANTHROPIC_SERVICE_DOMAINS,
  ...DESKTOP_SUPPORT_DOMAINS,
] as const;

// Exact Web/App Push token endpoints: safe to route to residential exit in single-slot or soft-fallback mode,
// intentionally excluded from `REJECT-DROP` in multi-port `tunFailClosed` mode to avoid breaking non-Claude Chrome FCM push.
export const ANTHROPIC_PUSH_EXACT_DOMAINS = [
  'fcmtoken.googleapis.com',
  'firebaseinstallations.googleapis.com',
] as const;

// Official Anthropic-owned IPv4 blocks (AS399358 Inbound/Outbound; excludes shared GCP 34.8.0.0/16).
// Always emitted AFTER domain rules with `,no-resolve` so Mihomo never triggers premature DNS resolution.
export const ANTHROPIC_OFFICIAL_IPV4_CIDRS = [
  '160.79.104.0/21',
  '153.61.208.0/20',
  '153.61.224.0/22',
] as const;

// Official Anthropic-owned IPv6 inbound block (AS399358).
// Kept commented in default `ipv6: false` templates as an optional dual-stack fallback reference.
export const ANTHROPIC_OFFICIAL_IPV6_CIDRS = [
  '2607:6bc0::/48',
] as const;

export function buildMihomoStrictRouteSnippet(): string {
  return ['tun:', '  enable: true', '  strict-route: true'].join('\n');
}

export function buildDesktopMihomoAntiLeakYaml(port = DEFAULT_DEDICATED_LISTENER_PORT): {
  configText: string;
  filename: string;
} {
  const safePort = isValidBridgePort(port) ? port : DEFAULT_DEDICATED_LISTENER_PORT;
  return {
    filename: 'claude-local-mihomo-antileak-override.yaml',
    configText: [
      '# Claude-Local 电脑端一键防封覆写配置 (Clash Verge Rev 全局扩展覆写 Merge)',
      '# 用法：将下方「<你的静态家宽节点名称>」替换为你实际的家宽节点或策略组名，',
      '# 粘贴至 Clash Verge Rev「订阅 -> 全局扩展覆写配置 -> 编辑」并启用（刷新订阅不会丢失；若用于原生 Mihomo / FlClash 完整配置请将 prepend-rules: 改为 rules:）。',
      'ipv6: false',
      '# 长 SSE 流保活：防止两跳链路在长思考静默期间被中间 NAT/前置节点回收导致 Connection lost mid-response',
      'disable-keep-alive: false',
      'keep-alive-idle: 30',
      'keep-alive-interval: 15',
      '',
      'tun:',
      '  enable: true',
      '  strict-route: true',
      '  auto-route: true',
      '  dns-hijack:',
      '    - any:53',
      '    - tcp://any:53',
      '  inet4-route-exclude-address:',
      '    - 127.0.0.0/8',
      '    - 10.0.0.0/8',
      '    - 172.16.0.0/12',
      '    - 192.168.0.0/16',
      '  inet6-route-exclude-address:',
      '    - ::1/128',
      '',
      'sniffer:',
      '  enable: true',
      '  parse-pure-ip: true',
      '  force-dns-mapping: false',
      '  override-destination: false',
      '',
      'dns:',
      '  enable: true',
      '  ipv6: false',
      '  prefer-h3: false',
      '  enhanced-mode: fake-ip',
      '  fake-ip-range: 198.18.0.1/16',
      '  respect-rules: true',
      '  direct-nameserver-follow-policy: true',
      '  proxy-server-nameserver:',
      '    - https://223.5.5.5/dns-query',
      '    - https://1.12.12.12/dns-query',
      '  direct-nameserver:',
      '    - https://223.5.5.5/dns-query',
      '    - https://1.12.12.12/dns-query',
      '  fake-ip-filter:',
      '    - "*.lan"',
      '    - "*.local"',
      '    - "*.home.arpa"',
      '    - "localhost"',
      '    - "+.msftconnecttest.com"',
      '    - "+.msftncsi.com"',
      '    - "time.windows.com"',
      '    - "time.apple.com"',
      '    - "ntp.*.com"',
      '  nameserver:',
      '    - "https://1.1.1.1/dns-query#<你的静态家宽节点名称>"',
      '    - "https://8.8.8.8/dns-query#<你的静态家宽节点名称>"',
      '  nameserver-policy:',
      '    "geosite:cn,private":',
      '      - system',
      '      - https://223.5.5.5/dns-query',
      '',
      'listeners:',
      '  - name: claude-kyc-residential',
      '    type: mixed',
      `    port: ${safePort}`,
      '    listen: 127.0.0.1',
      '    udp: false',
      '    proxy: "<你的静态家宽节点名称>"',
      '',
      'prepend-rules:',
      '  # 注意：prepend-rules 置顶生效，切勿在此段上方放置缺少 no-resolve 的 IP-CIDR / GEOIP 规则（防 104.16.0.0/13 抢劫）',
      '  # 1. 阻断 TUN 下全域名 QUIC (UDP 443) 与 WebRTC STUN/TURN (UDP 3478/19302/5349)，根除 HTTP/3 与 UDP 穿透泄露',
      '  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT',
      '  - AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT',
      '  - DOMAIN-KEYWORD,stun,REJECT',
      '  # 2. 防 Fake-IP 漏出并锁死远程 DoH 解析器走同一静态家宽',
      '  - IP-CIDR,198.18.0.0/15,REJECT,no-resolve',
      '  - IP-CIDR,1.1.1.1/32,<你的静态家宽节点名称>,no-resolve',
      '  - IP-CIDR,1.0.0.1/32,<你的静态家宽节点名称>,no-resolve',
      '  - IP-CIDR,8.8.8.8/32,<你的静态家宽节点名称>,no-resolve',
      '  - IP-CIDR,8.8.4.4/32,<你的静态家宽节点名称>,no-resolve',
      '  # 3. Claude / Anthropic 全矩阵 29 域名 + Datadog 日志/RUM 遥测 + Persona/Yoti KYC + Stripe / PayPal 支付 + Sift/Hexagon 风控探针同源家宽',
      '  # （若 Mihomo 已启用 GeoSite 库，亦可额外取消下一行注释启用 GEOSITE,anthropic 兜底）',
      '  # - GEOSITE,anthropic,<你的静态家宽节点名称>',
      ...ANTHROPIC_CORE_DOMAINS.map(domain => `  - DOMAIN-SUFFIX,${domain},<你的静态家宽节点名称>`),
      '  - DOMAIN-KEYWORD,datadoghq,<你的静态家宽节点名称>',
      ...ANTHROPIC_SERVICE_DOMAINS.map(domain => `  - DOMAIN-SUFFIX,${domain},<你的静态家宽节点名称>`),
      ...ANTHROPIC_PUSH_EXACT_DOMAINS.map(domain => `  - DOMAIN,${domain},<你的静态家宽节点名称>`),
      ...ANTHROPIC_OFFICIAL_IPV4_CIDRS.map(cidr => `  - IP-CIDR,${cidr},<你的静态家宽节点名称>,no-resolve`),
      '  # （当前默认 ipv6: false 禁双栈旁路；若未来启用双栈，可取消下方 Anthropic 官方 IPv6 入站段兜底注释）',
      ...ANTHROPIC_OFFICIAL_IPV6_CIDRS.map(cidr => `  # - IP-CIDR6,${cidr},<你的静态家宽节点名称>,no-resolve`),
      '  # 4. Claude Code 协同调用 Codex / OpenAI 时的同源出口防割裂',
      ...DESKTOP_SUPPORT_DOMAINS.map(domain => `  - DOMAIN-SUFFIX,${domain},<你的静态家宽节点名称>`),
    ].join('\n'),
  };
}

const COMMON_MIHOMO_PORTS = new Set([1080, 7890, 7891, 7892, 7893, 7900, 9090]);

function normalizeSlotNote(raw?: string): string {
  return (raw ?? '').replace(/[\x00-\x1f\x7f\u0085\u2028\u2029]+/g, ' ').trim().slice(0, 96);
}

function buildDoubleHopMergeLines(groups: readonly string[]): string[] {
  const used = new Set(groups);
  const unusedName = (base: string) => {
    let name = base;
    while (used.has(name)) name += '-';
    used.add(name);
    return name;
  };
  const transitPrimary = unusedName('REPLACE-Transit-Primary');
  const transitBackup = unusedName('REPLACE-Transit-Backup');
  // End-to-end dual-hop fallback: probe health across the full transit -> residential chain
  // rather than putting `type: fallback` solely on the first hop.
  const chains = groups.map((_, index) => ({
    primary: unusedName(`Claude-Residential-${index + 1}-Primary`),
    backup: unusedName(`Claude-Residential-${index + 1}-Backup`),
  }));
  return [
    '# Replace each .example.invalid endpoint and both transit node names before merging.',
    'disable-keep-alive: false',
    'keep-alive-idle: 30',
    'keep-alive-interval: 15',
    '',
    'proxies:',
    ...chains.flatMap((chain, index) => [
      `  - name: ${JSON.stringify(chain.primary)}`,
      '    type: socks5',
      `    server: residential-${index + 1}.example.invalid`,
      '    port: 1080',
      '    udp: false',
      `    dialer-proxy: ${JSON.stringify(transitPrimary)}`,
      `  - name: ${JSON.stringify(chain.backup)}`,
      '    type: socks5',
      `    server: residential-${index + 1}.example.invalid`,
      '    port: 1080',
      '    udp: false',
      `    dialer-proxy: ${JSON.stringify(transitBackup)}`,
    ]),
    '',
    'proxy-groups:',
    ...groups.flatMap((group, index) => [
      `  - name: ${JSON.stringify(group)}`,
      '    type: fallback',
      '    url: https://www.gstatic.com/generate_204',
      '    interval: 300',
      '    lazy: true',
      '    proxies:',
      `      - ${JSON.stringify(chains[index].primary)}`,
      `      - ${JSON.stringify(chains[index].backup)}`,
    ]),
    '',
  ];
}

function sanitizeClashGroupName(raw: string | undefined, fallback: string): string {
  const cleaned = (raw ?? '')
    .replace(/[\r\n\0:#,{}\[\]]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  return cleaned && !/^(DIRECT|REJECT(?:-DROP|-NO-DROP)?|PASS|GLOBAL|COMPATIBLE)$/i.test(cleaned)
    ? cleaned.slice(0, 80)
    : fallback;
}

/**
 * Generates a strictly read-only, copy-only Clash/Mihomo multi-port configuration snippet
 * (`listeners[].rule` + `sub-rules:` isolating Fake-IP/QUIC/STUN/RFC1918 per slot with `MATCH,<group>`
 * plus `prepend-rules:` TUN escape fail-closed `REJECT-DROP` or primary-slot fallback).
 */
export function buildMultiPortClashYaml(opts?: {
  count?: number;
  startPort?: number;
  groupNames?: ReadonlyArray<string>;
  ports?: ReadonlyArray<number>;
  notes?: ReadonlyArray<string>;
  includeProxyGroups?: boolean;
  tunFailClosed?: boolean;
}): {
  ports: number[];
  groups: string[];
  yaml: string;
  invalidPortRows: number[];
  duplicatePorts: number[];
  duplicateGroups: string[];
  conflictPorts: number[];
} {
  const countRaw = Math.floor(Number(opts?.ports?.length ?? opts?.count ?? 2));
  const count = Number.isFinite(countRaw) ? Math.max(2, Math.min(12, countRaw)) : 2;
  const startRaw = Math.floor(Number(opts?.startPort ?? DEFAULT_DEDICATED_LISTENER_PORT));
  const maxStart = 65535 - count + 1;
  const startPort =
    Number.isFinite(startRaw) && startRaw >= 1024 && startRaw <= maxStart
      ? startRaw
      : DEFAULT_DEDICATED_LISTENER_PORT;
  const tunFailClosed = opts?.tunFailClosed ?? true;
  const ports = Array.from({length: count}, (_, i) => opts?.ports ? (opts.ports[i] ?? Number.NaN) : startPort + i);
  const groups = Array.from({length: count}, (_, i) =>
    sanitizeClashGroupName(opts?.groupNames?.[i], `Claude-Exit-${i + 1}`),
  );

  const invalidPortRows = ports.flatMap((port, index) => isValidBridgePort(port) ? [] : [index]);
  const duplicatePorts = ports.filter((port, index) => isValidBridgePort(port) && ports.indexOf(port) < index);
  const duplicateGroups = groups.filter((group, index) => groups.indexOf(group) < index);
  const conflictPorts = ports.filter(port => COMMON_MIHOMO_PORTS.has(port));
  const validation = {
    invalidPortRows,
    duplicatePorts: [...new Set(duplicatePorts)],
    duplicateGroups: [...new Set(duplicateGroups)],
    conflictPorts: [...new Set(conflictPorts)],
  };
  if (invalidPortRows.length || duplicatePorts.length || duplicateGroups.length) {
    return {ports, groups, yaml: '', ...validation};
  }

  const listenerLines = ports.flatMap((port, idx) => [
    `  - name: claude-slot-${idx + 1}`,
    '    type: mixed',
    '    listen: 127.0.0.1',
    `    port: ${port}`,
    '    udp: false',
    `    rule: claude-slot-${idx + 1}-rules`,
  ]);

  const subRuleLines = ports.flatMap((port, idx) => {
    const subName = `claude-slot-${idx + 1}-rules`;
    const groupName = groups[idx];
    const note = normalizeSlotNote(opts?.notes?.[idx]);
    return [
      ...(note ? [`  # ${note}`] : []),
      `  # --- Slot ${idx + 1} (127.0.0.1:${port} -> ${groupName}) ---`,
      `  ${subName}:`,
      '    - IP-CIDR,198.18.0.0/15,REJECT,no-resolve',
      '    - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT',
      '    - AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT',
      '    - AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT',
      '    - AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT',
      '    - DOMAIN-KEYWORD,stun,REJECT',
      '    - DOMAIN,localhost,DIRECT',
      '    - IP-CIDR,127.0.0.0/8,DIRECT,no-resolve',
      '    - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve',
      '    - IP-CIDR,172.16.0.0/12,DIRECT,no-resolve',
      '    - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve',
      '    - IP-CIDR6,::1/128,DIRECT,no-resolve',
      `    - MATCH,${groupName}`,
    ];
  });

  const tunTarget = tunFailClosed ? 'REJECT-DROP' : groups[0];
  const tunEscapeHeader = tunFailClosed
    ? '  # Fail-closed TUN escape guard: block Claude/KYC/anti-fraud traffic that bypasses dedicated listeners.'
    : `  # Primary-slot fallback for TUN traffic outside dedicated listeners -> ${groups[0]}`;
  const prependRuleLines = [
    tunEscapeHeader,
    '  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT',
    '  - AND,((NETWORK,UDP),(DST-PORT,3478)),REJECT',
    '  - AND,((NETWORK,UDP),(DST-PORT,5349)),REJECT',
    '  - AND,((NETWORK,UDP),(DST-PORT,19302)),REJECT',
    '  - DOMAIN-KEYWORD,stun,REJECT',
    '  - IP-CIDR,198.18.0.0/15,REJECT,no-resolve',
    `  - DOMAIN-KEYWORD,datadoghq,${tunTarget}`,
    ...MULTI_PORT_CLASH_DOMAINS.map(domain => `  - DOMAIN-SUFFIX,${domain},${tunTarget}`),
    ...(tunFailClosed ? [] : ANTHROPIC_PUSH_EXACT_DOMAINS.map(domain => `  - DOMAIN,${domain},${tunTarget}`)),
    ...ANTHROPIC_OFFICIAL_IPV4_CIDRS.map(cidr => `  - IP-CIDR,${cidr},${tunTarget},no-resolve`),
  ];

  const yaml = [
    '# Claude-Local Read-Only Multi-Port Clash Override (Clash Verge Rev Global Merge)',
    '# Dedicated TCP-only listeners on 127.0.0.1 bound to isolated sub-rules (`udp: false` + Fake-IP/QUIC/STUN/RFC1918 guards; rename `prepend-rules:` to `rules:` if used in standalone raw Mihomo config).',
    ...(opts?.includeProxyGroups ? buildDoubleHopMergeLines(groups) : []),
    'listeners:',
    ...listenerLines,
    '',
    'sub-rules:',
    ...subRuleLines,
    '',
    'prepend-rules:',
    ...prependRuleLines,
  ].join('\n');

  return {ports, groups, yaml, ...validation};
}
