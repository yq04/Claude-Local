// [INPUT]: 网页实测回传的 `Report` 结构、宿主 `Machine`、槽位 `Config`、机器出口 `Exit` 与引擎版本字符串。
// [OUTPUT]: 浏览器实测报告字段边界白名单验证（`Report::valid`）、平台/版本一致性核对与三态核验投影（`checks`）。
// [POS]: `browser/network` 子模块：无 I/O 纯函数验证投影层。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
use super::{
    exit_purity_risk_reason, is_confirmed_residential_exit, is_hosting_exit, Exit,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Report {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    pub language: String,
    pub languages: Vec<String>,
    pub timezone: String,
    pub platform: String,
    pub cores: u32,
    pub user_agent: String,
    pub platform_version: String,
    pub browser_version: String,
    pub geolocation: String,
    pub exit: Option<Exit>,
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webrtc_elapsed_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webdriver: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webgl_renderer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_fingerprint_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_fingerprint_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_hints_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_hints_detail: Option<String>,
}

impl Report {
    pub fn valid(&self) -> bool {
        self.language.len() < 80
            && self.languages.len() < 20
            && self.languages.iter().all(|x| x.len() < 80)
            && self.timezone.len() < 100
            && self.platform.len() < 60
            && self.user_agent.len() < 2048
            && self.platform_version.len() < 60
            && self.browser_version.len() < 60
            && self.geolocation.len() < 30
            && self.error.len() < 1000
            && self.cores > 0
            && self.cores <= 1024
            && self
                .webrtc_reason
                .as_deref()
                .map(|reason| {
                    matches!(
                        reason,
                        "complete"
                            | "non_local_candidate"
                            | "constructor_error"
                            | "setup_error"
                            | "offer_error"
                            | "description_error"
                            | "negotiation_timeout"
                            | "gathering_timeout"
                    )
                })
                .unwrap_or(true)
            && self
                .webrtc_elapsed_ms
                .map(|elapsed| elapsed <= 120_000)
                .unwrap_or(true)
            && self
                .webrtc_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .webgl_renderer
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .tz_offset_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .media_fingerprint_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .client_hints_detail
                .as_ref()
                .map(|x| x.len() < 300)
                .unwrap_or(true)
            && self
                .exit
                .as_ref()
                .map(|x| {
                    x.ip.parse::<std::net::IpAddr>().is_ok()
                        && [&x.country, &x.city, &x.timezone, &x.isp]
                            .iter()
                            .all(|x| x.len() < 300)
                        && x.asn.as_ref().map(|a| a.len() < 80).unwrap_or(true)
                        && x.hosting_source
                            .as_deref()
                            .map(|source| {
                                matches!(
                                    source,
                                    "ipquery" | "ippure" | "ripe" | "proxycheck" | "multi_source"
                                ) && (x.hosting.is_some()
                                    || x.is_residential.is_some()
                                    || x.is_broadcast.is_some()
                                    || x.subnet_proxy_count.is_some()
                                    || x.rir.is_some())
                            })
                            .unwrap_or(true)
                        && x.rir
                            .as_deref()
                            .map(|r| {
                                matches!(
                                    r,
                                    "ARIN" | "RIPE" | "RIPENCC" | "APNIC" | "LACNIC" | "AFRINIC"
                                )
                            })
                            .unwrap_or(true)
                        && x.subnet_proxy_count
                            .map(|count| count <= 65_535)
                            .unwrap_or(true)
                        && x.fraud_score.map(|score| score <= 100).unwrap_or(true)
                        && x.hosting_error
                            .as_deref()
                            .map(|error| {
                                x.hosting.is_none()
                                    && matches!(
                                        error,
                                        "rate_limited"
                                            | "timeout"
                                            | "http_error"
                                            | "network_error"
                                            | "invalid_response"
                                            | "ip_mismatch"
                                            | "response_too_large"
                                    )
                            })
                            .unwrap_or(true)
                })
                .unwrap_or(true)
    }
}

fn same_chromium_branch_version(reported: &str, engine_version: &str) -> bool {
    let parse_four = |s: &str| -> Option<(u32, u32, u32, u32)> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.len() != 4 {
            return None;
        }
        Some((
            parts[0].parse().ok()?,
            parts[1].parse().ok()?,
            parts[2].parse().ok()?,
            parts[3].parse().ok()?,
        ))
    };
    match (parse_four(reported), parse_four(engine_version)) {
        (Some((ma, mi, ba, _)), Some((mb, mib, bb, _))) => ma == mb && mi == mib && ba == bb,
        _ => false,
    }
}

pub(crate) fn browser_version_matches_engine(reported: &str, engine_version: &str) -> bool {
    let rep = reported.trim();
    let eng = engine_version.trim();
    !rep.is_empty() && !eng.is_empty() && (rep == eng || same_chromium_branch_version(rep, eng))
}

pub(crate) fn platform_version_matches_machine(
    machine: &super::super::config::Machine,
    reported_platform_version: &str,
) -> bool {
    if machine.platform == "linux" {
        return true;
    }
    if reported_platform_version == machine.version {
        return true;
    }
    if machine.platform.eq_ignore_ascii_case("windows") {
        if let Some(expected_ua_ver) =
            super::super::config::windows_ua_platform_version(&machine.version)
        {
            return reported_platform_version.trim() == expected_ua_ver;
        }
    }
    false
}

#[derive(Serialize)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: &'static str,
    pub detail: String,
}

pub fn checks(
    machine: &super::super::config::Machine,
    config: &super::super::config::Config,
    report: Option<&Report>,
    host: Option<&Exit>,
    version: &str,
) -> Vec<Check> {
    let check = |id, title, ok: Option<bool>, detail: String| Check {
        id,
        title,
        status: match ok {
            Some(true) => "ok",
            Some(false) => "mismatch",
            None => "pending",
        },
        detail,
    };
    let target = config.region(machine);
    vec![
        check(
            "exit.target-country",
            "目标地区网络出口",
            target
                .zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(r, x)| x.country == r.country),
            report
                .and_then(|r| r.exit.as_ref())
                .map(|x| {
                    format!(
                        "目标：{}；实际：{} · {} · {} · {}",
                        target.map(|r| r.label).unwrap_or("自定义组合，未确定国家"),
                        x.country,
                        x.ip,
                        x.city,
                        x.isp
                    )
                })
                .unwrap_or("需要打开浏览器实测出口。".into()),
        ),
        check(
            "exit.machine-match",
            "浏览器与机器出口",
            host.zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(a, b)| a.ip == b.ip),
            host.map(|x| format!("上次检测的机器出口：{}", x.ip))
                .unwrap_or("点击检测机器出口；配置代理不等于已核验。".into()),
        ),
        check(
            "environment.timezone",
            "时区一致",
            report
                .zip(report.and_then(|r| r.exit.as_ref()))
                .map(|(r, e)| {
                    r.timezone == config.timezone(machine)
                        && r.timezone == machine.timezone
                        && r.timezone == e.timezone
                }),
            format!(
                "本机：{}；浏览器：{}；出口：{}",
                machine.timezone,
                report.map(|x| x.timezone.as_str()).unwrap_or("待测"),
                report
                    .and_then(|x| x.exit.as_ref())
                    .map(|x| x.timezone.as_str())
                    .unwrap_or("待测")
            ),
        ),
        check(
            "environment.language-region",
            "目标语言与系统区域",
            target.zip(report).and_then(|(target, r)| {
                let language = config.language(machine);
                let first = machine.languages.first()?;
                if machine.locale_country.is_empty() || first.is_empty() || r.language.is_empty() {
                    return None;
                }
                Some(
                    r.language == language
                        && (first == &language
                            || first.starts_with(&format!("{language}-"))
                            || (config.follow_machine && first == "en" && language == "en-US"))
                        && machine.locale_country == target.country,
                )
            }),
            format!(
                "机器：{} / {}；浏览器：{}",
                machine.languages.join(" → "),
                machine.locale,
                report.map(|x| x.language.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "device.platform-cpu",
            "真实设备与 CPU",
            report.map(|r| {
                let platform = r.platform.to_lowercase();
                (match machine.platform.as_str() {
                    "windows" => platform == "win32",
                    "linux" => platform.contains("linux"),
                    _ => platform.contains("mac"),
                }) && r.cores == machine.cores
                    && platform_version_matches_machine(machine, &r.platform_version)
            }),
            format!(
                "本机：{} {} · {} 核；网页上报：{} · {} 核",
                match machine.platform.as_str() {
                    "windows" => "Windows",
                    "macos" => "macOS",
                    "linux" => "Linux",
                    other => other,
                },
                super::super::config::ua_platform_version_for_machine(machine),
                machine.cores,
                report
                    .map(|x| x.platform_version.as_str())
                    .unwrap_or("待测"),
                report.map(|x| x.cores.to_string()).unwrap_or("待测".into())
            ),
        ),
        check(
            "browser.version",
            "浏览器版本",
            report.map(|r| browser_version_matches_engine(&r.browser_version, version)),
            format!(
                "引擎：{version}；实测：{}",
                report.map(|x| x.browser_version.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "privacy.geolocation",
            "地理位置关闭",
            report.and_then(|r| {
                if r.geolocation != "denied" {
                    Some(false)
                } else {
                    machine.location_enabled.map(|enabled| !enabled)
                }
            }),
            format!(
                "机器定位：{}；网页权限：{}",
                match machine.location_enabled {
                    Some(true) => "开启",
                    Some(false) => "关闭",
                    None => "尚未核验",
                },
                report.map(|x| x.geolocation.as_str()).unwrap_or("待测")
            ),
        ),
        check(
            "probe.graphics-webdriver",
            "真实图形与字体",
            report
                .filter(|r| r.schema_version == Some(1))
                .and_then(|r| r.graphics_ok.map(|g| g && r.webdriver != Some(true))),
            if let Some(renderer) = report
                .and_then(|r| r.webgl_renderer.as_deref())
                .filter(|s| !s.is_empty())
            {
                format!(
                    "硬件渲染：{renderer}；webdriver：{}",
                    if report.and_then(|r| r.webdriver) == Some(true) {
                        "暴露"
                    } else {
                        "已隐藏"
                    }
                )
            } else if config.native_graphics {
                "已配置使用真实字体、GPU、音频、Canvas 与布局；读数尚未独立核验。".into()
            } else {
                "Canvas 与布局矩形使用稳定种子；不作为机器完全一致。".into()
            },
        ),
        check(
            "probe.webrtc-local-candidates",
            "WebRTC 本地候选观察",
            report
                .filter(|r| r.schema_version == Some(1))
                .and_then(|r| r.webrtc_ok),
            if let Some(detail) = report
                .and_then(|r| r.webrtc_detail.as_deref())
                .filter(|s| !s.is_empty())
            {
                if detail.starts_with("无 STUN") {
                    detail.to_string()
                } else {
                    format!("无 STUN 的短时本地候选观察；不覆盖 DNS 或公网 STUN：{detail}")
                }
            } else {
                "尚无完整的本地候选观察；此项不测 DNS 或公网 STUN。".into()
            },
        ),
        check(
            "exit.provider-probes",
            "防封特征与出口纯净度",
            report.and_then(|r| {
                let exit = r.exit.as_ref()?;
                let isp_ok = if is_hosting_exit(exit) {
                    Some(false)
                } else if is_confirmed_residential_exit(exit) {
                    Some(true)
                } else {
                    None
                };
                let probes_ok = if r.schema_version != Some(1) {
                    None
                } else if [r.tz_offset_ok, r.media_fingerprint_ok, r.client_hints_ok]
                    .contains(&Some(false))
                {
                    Some(false)
                } else if r.tz_offset_ok == Some(true)
                    && r.media_fingerprint_ok == Some(true)
                    && r.client_hints_ok == Some(true)
                {
                    Some(true)
                } else {
                    None
                };
                match (isp_ok, probes_ok) {
                    (Some(false), _) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                }
            }),
            if let Some(r) = report {
                if let Some(exit) = r.exit.as_ref() {
                    let isp_tag = match exit_purity_risk_reason(exit) {
                        Some("broadcast") => "广播/租赁 IP（高风控）".to_string(),
                        Some("non_residential") => "非住宅/商业 IP（高风控）".to_string(),
                        Some("dirty_subnet") => format!(
                            "同网段共享代理（{} 台，高风控）",
                            exit.subnet_proxy_count.unwrap_or(1)
                        ),
                        Some("rir_geo_mismatch") => format!(
                            "RIR（{}）与地区（{}）冲突（高风控）",
                            exit.rir.as_deref().unwrap_or("?"),
                            exit.country
                        ),
                        Some(_) => "IDC 机房 / 骨干中转（高风控）".to_string(),
                        None if is_confirmed_residential_exit(exit) => "住宅宽带 ISP".to_string(),
                        None if exit.hosting == Some(false) => {
                            "单源未标机房，未获多源住宅确认（建议复核）".to_string()
                        }
                        None => "运营商未知".to_string(),
                    };
                    let probes_tag = if r.tz_offset_ok == Some(false)
                        || r.media_fingerprint_ok == Some(false)
                        || r.client_hints_ok == Some(false)
                    {
                        "部分防封探针异常"
                    } else if r.tz_offset_ok == Some(true)
                        && r.media_fingerprint_ok == Some(true)
                        && r.client_hints_ok == Some(true)
                    {
                        "时区偏移 / Canvas / 音频 / UA-CH 已核验正常"
                    } else {
                        "时区偏移 / Canvas / UA-CH 待核验或正常"
                    };
                    format!("出口属性：{isp_tag}；探针：{probes_tag}")
                } else {
                    "等待出口与防封探针实测结果。".into()
                }
            } else {
                "内建 ISP 纯净度、时区偏移、Canvas/音频与 UA-CH 深度核验；打开浏览器实测。".into()
            },
        ),
    ]
}
