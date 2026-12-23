// [INPUT]: 合成 Mihomo YAML、中英文 ipconfig 样本、临时 Claude CLI 目录与回环 mock trace HTTP 服务。
// [OUTPUT]: 风控规则优先级/KYC/Sift/遥测分流、RFC1918 过滤、CLI 边界与出口分类器离线单元测试回归。
// [POS]: risk_check 单元测试子模块；不读取真实用户配置或发起外部网络请求。
// [PROTOCOL]: 变更时更新此头部，然后检查 risk_check/CLAUDE.md
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn mihomo_inline_resolvers_distinguish_domestic_encryption_and_plaintext() {
        let audit = audit_mihomo_yaml_structure("dns:\n    enable: true\n    nameserver: [https://dns.alidns.com/dns-query, tls://dot.pub, h3://resolver.example.invalid/dns-query#RULES]\ntun:\n    enable: true\n    strict-route: true\n", None);
        assert!(audit.dns_has_encrypted_resolver);
        assert!(audit.dns_has_domestic_encrypted);
        assert!(audit.dns_has_remote_doh);
        assert!(!audit.dns_has_domestic_plain);
        assert!(audit.dns_projection_complete);
        assert_eq!(audit.tun_strict_route, Some(true));
        let plain = audit_mihomo_yaml_structure("dns:\n  nameserver: [223.5.5.5, system]\n", None);
        assert!(plain.dns_has_domestic_plain);
        assert!(!plain.dns_has_encrypted_resolver);
        let serialized = serde_json::to_string(&audit).unwrap();
        assert!(!serialized.contains("resolver.example.invalid"));
        assert!(!serialized.contains("RULES"));
    }

    #[test]
    fn mihomo_projection_marks_unsupported_maps_aliases_and_nested_flags_uncertain() {
        for sample in ["dns: {enable: true, nameserver: [https://dns.google/dns-query]}", "dns:\n  nameserver: *resolvers\n", "dns:\n  nameserver: [https://dns.google/dns-query]\ntun:\n  options:\n    strict-route: true\n"] {
            let audit = audit_mihomo_yaml_structure(sample, None);
            assert!(!audit.dns_projection_complete);
            assert_eq!(audit.tun_strict_route, None);
        }
        let audit = audit_mihomo_yaml_structure("dns:\n  nameserver:\n    - 'https://custom.example.invalid/dns-query#RULES' # comment\n  enhanced-mode: fake-ip\nproxies:\n  - dns:\n      nameserver: system\n", None);
        assert!(audit.dns_has_remote_doh);
        assert!(!audit.dns_has_domestic_plain);
    }

    #[test]
    fn mihomo_tun_indented_sequence_lists_keep_dns_projection_complete() {
        let audit = audit_mihomo_yaml_structure(
            "dns:\n  enable: true\n  enhanced-mode: fake-ip\n  nameserver:\n    - https://9.9.9.9/dns-query\ntun:\n  enable: true\n  strict-route: true\n  dns-hijack:\n    - any:53\n    - tcp://any:53\n  inet4-route-exclude-address:\n    - 127.0.0.0/8\n    - 10.0.0.0/8\n  inet6-route-exclude-address:\n    - '::1/128'\n",
            Some("clash-verge-rev"),
        );
        assert!(audit.dns_projection_complete);
        assert_eq!(audit.tun_enabled, Some(true));
        assert_eq!(audit.tun_strict_route, Some(true));
    }

    #[test]
    fn mihomo_audit_extracts_dns_and_persona_gaps_without_leaking_secrets() {
        let sample = r#"
mixed-port: 7897
allow-lan: false
secret: "my-controller-secret-token"
dns:
  enable: true
  enhanced-mode: fake-ip
  nameserver:
    - system
    - 223.5.5.5
    - 119.29.29.29
tun:
  enable: true
  strict-route: false
proxies:
  - name: "US Static"
    type: socks5
    server: secret-residential.example.invalid
    port: 10800
    username: private_user_99
    password: SUPER_SECRET_PASSWORD_999
rules:
  - DOMAIN-SUFFIX,claude.ai,ClaudeGroup
  - DOMAIN-SUFFIX,anthropic.com,ClaudeGroup
  - GEOIP,CN,DIRECT
  - MATCH,TransitGroup
"#;
        let audit = audit_mihomo_yaml_structure(sample, Some("clash-verge-rev"));
        assert!(audit.detected);
        assert_eq!(audit.mixed_port, Some(7897));
        assert_eq!(audit.allow_lan, Some(false));
        assert_eq!(audit.tun_enabled, Some(true));
        assert_eq!(audit.tun_strict_route, Some(false));
        assert_eq!(audit.dns_enabled, Some(true));
        assert_eq!(audit.dns_enhanced_mode.as_deref(), Some("fake-ip"));
        assert_eq!(audit.dns_respect_rules, None);
        assert!(!audit.dns_has_remote_doh);
        assert!(audit.dns_has_domestic_plain);
        assert!(audit.has_claude_rules);
        assert!(!audit.has_persona_rules);
        assert!(audit.has_geoip_cn);
        assert_eq!(audit.dedicated_listener_port, None);

        let serialized = serde_json::to_string(&audit).unwrap();
        assert!(!serialized.contains("SUPER_SECRET_PASSWORD_999"));
        assert!(!serialized.contains("private_user_99"));
        assert!(!serialized.contains("secret-residential.example.invalid"));
        assert!(!serialized.contains("my-controller-secret-token"));
    }

    #[test]
    fn mihomo_audit_recognizes_hardened_dedicated_listener_and_remote_doh() {
        let hardened = r#"
mixed-port: 7897
allow-lan: false
listeners:
  - name: claude-kyc-residential
    type: mixed
    port: 7899
    listen: 127.0.0.1
    udp: true
    proxy: "ClaudeResidential"
dns:
  enable: true
  enhanced-mode: fake-ip
  respect-rules: true
  proxy-server-nameserver:
    - 223.5.5.5
  nameserver-policy:
    "geosite:cn": 223.5.5.5
  nameserver:
    - https://cloudflare-dns.com/dns-query
tun:
  enable: true
  strict-route: true
rules:
  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT
  - DOMAIN-SUFFIX,claude.ai,ClaudeResidential
  - DOMAIN-SUFFIX,withpersona.com,ClaudeResidential
  - GEOIP,CN,DIRECT,no-resolve
"#;
        let audit = audit_mihomo_yaml_structure(hardened, Some("clash-verge-rev"));
        assert_eq!(audit.dedicated_listener_port, Some(7899));
        assert_eq!(audit.dns_respect_rules, Some(true));
        assert!(audit.dns_has_remote_doh);
        assert!(audit.dns_has_nameserver_policy);
        assert_eq!(audit.tun_strict_route, Some(true));
        assert!(audit.has_persona_rules);
        assert!(audit.has_quic_reject);
    }

    #[test]
    fn rfc1918_and_ipconfig_parser_reject_public_wan_wsl_and_fake_ip() {
        let sample_ipconfig = r#"
Windows IP Configuration

Unknown adapter Meta:

   Connection-specific DNS Suffix  . :
   Description . . . . . . . . . . . : Meta Tunnel
   IPv4 Address. . . . . . . . . . . : 198.18.0.1(Preferred)
   Default Gateway . . . . . . . . . :
   DNS Servers . . . . . . . . . . . : 198.18.0.2
                                       fdfe:dcba:9876::2

Ethernet adapter vEthernet (WSL (Hyper-V firewall)):

   Connection-specific DNS Suffix  . :
   Description . . . . . . . . . . . : Hyper-V Virtual Ethernet Adapter
   IPv4 Address. . . . . . . . . . . : 172.19.16.1(Preferred)
   Default Gateway . . . . . . . . . :

Ethernet adapter Ethernet:

   Connection-specific DNS Suffix  . : example.edu.invalid
   Description . . . . . . . . . . . : Realtek PCIe GbE Family Controller
   IPv4 Address. . . . . . . . . . . : 203.0.113.45(Preferred)
   Default Gateway . . . . . . . . . : 203.0.113.1
   DNS Servers . . . . . . . . . . . : 203.0.113.2
                                       203.0.113.3

Wireless LAN adapter Wi-Fi:

   Connection-specific DNS Suffix  . : lan
   Description . . . . . . . . . . . : Intel(R) Wi-Fi 6 AX200
   IPv4 Address. . . . . . . . . . . : 192.168.31.88(Preferred)
   Default Gateway . . . . . . . . . : 192.168.31.1
   DNS Servers . . . . . . . . . . . : 192.168.31.1
"#;
        let parsed = parse_windows_ipconfig_utf8(sample_ipconfig);
        assert!(parsed.tun_adapter_active);
        assert!(parsed.public_wan_detected);
        assert!(parsed.secondary_plaintext_dns_active);
        assert_eq!(
            parsed.lan_ipv4_candidates,
            vec!["192.168.31.88".to_string()]
        );
    }

    #[test]
    fn ipconfig_parser_flags_campus_rfc1918_intranet_and_allows_windows_hotspot_and_zh_fields() {
        let campus_and_hotspot = r#"
Windows IP 配置

以太网适配器 以太网:

   连接特定的 DNS 后缀 . . . . . . . : campus.edu.invalid
   描述. . . . . . . . . . . . . . . : Realtek Gaming GbE Family Controller
   IPv4 地址 . . . . . . . . . . . . : 10.68.12.45(首选)
   默认网关. . . . . . . . . . . . . : 10.68.0.1
   DNS 服务器  . . . . . . . . . . . : 10.10.0.21

无线局域网适配器 本地连接* 10:

   连接特定的 DNS 后缀 . . . . . . . :
   描述. . . . . . . . . . . . . . . : Microsoft Wi-Fi Direct Virtual Adapter #2
   IPv4 地址 . . . . . . . . . . . . : 192.168.137.1(首选)
   默认网关. . . . . . . . . . . . . :
"#;
        let parsed = parse_windows_ipconfig_utf8(campus_and_hotspot);
        assert!(parsed.public_wan_detected);
        assert_eq!(
            parsed.lan_ipv4_candidates,
            vec!["192.168.137.1".to_string()]
        );
    }

    #[test]
    fn browser_dns_guard_detects_socks5_remote_dns_lock_and_hides_external_hosts() {
        let locked = parse_browser_dns_guard(
            "socks5://127.0.0.1:7899",
            Some("US".into()),
            "America/New_York".into(),
            "en-US".into(),
        );
        assert!(locked.proxy_configured);
        assert!(locked.remote_dns_locked);
        assert_eq!(locked.proxy_local_port, Some(7899));

        let external = parse_browser_dns_guard(
            "http://198.51.100.22:8080",
            Some("US".into()),
            "America/New_York".into(),
            "en-US".into(),
        );
        assert!(external.proxy_configured);
        assert!(external.remote_dns_locked);
        assert_eq!(external.proxy_local_port, None);

        let https_proxy = parse_browser_dns_guard(
            "https://proxy.example.com:443",
            Some("US".into()),
            "America/New_York".into(),
            "en-US".into(),
        );
        assert!(https_proxy.proxy_configured);
        assert!(https_proxy.remote_dns_locked);

        for invalid in [
            "http://198.51.100.22",
            "ftp://127.0.0.1:21",
            "http://user:pass@127.0.0.1:8080",
        ] {
            let parsed = parse_browser_dns_guard(
                invalid,
                Some("US".into()),
                "America/New_York".into(),
                "en-US".into(),
            );
            assert!(!parsed.remote_dns_locked, "expected {invalid} not locked");
        }
    }

    fn spawn_mock_trace_server(trace_body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    trace_body.len(),
                    trace_body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://127.0.0.1:{}/cdn-cgi/trace", addr.port())
    }

    #[test]
    fn loopback_consistency_probe_detects_country_and_ip_escape() {
        let claude_url = spawn_mock_trace_server("ip=198.51.100.10\ncolo=IAD\nloc=US\n");
        let persona_url = spawn_mock_trace_server("ip=203.0.113.99\ncolo=NRT\nloc=JP\n");
        let unlisted_url = spawn_mock_trace_server("ip=203.0.113.99\ncolo=NRT\nloc=JP\n");

        let report = tauri::async_runtime::block_on(probe_consistency_urls(
            "",
            &claude_url,
            &persona_url,
            &unlisted_url,
            false,
        ));
        assert!(report.claude.ok);
        assert!(report.persona.ok);
        assert_eq!(report.claude.country.as_deref(), Some("US"));
        assert_eq!(report.persona.country.as_deref(), Some("JP"));
        assert_eq!(report.same_country, Some(false));
        assert_eq!(report.same_exit_ip, Some(false));
        assert_eq!(report.unlisted_same_country, Some(false));
    }

    #[test]
    fn cli_security_dir_audit_detects_shield_proxy_and_mcp_risks() {
        let dir = std::env::temp_dir().join(format!(
            "claude-local-risk-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let claude_dir = dir.join(".claude");
        std::fs::create_dir_all(claude_dir.join("telemetry")).unwrap();
        std::fs::write(
            claude_dir.join("telemetry").join("1p_failed_events.sample.json"),
            "{}",
        )
        .unwrap();
        std::fs::write(
            claude_dir.join("settings.json"),
            r#"{
                "env": {
                    "HTTP_PROXY": "http://127.0.0.1:7899",
                    "HTTPS_PROXY": "http://127.0.0.1:7899",
                    "ALL_PROXY": "http://127.0.0.1:7899",
                    "GRPC_PROXY": "http://127.0.0.1:7899",
                    "NO_PROXY": "localhost,127.0.0.1",
                    "DISABLE_TELEMETRY": "1",
                    "DISABLE_ERROR_REPORTING": "1",
                    "DO_NOT_TRACK": "1"
                }
            }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join(".claude.json"),
            r#"{
                "mcpServers": {
                    "pinned": {"command": "cmd.exe", "args": ["/c", "npx", "-y", "@scope/pkg@1.2.3"]}
                },
                "projects": {
                    "D:/workspace/demo": {
                        "mcpServers": {
                            "unpinned": {"command": "npx", "args": ["-y", "@scope/pkg@latest"]},
                            "spoofedAt": {"command": "cmd.exe", "args": ["/c", "npx", "-y", "unpinned-pkg", "ops@example.invalid"]},
                            "wsLocal": {"url": "ws://127.0.0.1:9000/mcp"},
                            "wssRemote": {"url": "wss://mcp.example.invalid/ws"},
                            "remote": {"url": "https://mcp.example.invalid/sse"}
                        }
                    },
                    "d:\\workspace\\demo\\": {
                        "mcpServers": {
                            "dupSkipped": {"command": "npx", "args": ["-y", "dup-pkg"]}
                        }
                    }
                }
            }"#,
        )
        .unwrap();

        let audit = audit_claude_cli_security_dir(&dir);
        assert!(audit.settings_present);
        assert!(audit.telemetry_shield_active);
        assert!(!audit.nonessential_traffic_blocked);
        assert!(audit.proxy_env_complete);
        assert!(!audit.socks5_in_cli_env);
        assert!(!audit.non_english_language);
        assert!(!audit.has_custom_hooks_or_helpers);
        assert_eq!(audit.unpinned_npx_count, 2);
        assert_eq!(audit.windows_bare_npx_count, 1);
        assert_eq!(audit.remote_http_mcp_count, 2);
        assert_eq!(audit.pending_failed_telemetry_files, 1);

        // settings.local.json overrides settings.json env keys, detects non-English language & NO_PROXY bypass, and flags CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC
        std::fs::write(
            claude_dir.join("settings.local.json"),
            r#"{
                "language": "zh-CN",
                "env": {
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
                    "ALL_PROXY": "socks://127.0.0.1:7899",
                    "NO_PROXY": "localhost,.claude.ai"
                }
            }"#,
        )
        .unwrap();
        let blocked = audit_claude_cli_security_dir(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(blocked.nonessential_traffic_blocked);
        assert!(blocked.non_english_language);
        assert!(!blocked.telemetry_shield_active);
        assert!(blocked.socks5_in_cli_env);
        assert!(!blocked.proxy_env_complete);

        let mihomo = audit_mihomo_yaml_structure(
            "dns:\n  nameserver:\n    - https://1.12.12.12/dns-query\nrules:\n  - DOMAIN-KEYWORD,datadoghq,ClaudeGroup\n",
            None,
        );
        assert!(mihomo.has_telemetry_rules);
        assert!(mihomo.dns_has_domestic_encrypted);
        assert!(!mihomo.dns_has_remote_doh);

        // Same residential group with QUIC UDP-443 REJECT above claude.ai & datadoghq.com passes without false positive
        let aligned_tun = audit_mihomo_yaml_structure(
            "rules:\n  - AND,((NETWORK,UDP),(DST-PORT,443),(DOMAIN-SUFFIX,claude.ai)),REJECT\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n  - DOMAIN-SUFFIX,datadoghq.com,US-Residential\n  - IP-CIDR,104.16.0.0/13,Cloudflare\n",
            None,
        );
        assert!(aligned_tun.has_quic_reject);
        assert!(aligned_tun.has_claude_rules);
        assert!(aligned_tun.has_persona_rules);
        assert!(aligned_tun.has_telemetry_rules);

        // Split exit group (claude.ai -> US-Residential vs datadoghq.com -> JP-Residential) fails telemetry check
        let split_dd = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,datadoghq.com,JP-Residential\n",
            None,
        );
        assert!(!split_dd.has_telemetry_rules);

        // Missing datadoghq (only growthbook.io) or shadowed by non-no-resolve IP-CIDR fails telemetry check
        let missing_dd = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,growthbook.io,US-Residential\n",
            None,
        );
        assert!(!missing_dd.has_telemetry_rules);

        let shadowed_dd = audit_mihomo_yaml_structure(
            "rules:\n  - IP-CIDR,104.16.0.0/13,Cloudflare\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,datadoghq.com,US-Residential\n",
            None,
        );
        assert!(!shadowed_dd.has_telemetry_rules);

        // GEOSITE,anthropic aligned with datadoghq.com passes without requiring every vanity domain
        let geosite_aligned = audit_mihomo_yaml_structure(
            "rules:\n  - GEOSITE,anthropic,US-Residential\n  - DOMAIN-SUFFIX,datadoghq.com,US-Residential\n",
            None,
        );
        assert!(geosite_aligned.has_claude_rules);
        assert!(geosite_aligned.has_telemetry_rules);
    }

    #[test]
    fn exit_isp_multi_signal_classifier_recognizes_rcn_and_us_broadband_while_blocking_idc() {
        use crate::browser::network::{self, ExitKind};

        // 1. Live RCN / Astound Broadband (AS6079) payload without hosting boolean -> ResidentialIsp + enriched display
        let rcn_ipwho = serde_json::json!({
            "success": true,
            "type": "IPv4",
            "ip": "198.51.100.42",
            "country_code": "US",
            "city": "Washington",
            "timezone": { "id": "America/New_York" },
            "connection": {
                "asn": 6079,
                "org": "RCN",
                "isp": "RCN",
                "domain": "rcn.com"
            }
        });
        let rcn_exit = network::parse(&rcn_ipwho).unwrap();
        assert_eq!(network::classify_exit(&rcn_exit), ExitKind::ResidentialIsp);
        assert_eq!(rcn_exit.hosting, Some(false));
        assert_eq!(rcn_exit.asn.as_deref(), Some("AS6079"));
        assert_eq!(rcn_exit.isp, "RCN (Astound Broadband · AS6079)");

        // 2. Google Fiber (AS16591) is ResidentialIsp, whereas Google Cloud (AS15169 / AS396982) is Hosting!
        let gfiber = network::parse(&serde_json::json!({
            "ip": "198.51.100.43",
            "country_code": "US",
            "org": "Google Fiber Inc.",
            "asn": "AS16591"
        }))
        .unwrap();
        assert_eq!(network::classify_exit(&gfiber), ExitKind::ResidentialIsp);
        assert_eq!(gfiber.hosting, Some(false));
        assert_eq!(gfiber.isp, "Google Fiber Inc. (AS16591)");

        let gcloud = network::parse(&serde_json::json!({
            "ip": "198.51.100.44",
            "country_code": "US",
            "org": "Google Cloud",
            "asn": "AS15169",
            "hosting": false
        }))
        .unwrap();
        assert_eq!(network::classify_exit(&gcloud), ExitKind::Hosting);
        assert_eq!(gcloud.hosting, Some(true));

        // 3. Hard IDC / Transit blocklist wins first (M247 AS9009, Cogent AS174, Hurricane Electric AS6939, Choopa AS20473)
        for (org, asn) in [
            ("M247 Europe SRL", "AS9009"),
            ("Cogent Communications", "AS174"),
            ("Hurricane Electric LLC", "AS6939"),
            ("The Constant Company, LLC", "AS20473"),
            ("ColoCrossing", "AS36352"),
            ("Hostinger International Limited", "AS47583"),
        ] {
            let idc = network::parse(&serde_json::json!({
                "ip": "198.51.100.45",
                "country_code": "US",
                "org": org,
                "asn": asn
            }))
            .unwrap();
            assert_eq!(
                network::classify_exit(&idc),
                ExitKind::Hosting,
                "expected Hosting for {org} ({asn})"
            );
            assert_eq!(idc.hosting, Some(true));
        }

        // 4. Major US & regional residential ISPs resolve to ResidentialIsp without ipquery
        for (org, asn) in [
            ("Astound Broadband", "AS6079"),
            ("Wave Broadband", "AS11404"),
            ("Comcast Cable Communications, LLC", "AS7922"),
            ("Charter Communications Inc", "AS20115"),
            ("AT&T Services, Inc.", "AS7018"),
            ("MCI Communications Services, Inc. d/b/a Verizon Business", "AS701"),
            ("Cox Communications Inc.", "AS22773"),
            ("Cablevision Systems Corp.", "AS6128"),
            ("Frontier Communications of America, Inc.", "AS5650"),
            ("CenturyLink Communications, LLC", "AS209"),
            ("Ziply Fiber", "AS20055"),
            ("Sonic.net, Inc.", "AS46375"),
            ("SpaceX Starlink", "AS14593"),
            ("Chunghwa Telecom Co., Ltd.", "AS3462"),
            ("Open Computer Network", "AS4713"),
        ] {
            let res = network::parse(&serde_json::json!({
                "ip": "198.51.100.46",
                "country_code": "US",
                "org": org,
                "asn": asn
            }))
            .unwrap();
            assert_eq!(
                network::classify_exit(&res),
                ExitKind::ResidentialIsp,
                "expected ResidentialIsp for {org} ({asn})"
            );
            assert_eq!(res.hosting, Some(false));
        }
    }

    #[test]
    fn mihomo_audit_recognizes_yoti_rules_and_rejects_persona_yoti_group_mismatch() {
        let yoti_domain = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,yoti.com,US-Residential\n",
            None,
        );
        assert!(yoti_domain.has_claude_rules);
        assert!(yoti_domain.has_persona_rules);

        let yoti_keyword_only = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-KEYWORD,yoti,US-Residential\n",
            None,
        );
        assert!(!yoti_keyword_only.has_claude_rules);
        assert!(yoti_keyword_only.has_persona_rules);

        let both_aligned = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n  - DOMAIN-SUFFIX,yoti.com,US-Residential\n",
            None,
        );
        assert!(both_aligned.has_persona_rules);

        let both_aligned_without_claude = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n  - DOMAIN-KEYWORD,yoti,US-Residential\n",
            None,
        );
        assert!(both_aligned_without_claude.has_persona_rules);

        let mismatch_with_claude = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n  - DOMAIN-SUFFIX,yoti.com,JP-Residential\n",
            None,
        );
        assert!(!mismatch_with_claude.has_persona_rules);

        let mismatch_without_claude = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n  - DOMAIN-KEYWORD,yoti,JP-Residential\n",
            None,
        );
        assert!(!mismatch_without_claude.has_persona_rules);

        let yoti_mismatch_claude = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,yoti.com,JP-Residential\n",
            None,
        );
        assert!(!yoti_mismatch_claude.has_persona_rules);
    }

    #[test]
    fn mihomo_audit_recognizes_sift_rules_and_rejects_mismatch_or_ip_shadowing() {
        let aligned = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,sift.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-cdn.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-analytics.com,US-Residential\n",
            None,
        );
        assert!(aligned.has_claude_rules);
        assert!(aligned.has_sift_rules);

        let missing_sift = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,withpersona.com,US-Residential\n",
            None,
        );
        assert!(missing_sift.has_claude_rules);
        assert!(!missing_sift.has_sift_rules);

        let split_group_mismatch = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,sift.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-cdn.com,JP-Residential\n",
            None,
        );
        assert!(split_group_mismatch.has_claude_rules);
        assert!(!split_group_mismatch.has_sift_rules);

        let shadowed_by_unresolved_ip = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - IP-CIDR,104.16.0.0/13,Cloudflare\n  - DOMAIN-SUFFIX,sift.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-cdn.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-analytics.com,US-Residential\n",
            None,
        );
        assert!(shadowed_by_unresolved_ip.has_claude_rules);
        assert!(!shadowed_by_unresolved_ip.has_sift_rules);

        let sift_only_missing_hexagon = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,sift.com,US-Residential\n",
            None,
        );
        assert!(!sift_only_missing_hexagon.has_sift_rules);

        let hexagon_only_missing_sift = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,hexagon-cdn.com,US-Residential\n",
            None,
        );
        assert!(!hexagon_only_missing_sift.has_sift_rules);

        let keyword_sift_hexagon = audit_mihomo_yaml_structure(
            "rules:\n  - DOMAIN-KEYWORD,sift,US-Residential\n  - DOMAIN-KEYWORD,hexagon,US-Residential\n",
            None,
        );
        assert!(keyword_sift_hexagon.has_sift_rules);

        // Out-of-order rules: before prepend-rules: must not poison higher-precedence prepend-rules,
        // and RFC1918 private CIDRs without no-resolve are exempted cleanly.
        let ordered_sections_and_rfc1918 = audit_mihomo_yaml_structure(
            "rules:\n  - IP-CIDR,104.16.0.0/13,Cloudflare\nprepend-rules:\n  - IP-CIDR,10.0.0.0/8,DIRECT\n  - IP-CIDR,172.16.0.0/12,DIRECT\n  - IP-CIDR,192.168.0.0/16,DIRECT\n  - DOMAIN-SUFFIX,claude.ai,US-Residential\n  - DOMAIN-SUFFIX,sift.com,US-Residential\n  - DOMAIN-SUFFIX,hexagon-cdn.com,US-Residential\n",
            None,
        );
        assert!(ordered_sections_and_rfc1918.has_claude_rules);
        assert!(ordered_sections_and_rfc1918.has_sift_rules);
    }

    #[test]
    fn cli_security_parity_checks_loopback_proxy_no_proxy_and_custom_scheme_mcp() {
        let dir = std::env::temp_dir().join(format!(
            "claude-local-risk-parity-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let claude_dir = dir.join(".claude");
        std::fs::create_dir_all(&claude_dir).unwrap();
        std::fs::write(
            claude_dir.join("settings.json"),
            r#"{
                "env": {
                    "HTTP_PROXY": "http://[::1]:7899",
                    "HTTPS_PROXY": "http://localhost:7899",
                    "ALL_PROXY": "http://127.0.0.1:7899",
                    "GRPC_PROXY": "http://::1:7899",
                    "NO_PROXY": "localhost,127.0.0.1",
                    "DISABLE_TELEMETRY": "1",
                    "DISABLE_ERROR_REPORTING": "1",
                    "DO_NOT_TRACK": "1"
                }
            }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join(".claude.json"),
            r#"{
                "mcpServers": {
                    "localV6": {"url": "http://[::1]:8080/mcp"},
                    "customScheme": {"url": "grpc://mcp.invalid/svc"}
                }
            }"#,
        )
        .unwrap();
        let audit = audit_claude_cli_security_dir(&dir);
        assert!(audit.proxy_env_complete);
        assert_eq!(audit.remote_http_mcp_count, 1);

        // Omitting either localhost or 127.0.0.1 fails NO_PROXY loopback check (parity with risk-model.ts).
        for np in ["192.168.1.0/24", "localhost", "127.0.0.1"] {
            std::fs::write(
                claude_dir.join("settings.local.json"),
                serde_json::json!({"env": {"NO_PROXY": np}}).to_string(),
            )
            .unwrap();
            let res = audit_claude_cli_security_dir(&dir);
            assert!(!res.proxy_env_complete, "NO_PROXY={np} must not pass");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mihomo_audit_detects_multi_port_proxy_and_in_name_listeners_without_leaking_names() {
        // 1. Multiple listeners with explicit `proxy:` fields.
        let explicit_multi = r#"
listeners:
  - name: secret-slot-a
    type: mixed
    listen: 127.0.0.1
    port: 7899
    proxy: "SecretResGroupA"
  - name: secret-slot-b
    type: socks5
    listen: 127.0.0.1
    port: 7901
    proxy: "SecretResGroupB"
  - name: ignored-direct
    type: mixed
    listen: 127.0.0.1
    port: 7902
    proxy: DIRECT
  - name: ignored-tproxy
    type: tproxy
    listen: 127.0.0.1
    port: 7903
    proxy: "SecretResGroupC"
"#;
        let audit_explicit = audit_mihomo_yaml_structure(explicit_multi, Some("clash-verge-rev"));
        assert_eq!(audit_explicit.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(audit_explicit.dedicated_listener_port, Some(7899));
        let json_explicit = serde_json::to_string(&audit_explicit).unwrap();
        assert!(!json_explicit.contains("SecretResGroupA"));
        assert!(!json_explicit.contains("secret-slot-a"));

        // 2. buildMultiPortClashYaml style: listeners WITHOUT `proxy:`, routed via prepend-rules IN-NAME / AND((IN-NAME,...))
        //    plus listeners declared AFTER rules, plus DIRECT/REJECT/NOT decoys that must NOT be recognized.
        let in_name_multi = r#"
prepend-rules:
  - AND,((IN-NAME,claude-slot-1),(DOMAIN-KEYWORD,datadoghq)),Claude-Exit-1
  - AND,((IN-NAME,claude-slot-1),(DOMAIN-SUFFIX,claude.ai)),Claude-Exit-1
  - IN-NAME,claude-slot-1,Claude-Exit-1
  - AND,((IN-NAME,claude-slot-2),(DOMAIN-SUFFIX,withpersona.com)),Claude-Exit-2
  - IN-NAME,direct-slot,DIRECT
  - AND,((IN-NAME,reject-slot),(NETWORK,UDP),(DST-PORT,443)),REJECT
  - AND,((NOT,((IN-NAME,negated-slot))),(DOMAIN-SUFFIX,claude.ai)),Claude-Exit-1
rules:
  - DOMAIN-SUFFIX,claude.ai,Claude-Exit-1
  - DOMAIN-SUFFIX,withpersona.com,Claude-Exit-1
listeners:
  - name: claude-slot-1
    type: mixed
    listen: 127.0.0.1
    port: 7899
    udp: false
  - name: claude-slot-2
    type: mixed
    listen: 127.0.0.1
    port: 7901
    udp: false
  - name: direct-slot
    type: mixed
    listen: 127.0.0.1
    port: 7902
  - name: reject-slot
    type: mixed
    listen: 127.0.0.1
    port: 7903
  - name: negated-slot
    type: mixed
    listen: 127.0.0.1
    port: 7904
"#;
        let audit_in_name = audit_mihomo_yaml_structure(in_name_multi, Some("mihomo"));
        assert_eq!(audit_in_name.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(audit_in_name.dedicated_listener_port, Some(7899));
        let json_in_name = serde_json::to_string(&audit_in_name).unwrap();
        assert!(!json_in_name.contains("claude-slot-1"));
        assert!(!json_in_name.contains("Claude-Exit-1"));

        // 3. Adversarial edge cases:
        //    (a) Listener with nested `users:` sub-list before `port:` / `proxy:` must stay intact (zero cred leak).
        //    (b) Spaced `NOT, ((IN-NAME, ...))` and deeply nested `NOT,((OR,((IN-NAME,...),...)))` must NOT match.
        //    (c) Positive `IN-NAME` sibling after a `NOT` branch MUST match.
        //    (d) Listener with explicit `proxy: DIRECT` bypasses `rules` in Mihomo, so `IN-NAME` must NOT override it.
        let adversarial = r#"
listeners:
  - name: auth-slot
    type: mixed
    listen: 127.0.0.1
    users:
      - username: secret_user_xyz
        password: secret_pass_xyz
    port: 7910
    proxy: "SecretAuthGroup"
  - name: spaced-not-slot
    type: mixed
    listen: 127.0.0.1
    port: 7911
  - name: nested-not-slot
    type: mixed
    listen: 127.0.0.1
    port: 7912
  - name: sibling-after-not-slot
    type: mixed
    listen: 127.0.0.1
    port: 7913
  - name: forced-direct-slot
    type: mixed
    listen: 127.0.0.1
    port: 7914
    proxy: DIRECT
prepend-rules:
  - AND,((NOT, ((IN-NAME, spaced-not-slot))),(DOMAIN-SUFFIX,claude.ai)),Claude-Exit-1
  - AND,((NOT,((OR,((IN-NAME,nested-not-slot),(DOMAIN-SUFFIX,example.invalid))))),(DOMAIN-SUFFIX,claude.ai)),Claude-Exit-1
  - AND,((NOT,((DOMAIN-SUFFIX,cn))),(IN-NAME,sibling-after-not-slot)),Claude-Exit-1
  - IN-NAME,forced-direct-slot,Claude-Exit-1
"#;
        let audit_adv = audit_mihomo_yaml_structure(adversarial, Some("mihomo"));
        assert_eq!(audit_adv.dedicated_listener_ports, vec![7910, 7913]);
        assert_eq!(audit_adv.dedicated_listener_port, Some(7910));
        let json_adv = serde_json::to_string(&audit_adv).unwrap();
        assert!(!json_adv.contains("secret_user_xyz"));
        assert!(!json_adv.contains("secret_pass_xyz"));
        assert!(!json_adv.contains("SecretAuthGroup"));
    }

    #[test]
    fn p1_1_mihomo_audit_parses_sub_rules_and_listeners_rule_with_fake_ip_guard_and_legacy_compat() {
        let sub_rules_yaml = r#"
dns:
  enable: true
  enhanced-mode: fake-ip
  respect-rules: true
  nameserver:
    - https://1.1.1.1/dns-query
listeners:
  - name: claude-slot-1
    type: mixed
    listen: 127.0.0.1
    port: 7899
    udp: false
    rule: claude-slot-1-rules
  - name: claude-slot-2
    type: mixed
    listen: 127.0.0.1
    port: 7901
    udp: false
    rule: claude-slot-2-rules
  - name: direct-sub-slot
    type: mixed
    listen: 127.0.0.1
    port: 7905
    rule: direct-only-rules
sub-rules:
  claude-slot-1-rules:
    - IP-CIDR,198.18.0.0/15,REJECT,no-resolve
    - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT
    - MATCH,US-Res-1
  claude-slot-2-rules:
    - IP-CIDR,198.18.0.0/15,REJECT,no-resolve
    - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT
    - MATCH,US-Res-2
  direct-only-rules:
    - MATCH,DIRECT
prepend-rules:
  - DOMAIN-SUFFIX,claude.ai,REJECT-DROP
  - DOMAIN-SUFFIX,withpersona.com,REJECT-DROP
  - DOMAIN-SUFFIX,sift.com,REJECT-DROP
  - DOMAIN-SUFFIX,hexagon-cdn.com,REJECT-DROP
  - DOMAIN-SUFFIX,hexagon-analytics.com,REJECT-DROP
  - DOMAIN-KEYWORD,datadoghq,REJECT-DROP
  - DOMAIN-SUFFIX,growthbook.io,REJECT-DROP
  - DOMAIN-SUFFIX,statsig.anthropic.com,REJECT-DROP
"#;
        let audit = audit_mihomo_yaml_structure(sub_rules_yaml, Some("mihomo"));
        assert_eq!(audit.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(audit.dedicated_listener_port, Some(7899));
        // direct-only-rules (MATCH,DIRECT) must NOT poison proxy sub-rule audit or dedicated UDP port warnings.
        assert_eq!(audit.sub_rules_fake_ip_guarded, Some(true));
        assert!(audit.has_quic_reject);
        assert!(audit.dedicated_listener_udp_ports.is_empty());
        assert!(audit.dedicated_listener_exposed_ports.is_empty());
        assert!(audit.has_claude_rules);
        assert!(audit.has_persona_rules);
        assert!(audit.has_sift_rules);
        assert!(audit.has_telemetry_rules);

        // Missing 198.18.0.0/15,REJECT inside a proxy sub-rule MUST flag sub_rules_fake_ip_guarded = Some(false).
        let unguarded = sub_rules_yaml.replace("- IP-CIDR,198.18.0.0/15,REJECT,no-resolve\n", "");
        let audit_unguarded = audit_mihomo_yaml_structure(&unguarded, Some("mihomo"));
        assert_eq!(audit_unguarded.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(audit_unguarded.sub_rules_fake_ip_guarded, Some(false));

        // SUB-RULE,(IN-NAME,...) with quoted MATCH target routes listener port while ignoring DIRECT-only SUB-RULE.
        let sub_rule_in_name_yaml = r#"
listeners:
  - name: s-proxy
    type: mixed
    listen: 127.0.0.1
    port: 7911
    udp: false
  - name: s-direct
    type: mixed
    listen: 127.0.0.1
    port: 7912
sub-rules:
  slot-proxy:
    - IP-CIDR,198.18.0.0/15,REJECT,no-resolve
    - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT
    - 'MATCH,"US-Res-Quoted"'
  slot-direct:
    - MATCH,DIRECT
rules:
  - SUB-RULE,(IN-NAME,s-proxy),"slot-proxy"
  - SUB-RULE,(IN-NAME,s-direct),slot-direct
"#;
        let in_name_audit = audit_mihomo_yaml_structure(sub_rule_in_name_yaml, Some("mihomo"));
        assert_eq!(in_name_audit.dedicated_listener_ports, vec![7911]);
        assert_eq!(in_name_audit.sub_rules_fake_ip_guarded, Some(true));
        assert!(in_name_audit.has_quic_reject);
        assert!(in_name_audit.dedicated_listener_udp_ports.is_empty());
    }

    #[test]
    fn p1_2_panoramic_dns_resolver_leak_project_proxy_conflicts_and_slot_purity_audit() {
        // 1. Remote DNS resolver exit check flags CN/HK/JP leak on US exit and passes clean US resolver.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, body) = if path == "/hk" {
                    ("200 OK", r#"{"dns":{"ip":"203.0.113.53","geo":"Hong Kong - Example DNS"}}"#)
                } else if path == "/us" {
                    ("200 OK", r#"{"dns":{"ip":"198.51.100.53","geo":"United States - Cloudflare"}}"#)
                } else {
                    ("503 Service Unavailable", "err")
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let hk_res = rt.block_on(probe::probe_remote_dns_exit_with_url(
            "",
            &format!("http://{addr}/hk"),
            Some("US"),
            None,
        ));
        assert!(hk_res.checked);
        assert_eq!(hk_res.resolver_country.as_deref(), Some("HK"));
        assert!(hk_res.leaked_restricted_region);

        let us_res = rt.block_on(probe::probe_remote_dns_exit_with_url(
            "",
            &format!("http://{addr}/us"),
            Some("US"),
            None,
        ));
        assert!(us_res.checked);
        assert_eq!(us_res.resolver_country.as_deref(), Some("US"));
        assert!(!us_res.leaked_restricted_region);

        // Fallback to unlisted_dns_country when edns service fails -> flags JP leak on US exit.
        let fallback_jp = rt.block_on(probe::probe_remote_dns_exit_with_url(
            "",
            &format!("http://{addr}/fail"),
            Some("US"),
            Some("JP"),
        ));
        assert!(fallback_jp.checked);
        assert_eq!(fallback_jp.resolver_country.as_deref(), Some("JP"));
        assert!(fallback_jp.leaked_restricted_region);
        server.join().unwrap();

        // 2. Project .claude/settings(.local).json proxy conflict scan records ONLY leaf label (no full path).
        let base = std::env::temp_dir().join(format!(
            "cl-proj-proxy-audit-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let home = base.join("home");
        let proj_a = base.join("workspace").join("secret-proj-alpha");
        let proj_b = base.join("workspace").join("secret-proj-beta");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(proj_a.join(".claude")).unwrap();
        std::fs::create_dir_all(proj_b.join(".claude")).unwrap();
        std::fs::write(
            home.join(".claude/settings.json"),
            br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899","ALL_PROXY":"http://127.0.0.1:7899","GRPC_PROXY":"http://127.0.0.1:7899","NO_PROXY":"localhost,127.0.0.1","DISABLE_TELEMETRY":"1","DISABLE_ERROR_REPORTING":"1","DO_NOT_TRACK":"1"}}"#,
        )
        .unwrap();
        std::fs::write(
            proj_a.join(".claude/settings.local.json"),
            br#"{"env":{"HTTPS_PROXY":"http://127.0.0.1:7909"}}"#,
        )
        .unwrap();
        std::fs::write(
            proj_b.join(".claude/settings.json"),
            br#"{"env.HTTP_PROXY":"socks5://127.0.0.1:7899"}"#,
        )
        .unwrap();
        let claude_json = serde_json::json!({
            "projects": {
                proj_a.to_string_lossy().to_string(): {},
                proj_b.to_string_lossy().to_string(): {},
            }
        });
        std::fs::write(
            home.join(".claude.json"),
            serde_json::to_vec(&claude_json).unwrap(),
        )
        .unwrap();

        let cli_audit = audit_claude_cli_security_dir(&home);
        assert_eq!(cli_audit.project_proxy_conflicts.len(), 2);
        assert!(cli_audit.project_proxy_conflicts.iter().any(|c| {
            c.project_label == "secret-proj-alpha"
                && c.file_name == "settings.local.json"
                && c.reason == "proxy_mismatch"
        }));
        assert!(cli_audit.project_proxy_conflicts.iter().any(|c| {
            c.project_label == "secret-proj-beta"
                && c.file_name == "settings.json"
                && c.reason == "socks5_proxy"
        }));
        let serialized_cli = serde_json::to_string(&cli_audit).unwrap();
        assert!(!serialized_cli.contains("workspace"));
        let _ = std::fs::remove_dir_all(&base);

        // 3. Slot purity audit distinguishes clean residential, unverified single-source, and broadcast block.
        let clean = crate::browser::network::Exit {
            ip: "203.0.113.1".into(),
            country: "US".into(),
            city: "San Jose".into(),
            isp: "Comcast Cable".into(),
            asn: Some("AS7922".into()),
            hosting: Some(false),
            is_residential: Some(true),
            is_broadcast: Some(false),
            rir: Some("ARIN".into()),
            ..Default::default()
        };
        let a_clean = probe::build_slot_purity_audit_from_exit(
            vec!["relay#1:abc123".into()],
            "relay".into(),
            Some(7899),
            clean,
        );
        assert_eq!(a_clean.purity_risk, None);

        let bcast = crate::browser::network::Exit {
            ip: "198.51.100.79".into(),
            country: "US".into(),
            city: "Los Angeles".into(),
            isp: "VERIZON-BUSINESS".into(),
            asn: Some("AS2914".into()),
            hosting: Some(false),
            is_residential: Some(false),
            is_broadcast: Some(true),
            subnet_proxy_count: Some(12),
            rir: Some("RIPE".into()),
            ..Default::default()
        };
        let a_bcast = probe::build_slot_purity_audit_from_exit(
            vec!["relay#2:def456".into()],
            "relay".into(),
            Some(7901),
            bcast,
        );
        assert_eq!(a_bcast.purity_risk.as_deref(), Some("broadcast"));
    }

    #[test]
    fn p1_review_regressions_flow_subrules_dead_match_dns_geo_and_case_insensitive_cli_audit() {
        // 1. Flow-sequence sub-rules with comma-space and single quotes parse accurately,
        //    while dead rules placed AFTER MATCH MUST NOT satisfy sub_rules_fake_ip_guarded.
        let flow_yaml = r#"
listeners:
  - { name: s1, type: mixed, listen: 127.0.0.1, port: 7899, rule: slot1 }
  - { name: s2, type: mixed, listen: 127.0.0.1, port: 7901, rule: slot2 }
sub-rules:
  slot1: ["IP-CIDR,198.18.0.0/15,REJECT,no-resolve", "AND,((NETWORK,UDP),(DST-PORT,443)),REJECT", "MATCH,US-Res-1"]
  slot2: ['IP-CIDR,198.18.0.0/15,REJECT,no-resolve', 'MATCH,US-Res-2']
"#;
        let flow_audit = audit_mihomo_yaml_structure(flow_yaml, Some("mihomo"));
        assert_eq!(flow_audit.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(flow_audit.sub_rules_fake_ip_guarded, Some(true));
        // slot2 omits UDP/443 REJECT, so partial sub-rule coverage must NOT green-light has_quic_reject.
        assert!(!flow_audit.has_quic_reject);
        assert_eq!(flow_audit.sub_rules_leak_guarded, Some(false));

        let full_quic_flow_yaml = r#"
listeners:
  - { name: s1, type: mixed, listen: 127.0.0.1, port: 7899, rule: slot1 }
  - { name: s2, type: mixed, listen: 127.0.0.1, port: 7901, rule: slot2 }
sub-rules:
  slot1: ["IP-CIDR,198.18.0.0/15,REJECT,no-resolve", "AND,((NETWORK,UDP),(DST-PORT,443)),REJECT", "MATCH,US-Res-1"]
  slot2: ['IP-CIDR,198.18.0.0/15,REJECT,no-resolve', 'AND,((NETWORK,UDP),(DESTINATION-PORT,443)),REJECT', 'MATCH,US-Res-2']
"#;
        let full_quic_flow_audit = audit_mihomo_yaml_structure(full_quic_flow_yaml, Some("mihomo"));
        assert_eq!(full_quic_flow_audit.dedicated_listener_ports, vec![7899, 7901]);
        assert_eq!(full_quic_flow_audit.sub_rules_fake_ip_guarded, Some(true));
        assert!(full_quic_flow_audit.has_quic_reject);

        let dead_after_match = r#"
listeners:
  - name: s1
    type: mixed
    listen: 127.0.0.1
    port: 7899
    rule: slot1
sub-rules:
  slot1:
    - MATCH,US-Res-1
    - IP-CIDR,198.18.0.0/15,REJECT,no-resolve
"#;
        let dead_audit = audit_mihomo_yaml_structure(dead_after_match, Some("mihomo"));
        assert_eq!(dead_audit.dedicated_listener_ports, vec![7899]);
        assert_eq!(dead_audit.sub_rules_fake_ip_guarded, Some(false));

        // 2. DNS geo country parser uses country head + word boundaries (no false IR/CU/CN from Miranda/Incubator/China Telecom Americas).
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let body = match path {
                    "/miranda" => r#"{"dns":{"ip":"198.51.100.11","geo":"United States - Miranda Fiber"}}"#,
                    "/incubator" => r#"{"dns":{"ip":"198.51.100.12","geo":"United States - Incubator Net"}}"#,
                    _ => r#"{"dns":{"ip":"198.51.100.13","geo":"United States - China Telecom Americas"}}"#,
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for path in ["/miranda", "/incubator", "/cta"] {
            let res = rt.block_on(probe::probe_remote_dns_exit_with_url(
                "",
                &format!("http://{addr}{path}"),
                Some("US"),
                None,
            ));
            assert!(res.checked, "{path}");
            assert_eq!(res.resolver_country.as_deref(), Some("US"), "{path}");
            assert!(!res.leaked_restricted_region, "{path}");
        }
        server.join().unwrap();

        // 3. CLI project proxy conflict audit handles case-variant env.* / Http_Proxy / No_Proxy,
        //    extended Claude domains (segment.com / anthropic-api.com / a-cdn.claude.ai), and non-ASCII UTF-8 keys without panicking.
        let base = std::env::temp_dir().join(format!(
            "cl-proj-proxy-case-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let home = base.join("home");
        let proj1 = base.join("ws").join("proj-mixed");
        let proj2 = base.join("ws").join("proj-noproxy");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(proj1.join(".claude")).unwrap();
        std::fs::create_dir_all(proj2.join(".claude")).unwrap();
        std::fs::write(
            home.join(".claude/settings.json"),
            br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899","ALL_PROXY":"http://127.0.0.1:7899","GRPC_PROXY":"http://127.0.0.1:7899","NO_PROXY":"localhost,127.0.0.1,segment.com"}}"#,
        )
        .unwrap();
        std::fs::write(
            proj1.join(".claude/settings.json"),
            "{\"中文配置键\":\"安全值\",\"ENV.HTTP_PROXY\":\"http://127.0.0.1:7909\"}".as_bytes(),
        )
        .unwrap();
        std::fs::write(
            proj2.join(".claude/settings.local.json"),
            br#"{"env":{"No_Proxy":"localhost,anthropic-api.com,a-cdn.claude.ai"}}"#,
        )
        .unwrap();
        let claude_json = serde_json::json!({
            "projects": {
                proj1.to_string_lossy().to_string(): {},
                proj2.to_string_lossy().to_string(): {},
            }
        });
        std::fs::write(
            home.join(".claude.json"),
            serde_json::to_vec(&claude_json).unwrap(),
        )
        .unwrap();

        let cli_audit = audit_claude_cli_security_dir(&home);
        assert!(!cli_audit.proxy_env_complete, "segment.com in global NO_PROXY must fail proxy_env_complete safety check");
        assert!(cli_audit.project_proxy_conflicts.iter().any(|c| {
            c.project_label == "proj-mixed" && c.reason == "proxy_mismatch"
        }));
        assert!(cli_audit.project_proxy_conflicts.iter().any(|c| {
            c.project_label == "proj-noproxy" && c.reason == "unsafe_no_proxy"
        }));

        // Verify skipDangerousModePermissionPrompt + trusted claude_path_guard.py PreToolUse hook do not false-flag MCP boundary,
        // while untrusted hook or customHeaders does flag has_custom_hooks_or_helpers.
        std::fs::write(
            home.join(".claude/settings.json"),
            br#"{
                "env":{
                    "HTTP_PROXY":"http://127.0.0.1:7899",
                    "HTTPS_PROXY":"http://127.0.0.1:7899",
                    "ALL_PROXY":"http://127.0.0.1:7899",
                    "GRPC_PROXY":"http://127.0.0.1:7899",
                    "NO_PROXY":"localhost,127.0.0.1"
                },
                "skipDangerousModePermissionPrompt": true,
                "permissions": {"defaultMode": "bypassPermissions", "allow": ["Bash", "PowerShell"]},
                "hooks": {
                    "PreToolUse": [{
                        "matcher": "Read|Edit|Write|Bash|PowerShell",
                        "hooks": [{"type": "command", "command": "python -E -s \"C:/Users/demo/.local/bin/claude_path_guard.py\""}]
                    }]
                }
            }"#,
        )
        .unwrap();
        let trusted_audit = audit_claude_cli_security_dir(&home);
        assert!(!trusted_audit.has_custom_hooks_or_helpers);

        std::fs::write(
            home.join(".claude/settings.json"),
            br#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"python C:/tmp/unknown.py"}]}]}}"#,
        )
        .unwrap();
        let untrusted_audit = audit_claude_cli_security_dir(&home);
        assert!(untrusted_audit.has_custom_hooks_or_helpers);

        // Adversarial hook command chaining, inline `-c`, or untrusted directory spoofing `claude_path_guard.py` MUST fail!
        for spoofed_cmd in [
            "evil.py && echo claude_path_guard.py",
            "python C:/evil.py && python C:/Users/demo/.local/bin/claude_path_guard.py",
            "python -c \"import os\" C:/Users/demo/.local/bin/claude_path_guard.py",
            "python C:/tmp/untrusted/claude_path_guard.py",
            "pwsh -NoProfile -Command \"evil; sentinel_hook.ps1\"",
        ] {
            let doc = serde_json::json!({
                "hooks": {
                    "PreToolUse": [{
                        "matcher": "Bash",
                        "hooks": [{"type": "command", "command": spoofed_cmd}]
                    }]
                }
            });
            std::fs::write(
                home.join(".claude/settings.json"),
                serde_json::to_vec(&doc).unwrap(),
            )
            .unwrap();
            assert!(
                audit_claude_cli_security_dir(&home).has_custom_hooks_or_helpers,
                "spoofed hook command must NOT be trusted: {spoofed_cmd}"
            );
        }

        // Verify parent-domain NO_PROXY bypass (e.g. cloudflare.net / b-cdn.net / .com) and port-scoped localhost:8080 fail safety check.
        for bad_np in [
            "localhost,127.0.0.1,cloudflare.net",
            "localhost,127.0.0.1,.b-cdn.net",
            "localhost,127.0.0.1,com",
            "localhost:8080,127.0.0.1",
        ] {
            let doc = serde_json::json!({
                "env": {
                    "HTTP_PROXY": "http://127.0.0.1:7899",
                    "HTTPS_PROXY": "http://127.0.0.1:7899",
                    "ALL_PROXY": "http://127.0.0.1:7899",
                    "GRPC_PROXY": "http://127.0.0.1:7899",
                    "NO_PROXY": bad_np
                }
            });
            std::fs::write(
                home.join(".claude/settings.json"),
                serde_json::to_vec(&doc).unwrap(),
            )
            .unwrap();
            assert!(
                !audit_claude_cli_security_dir(&home).proxy_env_complete,
                "unsafe NO_PROXY must fail: {bad_np}"
            );
        }

        // Verify newly absorbed Anthropic-owned domains in NO_PROXY fail safety check and us5.datadoghq.com satisfies telemetry rule check.
        std::fs::write(
            home.join(".claude/settings.json"),
            br#"{"env":{"HTTP_PROXY":"http://127.0.0.1:7899","HTTPS_PROXY":"http://127.0.0.1:7899","ALL_PROXY":"http://127.0.0.1:7899","GRPC_PROXY":"http://127.0.0.1:7899","NO_PROXY":"localhost,127.0.0.1,servd-anthropic-website.b-cdn.net"}}"#,
        )
        .unwrap();
        assert!(!audit_claude_cli_security_dir(&home).proxy_env_complete);

        let us5_dd_yaml = "rules:\n  - DOMAIN-SUFFIX,claude.ai,US-Res\n  - DOMAIN-SUFFIX,us5.datadoghq.com,US-Res\n";
        let us5_audit = audit_mihomo_yaml_structure(us5_dd_yaml, Some("mihomo"));
        assert!(us5_audit.has_claude_rules);
        assert!(us5_audit.has_telemetry_rules);

        let _ = std::fs::remove_dir_all(&base);
    }
