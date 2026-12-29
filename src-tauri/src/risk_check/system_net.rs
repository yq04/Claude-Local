// [INPUT]: Windows 原生 `iphlpapi.dll` `GetAdaptersAddresses` 网卡表（及用于离线单测与回退的 `ipconfig /all` UTF-8 文本）、Win32 注册表 SMHNR 策略键、`advapi32.dll` `CredEnumerateW` 凭据目标名只读元数据与系统区域/代码页（`GetSystemDefaultLocaleName`/`GetACP`）。
// [OUTPUT]: 过滤校园网大内网/WSL/Hyper-V/Tailscale/WireGuard 等虚拟网卡/Fake-IP/公网 WAN 后的 RFC1918 私有局域网候选、TUN/明文 DNS（含非 TUN 物理网卡公网、Link-Local `fe80::` 与非 TUN ULA IPv6 DNS）状态、双栈公网 IPv6 状态（`global_ipv6_active`）、非英语系统区域布尔值、SMHNR 禁用状态（`smhnr_disabled`）及 Claude/Anthropic DPAPI 凭据残余计数（`dpapi_claude_credential_count`，零密文/目标明文读取）。
// [POS]: risk_check 子模块：零子进程开销的原生本机网络接口、系统安全策略与 TUN/DNS 只读检查，供风控快照与伴生浏览器断流急停守护复用。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
use super::SystemNetworkAudit;
use std::net::{Ipv4Addr, Ipv6Addr};

pub fn is_valid_rfc1918_lan_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    // 严格仅接纳 RFC1918 私有局域网段，排除 127.0.0.0/8 回环、169.254.0.0/16 链路本地、198.18.0.0/15 Fake-IP/TUN 及全部公网地址。
    octets[0] == 10
        || (octets[0] == 172 && (16..=31).contains(&octets[1]))
        || (octets[0] == 192 && octets[1] == 168)
}

fn is_fake_ip_or_tun_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 198 && (octets[1] == 18 || octets[1] == 19)
}

fn is_public_routable_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    if ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_unspecified()
        || is_valid_rfc1918_lan_ipv4(ip)
        || is_fake_ip_or_tun_ipv4(ip)
    {
        return false;
    }
    // 排除 CGNAT 100.64.0.0/10 与文档保留网段
    if octets[0] == 100 && (64..=127).contains(&octets[1]) {
        return false;
    }
    true
}

fn is_virtual_switch_name(header_lower: &str) -> bool {
    [
        "vethernet",
        "wsl",
        "hyper-v",
        "vmware",
        "virtualbox",
        "vbox",
        "docker",
        "loopback",
        "npcap",
        "bluetooth",
        "tailscale",
        "zerotier",
        "wireguard",
        "radmin",
        "hamachi",
    ]
    .iter()
    .any(|kw| header_lower.contains(kw))
}

fn is_tun_adapter_name(header_lower: &str) -> bool {
    ["meta", "mihomo", "clash", "singtun", "sing-box", "wintun"]
        .iter()
        .any(|kw| header_lower.contains(kw))
}

#[cfg_attr(not(test), allow(dead_code))]
fn extract_first_ipv4(text: &str) -> Option<Ipv4Addr> {
    for token in text.split(|c: char| !c.is_ascii_digit() && c != '.') {
        if token.split('.').count() == 4 {
            if let Ok(ip) = token.parse::<Ipv4Addr>() {
                return Some(ip);
            }
        }
    }
    None
}

fn is_link_local_ipv6(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfe80
}

fn is_ula_ipv6(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xfe00) == 0xfc00
}

fn is_site_local_ipv6(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfec0
}

fn is_tun_ipv6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    s[0] == 0xfdfe && s[1] == 0xdcba
}

fn is_global_routable_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || is_link_local_ipv6(ip)
        || is_ula_ipv6(ip)
        || is_site_local_ipv6(ip)
    {
        return false;
    }
    (ip.segments()[0] & 0xe000) == 0x2000
}

#[cfg_attr(not(test), allow(dead_code))]
fn extract_first_ipv6(text: &str) -> Option<Ipv6Addr> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let head = trimmed
        .split(|c: char| c.is_whitespace() || c == '(' || c == '（')
        .next()
        .unwrap_or("");
    let without_zone = head.split('%').next().unwrap_or("");
    let clean = without_zone.trim_matches(|c| c == '[' || c == ']');
    if !clean.contains(':') {
        return None;
    }
    clean.parse::<Ipv6Addr>().ok()
}

fn is_shared_campus_or_enterprise_dns_suffix(raw: &str) -> bool {
    let s = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if s.is_empty() || !s.contains('.') {
        return false;
    }
    let home_suffixes = [
        ".local",
        ".lan",
        ".home",
        ".home.arpa",
        ".internal",
        ".localdomain",
        "mshome.net",
        "fritz.box",
    ];
    !home_suffixes
        .iter()
        .any(|h| s == h.trim_start_matches('.') || s.ends_with(h))
}

fn is_windows_mobile_hotspot_adapter(header_lower: &str, ipv4s: &[Ipv4Addr]) -> bool {
    let has_ics_ip = ipv4s
        .iter()
        .any(|ip| ip.octets()[0] == 192 && ip.octets()[1] == 168 && ip.octets()[2] == 137);
    let is_hotspot_name = header_lower.contains("wi-fi direct")
        || header_lower.contains("local area connection*")
        || header_lower.contains("本地连接*");
    has_ics_ip && is_hotspot_name
}

#[derive(Default, Debug, Clone)]
pub(crate) struct AdapterSnapshot {
    pub header: String,
    pub disconnected: bool,
    pub shared_campus_suffix: bool,
    pub ipv4s: Vec<Ipv4Addr>,
    pub ipv6s: Vec<Ipv6Addr>,
    pub has_gateway: bool,
    pub dns_ipv4s: Vec<Ipv4Addr>,
    pub dns_ipv6s: Vec<Ipv6Addr>,
    pub has_tun_ipv6_dns: bool,
}

pub(crate) fn evaluate_adapter_snapshots(blocks: Vec<AdapterSnapshot>) -> SystemNetworkAudit {
    let mut audit = SystemNetworkAudit::default();
    for block in blocks {
        if block.disconnected {
            continue;
        }
        let header_lower = block.header.to_lowercase();
        // Filter virtual switches and third-party VPN/mesh adapters (Tailscale/WireGuard/ZeroTier/WSL/Hyper-V)
        // BEFORE checking Wintun/TUN heuristics so their Wintun driver never spoofs Clash/Mihomo TUN active.
        if is_virtual_switch_name(&header_lower) {
            continue;
        }
        let is_tun = is_tun_adapter_name(&header_lower)
            || block.has_tun_ipv6_dns
            || block.ipv4s.iter().copied().any(is_fake_ip_or_tun_ipv4)
            || block.dns_ipv4s.iter().copied().any(is_fake_ip_or_tun_ipv4)
            || block.ipv6s.iter().copied().any(is_tun_ipv6)
            || block.dns_ipv6s.iter().copied().any(is_tun_ipv6);

        if is_tun {
            audit.tun_adapter_active = true;
            continue;
        }

        let is_hotspot = is_windows_mobile_hotspot_adapter(&header_lower, &block.ipv4s);
        if block.shared_campus_suffix && (block.has_gateway || !block.ipv4s.is_empty()) {
            audit.public_wan_detected = true;
        }

        if block.ipv6s.iter().copied().any(is_global_routable_ipv6) {
            audit.global_ipv6_active = true;
        }

        if block.has_gateway || is_hotspot {
            for ip in &block.ipv4s {
                if is_valid_rfc1918_lan_ipv4(*ip) && (!block.shared_campus_suffix || is_hotspot) {
                    let s = ip.to_string();
                    if !audit.lan_ipv4_candidates.contains(&s) {
                        audit.lan_ipv4_candidates.push(s);
                    }
                } else if is_public_routable_ipv4(*ip) {
                    audit.public_wan_detected = true;
                }
            }
        }

        for dns in &block.dns_ipv4s {
            if !dns.is_loopback() && !is_fake_ip_or_tun_ipv4(*dns) {
                audit.secondary_plaintext_dns_active = true;
            }
        }
        for dns6 in &block.dns_ipv6s {
            if is_global_routable_ipv6(*dns6)
                || is_link_local_ipv6(*dns6)
                || (is_ula_ipv6(*dns6) && !is_tun_ipv6(*dns6))
            {
                audit.secondary_plaintext_dns_active = true;
            }
        }
    }

    // 优先将常见家庭路由器 192.168.x.x 排在最前
    audit
        .lan_ipv4_candidates
        .sort_by_key(|ip| if ip.starts_with("192.168.") { 0 } else { 1 });
    audit
}

/// 解析 UTF-8 (`chcp 65001`) 下的 `ipconfig /all` 输出（兼容中英文系统字段），供离线单测与原生 API 失败时回退使用。
#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_windows_ipconfig_utf8(output: &str) -> SystemNetworkAudit {
    let mut blocks: Vec<AdapterSnapshot> = Vec::new();
    let mut current: Option<AdapterSnapshot> = None;
    let mut in_dns_continuation = false;
    let mut in_gateway_continuation = false;

    for raw_line in output.lines() {
        let trimmed = raw_line.trim_end();
        if trimmed.trim().is_empty() {
            continue;
        }
        let is_indented = raw_line.starts_with(' ') || raw_line.starts_with('\t');
        if !is_indented && (trimmed.ends_with(':') || trimmed.ends_with('：')) {
            if let Some(block) = current.take() {
                blocks.push(block);
            }
            current = Some(AdapterSnapshot {
                header: trimmed.to_lowercase(),
                ..Default::default()
            });
            in_dns_continuation = false;
            in_gateway_continuation = false;
            continue;
        }

        let Some(block) = current.as_mut() else {
            continue;
        };
        let line = trimmed.trim();
        let lower = line.to_lowercase();

        // Handle indented IPv6 continuation lines before `split_once(':')` because
        // raw IPv6 addresses contain colons and would otherwise terminate continuation state.
        if (in_dns_continuation || in_gateway_continuation) && extract_first_ipv6(line).is_some() {
            if in_dns_continuation {
                if lower.contains("fdfe:dcba") {
                    block.has_tun_ipv6_dns = true;
                }
                if let Some(ip6) = extract_first_ipv6(line) {
                    if is_tun_ipv6(ip6) {
                        block.has_tun_ipv6_dns = true;
                    }
                    block.dns_ipv6s.push(ip6);
                }
            } else if in_gateway_continuation {
                block.has_gateway = true;
            }
            continue;
        }

        if let Some((left, right)) = line.split_once(':').or_else(|| line.split_once('：')) {
            let key = left.to_lowercase();
            let val = right.trim();
            in_dns_continuation = false;
            in_gateway_continuation = false;

            if (key.contains("media state") || key.contains("媒体状态"))
                && (val.to_lowercase().contains("disconnected") || val.contains("已断开"))
            {
                block.disconnected = true;
            } else if key.contains("dns suffix") || key.contains("dns 后缀") {
                if is_shared_campus_or_enterprise_dns_suffix(val) {
                    block.shared_campus_suffix = true;
                }
            } else if key.contains("description") || key.contains("描述") {
                block.header.push(' ');
                block.header.push_str(&val.to_lowercase());
            } else if key.contains("ipv6 address") || key.contains("ipv6 地址") {
                if let Some(ip6) = extract_first_ipv6(val) {
                    if is_tun_ipv6(ip6) {
                        block.has_tun_ipv6_dns = true;
                    }
                    block.ipv6s.push(ip6);
                }
            } else if key.contains("ipv4 address")
                || key.contains("ip address")
                || key.contains("ipv4 地址")
                || key.contains("ip 地址")
            {
                if let Some(ip) = extract_first_ipv4(val) {
                    block.ipv4s.push(ip);
                }
            } else if key.contains("default gateway") || key.contains("默认网关") {
                if extract_first_ipv4(val).is_some()
                    || extract_first_ipv6(val).is_some()
                    || (!val.is_empty() && val.contains(':'))
                {
                    block.has_gateway = true;
                }
                in_gateway_continuation = true;
            } else if key.contains("dns servers") || key.contains("dns 服务器") {
                if val.to_ascii_lowercase().contains("fdfe:dcba") {
                    block.has_tun_ipv6_dns = true;
                }
                if let Some(ip) = extract_first_ipv4(val) {
                    block.dns_ipv4s.push(ip);
                } else if let Some(ip6) = extract_first_ipv6(val) {
                    if is_tun_ipv6(ip6) {
                        block.has_tun_ipv6_dns = true;
                    }
                    block.dns_ipv6s.push(ip6);
                }
                in_dns_continuation = true;
            }
        } else if in_dns_continuation {
            if lower.contains("fdfe:dcba") {
                block.has_tun_ipv6_dns = true;
            }
            if let Some(ip) = extract_first_ipv4(line) {
                block.dns_ipv4s.push(ip);
            }
        } else if in_gateway_continuation
            && (extract_first_ipv4(line).is_some() || line.contains(':'))
        {
            block.has_gateway = true;
        }
    }
    if let Some(block) = current {
        blocks.push(block);
    }

    evaluate_adapter_snapshots(blocks)
}

pub(crate) fn is_non_english_windows_system_locale_tag(locale_tag: &str, acp: u32) -> bool {
    if acp != 0 && !matches!(acp, 437 | 850 | 1252 | 28591 | 65001) {
        return true;
    }
    let norm = locale_tag.trim().to_ascii_lowercase();
    !norm.is_empty() && norm != "en" && !norm.starts_with("en-") && !norm.starts_with("en_")
}

/// 抽象只读系统策略/凭据元数据探针，支持零真机依赖的合成单测。
pub(crate) trait SystemSecurityProbe {
    /// 读取 `HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient\DisableSmartNameResolution`（DWORD == 1 -> Some(true)）。
    fn read_smhnr_disabled(&self) -> Option<bool>;
    /// 只读遍历 Windows Credential Manager 目标名元数据（绝不读取/复制/暴露任何 `CredentialBlob`），仅返回目标名列表用于计数。
    fn list_dpapi_credential_targets(&self) -> Option<Vec<String>>;
}

pub(crate) fn count_claude_dpapi_targets(targets: &[String]) -> u32 {
    targets
        .iter()
        .filter(|name| {
            let low = name.to_ascii_lowercase();
            low.contains("claude") || low.contains("anthropic")
        })
        .count()
        .min(u32::MAX as usize) as u32
}

pub(crate) fn apply_system_security_probes(
    audit: &mut SystemNetworkAudit,
    probe: &dyn SystemSecurityProbe,
) {
    audit.smhnr_disabled = probe.read_smhnr_disabled();
    audit.dpapi_claude_credential_count = probe
        .list_dpapi_credential_targets()
        .map(|targets| count_claude_dpapi_targets(&targets));
}

#[cfg(target_os = "windows")]
mod win32_native {
    use super::{
        is_non_english_windows_system_locale_tag, is_shared_campus_or_enterprise_dns_suffix,
        is_tun_ipv6, AdapterSnapshot, SystemSecurityProbe,
    };
    use std::ffi::c_void;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use windows_sys::Win32::Globalization::{GetACP, GetSystemDefaultLocaleName};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    };

    const AF_UNSPEC: u32 = 0;
    const AF_INET: u16 = 2;
    const AF_INET6: u16 = 23;
    const GAA_FLAG_INCLUDE_GATEWAYS: u32 = 0x0080;
    const ERROR_SUCCESS: u32 = 0;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    const IF_OPER_STATUS_UP: u32 = 1;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

    #[repr(C)]
    struct SocketAddress {
        lp_sockaddr: *const u8,
        i_sockaddr_length: i32,
    }

    #[repr(C)]
    struct IpAdapterUnicastAddressLh {
        length: u32,
        flags: u32,
        next: *const IpAdapterUnicastAddressLh,
        address: SocketAddress,
    }

    #[repr(C)]
    struct IpAdapterDnsServerAddressXp {
        length: u32,
        reserved: u32,
        next: *const IpAdapterDnsServerAddressXp,
        address: SocketAddress,
    }

    #[repr(C)]
    struct IpAdapterGatewayAddressLh {
        length: u32,
        reserved: u32,
        next: *const IpAdapterGatewayAddressLh,
        address: SocketAddress,
    }

    /// Exact x64 ABI layout of `IP_ADAPTER_ADDRESSES_LH` (Win32 SDK `iptypes.h`) up through `FirstGatewayAddress`.
    #[repr(C)]
    struct IpAdapterAddressesLh {
        length: u32,
        if_index: u32,
        next: *const IpAdapterAddressesLh,
        adapter_name: *const u8,
        first_unicast_address: *const IpAdapterUnicastAddressLh,
        first_anycast_address: *const c_void,
        first_multicast_address: *const c_void,
        first_dns_server_address: *const IpAdapterDnsServerAddressXp,
        dns_suffix: *const u16,
        description: *const u16,
        friendly_name: *const u16,
        physical_address: [u8; 8],
        physical_address_length: u32,
        flags: u32,
        mtu: u32,
        if_type: u32,
        oper_status: u32,
        ipv6_if_index: u32,
        zone_indices: [u32; 16],
        first_prefix: *const c_void,
        transmit_link_speed: u64,
        receive_link_speed: u64,
        first_wins_server_address: *const c_void,
        first_gateway_address: *const IpAdapterGatewayAddressLh,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetAdaptersAddresses(
            family: u32,
            flags: u32,
            reserved: *mut c_void,
            adapter_addresses: *mut IpAdapterAddressesLh,
            size_pointer: *mut u32,
        ) -> u32;
    }

    /// Read-only Win32 `CREDENTIALW` prefix layout; we ONLY inspect `target_name` and NEVER touch `credential_blob`.
    #[repr(C)]
    struct CredentialW {
        flags: u32,
        cred_type: u32,
        target_name: *const u16,
        comment: *const u16,
        last_written_low: u32,
        last_written_high: u32,
        credential_blob_size: u32,
        credential_blob: *const u8,
        persist: u32,
        attribute_count: u32,
        attributes: *const c_void,
        target_alias: *const u16,
        user_name: *const u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredEnumerateW(
            filter: *const u16,
            flags: u32,
            count: *mut u32,
            credentials: *mut *mut *mut CredentialW,
        ) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16, max_units: usize) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while len < max_units && *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }

    unsafe fn sockaddr_to_ip(addr: &SocketAddress) -> Option<IpAddr> {
        if addr.lp_sockaddr.is_null() || addr.i_sockaddr_length < 4 {
            return None;
        }
        let family = u16::from_ne_bytes([*addr.lp_sockaddr, *addr.lp_sockaddr.add(1)]);
        match family {
            AF_INET if addr.i_sockaddr_length >= 8 => {
                let bytes = std::slice::from_raw_parts(addr.lp_sockaddr.add(4), 4);
                Some(IpAddr::V4(Ipv4Addr::new(
                    bytes[0], bytes[1], bytes[2], bytes[3],
                )))
            }
            AF_INET6 if addr.i_sockaddr_length >= 24 => {
                let bytes = std::slice::from_raw_parts(addr.lp_sockaddr.add(8), 16);
                let arr: [u8; 16] = bytes.try_into().ok()?;
                Some(IpAddr::V6(Ipv6Addr::from(arr)))
            }
            _ => None,
        }
    }

    pub(super) fn query_adapters_native() -> Option<Vec<AdapterSnapshot>> {
        let mut buf_len: u32 = 32 * 1024;
        let mut buf: Vec<u8> = Vec::new();
        for _ in 0..3 {
            buf.resize(buf_len as usize, 0);
            let status = unsafe {
                GetAdaptersAddresses(
                    AF_UNSPEC,
                    GAA_FLAG_INCLUDE_GATEWAYS,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr().cast::<IpAdapterAddressesLh>(),
                    &mut buf_len,
                )
            };
            if status == ERROR_SUCCESS {
                break;
            }
            if status != ERROR_BUFFER_OVERFLOW || buf_len > 4 * 1024 * 1024 {
                return None;
            }
        }
        let mut out = Vec::new();
        let mut cur = buf.as_ptr().cast::<IpAdapterAddressesLh>();
        let mut guard = 0usize;
        while !cur.is_null() && guard < 256 {
            guard += 1;
            let adapter = unsafe { &*cur };
            if adapter.if_type != IF_TYPE_SOFTWARE_LOOPBACK {
                let friendly = unsafe { wide_ptr_to_string(adapter.friendly_name, 256) };
                let desc = unsafe { wide_ptr_to_string(adapter.description, 256) };
                let dns_suffix = unsafe { wide_ptr_to_string(adapter.dns_suffix, 256) };
                let mut snap = AdapterSnapshot {
                    header: format!("{friendly} {desc}").to_lowercase(),
                    disconnected: adapter.oper_status != IF_OPER_STATUS_UP,
                    shared_campus_suffix: is_shared_campus_or_enterprise_dns_suffix(&dns_suffix),
                    ..Default::default()
                };

                let mut u = adapter.first_unicast_address;
                let mut u_guard = 0usize;
                while !u.is_null() && u_guard < 64 {
                    u_guard += 1;
                    let ua = unsafe { &*u };
                    if let Some(ip) = unsafe { sockaddr_to_ip(&ua.address) } {
                        match ip {
                            IpAddr::V4(v4) => snap.ipv4s.push(v4),
                            IpAddr::V6(v6) => {
                                if is_tun_ipv6(v6) {
                                    snap.has_tun_ipv6_dns = true;
                                }
                                snap.ipv6s.push(v6);
                            }
                        }
                    }
                    u = ua.next;
                }

                let mut d = adapter.first_dns_server_address;
                let mut d_guard = 0usize;
                while !d.is_null() && d_guard < 32 {
                    d_guard += 1;
                    let da = unsafe { &*d };
                    if let Some(ip) = unsafe { sockaddr_to_ip(&da.address) } {
                        match ip {
                            IpAddr::V4(v4) => snap.dns_ipv4s.push(v4),
                            IpAddr::V6(v6) => {
                                if is_tun_ipv6(v6) {
                                    snap.has_tun_ipv6_dns = true;
                                }
                                snap.dns_ipv6s.push(v6);
                            }
                        }
                    }
                    d = da.next;
                }

                // FirstGatewayAddress is only present when `Length >= offset + ptr_size`.
                let min_len = std::mem::size_of::<IpAdapterAddressesLh>() as u32;
                if adapter.length >= min_len && !adapter.first_gateway_address.is_null() {
                    let mut g = adapter.first_gateway_address;
                    let mut g_guard = 0usize;
                    while !g.is_null() && g_guard < 16 {
                        g_guard += 1;
                        let ga = unsafe { &*g };
                        if unsafe { sockaddr_to_ip(&ga.address) }.is_some() {
                            snap.has_gateway = true;
                            break;
                        }
                        g = ga.next;
                    }
                }
                out.push(snap);
            }
            cur = adapter.next;
        }
        Some(out)
    }

    pub(super) fn detect_non_english_system_locale() -> bool {
        let acp = unsafe { GetACP() };
        let mut buf = [0u16; 85];
        let count = unsafe { GetSystemDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        let tag = if count > 1 {
            String::from_utf16_lossy(&buf[..count as usize - 1])
        } else {
            String::new()
        };
        is_non_english_windows_system_locale_tag(&tag, acp)
    }

    pub(super) struct Win32SecurityProbe;

    impl SystemSecurityProbe for Win32SecurityProbe {
        fn read_smhnr_disabled(&self) -> Option<bool> {
            let subkey: Vec<u16> = "SOFTWARE\\Policies\\Microsoft\\Windows NT\\DNSClient\0"
                .encode_utf16()
                .collect();
            let value_name: Vec<u16> = "DisableSmartNameResolution\0".encode_utf16().collect();
            let mut hkey: HKEY = std::ptr::null_mut();
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_LOCAL_MACHINE,
                    subkey.as_ptr(),
                    0,
                    KEY_READ,
                    &mut hkey,
                )
            };
            if opened != ERROR_SUCCESS {
                // Policy key absent means Windows default (SMHNR enabled = not disabled).
                return Some(false);
            }
            let mut reg_type: u32 = 0;
            let mut data: u32 = 0;
            let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
            let queried = unsafe {
                RegQueryValueExW(
                    hkey,
                    value_name.as_ptr(),
                    std::ptr::null_mut(),
                    &mut reg_type,
                    (&mut data as *mut u32).cast::<u8>(),
                    &mut data_len,
                )
            };
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            if queried == ERROR_SUCCESS && reg_type == REG_DWORD && data_len == 4 {
                Some(data == 1)
            } else {
                Some(false)
            }
        }

        fn list_dpapi_credential_targets(&self) -> Option<Vec<String>> {
            let mut count: u32 = 0;
            let mut creds: *mut *mut CredentialW = std::ptr::null_mut();
            let ok = unsafe { CredEnumerateW(std::ptr::null(), 0, &mut count, &mut creds) };
            if ok == 0 {
                // ERROR_NOT_FOUND (1168) -> zero credentials; other errors -> None.
                let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                return (err == 1168).then(Vec::new);
            }
            let mut names = Vec::new();
            if !creds.is_null() {
                let capped = (count as usize).min(2048);
                for i in 0..capped {
                    let ptr = unsafe { *creds.add(i) };
                    if !ptr.is_null() {
                        // Read ONLY target_name metadata; NEVER read credential_blob!
                        let target = unsafe { wide_ptr_to_string((*ptr).target_name, 256) };
                        if !target.is_empty() {
                            names.push(target);
                        }
                    }
                }
                unsafe {
                    CredFree(creds.cast::<c_void>());
                }
            }
            Some(names)
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn detect_non_english_system_locale() -> bool {
    let _ = is_non_english_windows_system_locale_tag("", 0);
    false
}

pub(super) fn inspect_system_network() -> SystemNetworkAudit {
    #[cfg(target_os = "windows")]
    {
        let non_english_system_locale = win32_native::detect_non_english_system_locale();
        let mut audit = if let Some(adapters) = win32_native::query_adapters_native() {
            evaluate_adapter_snapshots(adapters)
        } else {
            // Fallback to `ipconfig /all` only if Win32 GetAdaptersAddresses unexpectedly fails.
            use std::os::windows::process::CommandExt;
            use std::process::{Command, Stdio};
            Command::new("cmd.exe")
                .creation_flags(0x08000000)
                .args(["/d", "/c", "chcp 65001 >nul && ipconfig /all"])
                .stdin(Stdio::null())
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| parse_windows_ipconfig_utf8(&String::from_utf8_lossy(&out.stdout)))
                .unwrap_or_default()
        };
        audit.non_english_system_locale = non_english_system_locale;
        apply_system_security_probes(&mut audit, &win32_native::Win32SecurityProbe);
        audit
    }

    // 非 Windows 平台纯内核路由表回退探测（不发任何真实线上包）
    #[cfg(not(target_os = "windows"))]
    {
        let non_english_system_locale = detect_non_english_system_locale();
        let mut audit = SystemNetworkAudit {
            non_english_system_locale,
            ..Default::default()
        };
        for probe_target in ["192.168.1.1:80", "10.0.0.1:80", "172.16.0.1:80"] {
            if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
                if sock.connect(probe_target).is_ok() {
                    if let Ok(std::net::SocketAddr::V4(local)) = sock.local_addr() {
                        let ip = *local.ip();
                        if is_fake_ip_or_tun_ipv4(ip) {
                            audit.tun_adapter_active = true;
                        } else if is_valid_rfc1918_lan_ipv4(ip) {
                            let s = ip.to_string();
                            if !audit.lan_ipv4_candidates.contains(&s) {
                                audit.lan_ipv4_candidates.push(s);
                            }
                        } else if is_public_routable_ipv4(ip) {
                            audit.public_wan_detected = true;
                        }
                    }
                }
            }
        }
        audit
    }
}

pub(crate) fn system_tun_and_dns_status() -> (bool, bool) {
    let audit = inspect_system_network();
    (
        audit.tun_adapter_active,
        audit.secondary_plaintext_dns_active,
    )
}
