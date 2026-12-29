// [INPUT]: 无 I/O 的运行槽位路由快照、本地 TUN 状态、出口国家探针结果与进程终止回报事件。
// [OUTPUT]: 显式有限状态机 `GuardState` / `FatalReason` / `GuardEvent` / `GuardEffect` 及纯函数 `step(&mut GuardState, GuardEvent) -> Vec<GuardEffect>`，彻底去除 `v0.4.18` 已废弃的非家宽/广播/机房/ASN 强熔断僵尸路径。
// [POS]: `browser` 断路器纯状态转移核心；不执行任何网络、文件或进程 I/O，支持确定性矩阵与随机交错属性测试。
// [PROTOCOL]: 变更时更新此头部，然后检查 browser/CLAUDE.md
use std::collections::{BTreeMap, BTreeSet};

/// 仅保留两类致命泄露熔断原因：TUN 掉线直连与受限国家/跨国漂移。
/// 纯净度、家宽/机房、广播段与 ASN 变更永不触发强熔断。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FatalReason {
    TunDropped {
        expected_country: Option<String>,
    },
    RestrictedCountry {
        expected_country: Option<String>,
        observed: String,
    },
    CrossCountry {
        expected: String,
        observed: String,
    },
}

impl FatalReason {
    pub fn reason_code(&self) -> &'static str {
        match self {
            Self::TunDropped { .. } => "tun_dropped",
            Self::RestrictedCountry { .. } | Self::CrossCountry { .. } => "country_drift",
        }
    }

    pub fn expected_country(&self) -> Option<String> {
        match self {
            Self::TunDropped { expected_country } => expected_country.clone(),
            Self::RestrictedCountry {
                expected_country, ..
            } => Some(expected_country.clone().unwrap_or_else(|| "US".into())),
            Self::CrossCountry { expected, .. } => Some(expected.clone()),
        }
    }

    pub fn observed_country(&self) -> Option<String> {
        match self {
            Self::TunDropped { .. } => None,
            Self::RestrictedCountry { observed, .. } | Self::CrossCountry { observed, .. } => {
                Some(observed.clone())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub struct FsmAlert {
    pub revision: u64,
    pub reason: FatalReason,
    pub origin_slot: Option<String>,
    pub closed_slots: Vec<String>,
    pub failed_slots: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotRouteSpec {
    pub slot: String,
    pub effective_proxy: String,
    pub explicit_proxy: bool,
    pub expected_country: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlotTrack {
    pub tick_count: u64,
    pub last_route: Option<(bool, bool, String)>,
    pub tun_baseline_active: bool,
    pub tun_drop_streak: u32,
    pub drift_streak: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum GuardState {
    Disabled,
    #[default]
    Idle,
    Monitoring {
        slots: BTreeMap<String, SlotTrack>,
    },
    Tripping {
        alert: FsmAlert,
        pending_slots: BTreeSet<String>,
    },
    Tripped {
        alert: FsmAlert,
        residual_slots: BTreeSet<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum GuardEvent {
    SetEnabled(bool),
    Tick {
        routes: Vec<SlotRouteSpec>,
        tun_active: bool,
        secondary_dns: bool,
    },
    TunRecheck {
        routes: Vec<SlotRouteSpec>,
        recheck_slots: Vec<String>,
        tun_active: bool,
    },
    StartupTunVerifyFailed {
        slot: String,
        expected_country: Option<String>,
    },
    ExitProbe {
        slot: String,
        expected_country: Option<String>,
        observed_country: Result<String, String>,
        is_recheck: bool,
    },
    TripCompleted {
        revision: u64,
        closed_slots: Vec<String>,
        failed_slots: Vec<String>,
    },
    RekillAttempted {
        revision: u64,
        slot: String,
        closed: bool,
    },
    PruneRunningSlots {
        running_slots: BTreeSet<String>,
    },
    HealthyLaunch {
        slot: String,
        target_explicit_proxy: bool,
        origin_slot_deleted: bool,
        tun_active: bool,
        observed_country: Option<String>,
        expected_country: Option<String>,
    },
    DismissVerified {
        revision: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum GuardEffect {
    SchedulePollSecs(u64),
    RekillSlots {
        revision: u64,
        slots: Vec<String>,
    },
    RecheckTunAfterDelay {
        slots: Vec<String>,
    },
    ProbeExitSlots {
        probe_slots: Vec<String>,
        startup_tun_verify_slots: Vec<String>,
    },
    RecheckExitAfterDelay {
        slot: String,
        observed_country: String,
    },
    TripManagedBrowsers {
        alert: FsmAlert,
    },
    PublishCleared,
    RejectLaunch {
        reason: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExitEval {
    Healthy,
    IgnoredTransientError,
    RecheckAfterDelay { observed_country: String },
    Fatal(FatalReason),
}

/// 纯函数出口国家判定：受限区首轮立判致命，跨国漂移连续两次确认后判致命，瞬态错误永不累增漂移计数。
pub fn evaluate_country_probe(
    streak: &mut u32,
    expected_country: Option<&str>,
    observed_result: Result<&str, &str>,
    is_recheck: bool,
) -> ExitEval {
    let expected_clean = expected_country
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    match observed_result {
        Err(_) => {
            if is_recheck {
                *streak = 0;
            }
            ExitEval::IgnoredTransientError
        }
        Ok(observed_raw) => {
            let obs = observed_raw.trim().to_ascii_uppercase();
            if crate::regions::is_unsupported_exit_country(&obs) {
                *streak = 2;
                return ExitEval::Fatal(FatalReason::RestrictedCountry {
                    expected_country: expected_clean,
                    observed: obs,
                });
            }
            let Some(exp) = expected_clean else {
                *streak = 0;
                return ExitEval::Healthy;
            };
            if !obs.is_empty() && obs != exp {
                *streak = streak.saturating_add(1);
                if *streak >= 2 {
                    ExitEval::Fatal(FatalReason::CrossCountry {
                        expected: exp,
                        observed: obs,
                    })
                } else {
                    ExitEval::RecheckAfterDelay {
                        observed_country: obs,
                    }
                }
            } else {
                *streak = 0;
                ExitEval::Healthy
            }
        }
    }
}

/// 纯函数重启/解警健康判定（不变量 1：显式代理不要求 TUN 恢复，删除触发槽位不连坐，零纯净度阻断）。
pub fn evaluate_recovery_exit(
    has_residual_slots: bool,
    target_explicit_proxy: bool,
    tun_active: bool,
    observed_country: Option<&str>,
    expected_country: Option<&str>,
) -> Result<(), &'static str> {
    if has_residual_slots {
        return Err("residual_failed_slots");
    }
    if !target_explicit_proxy && !tun_active {
        return Err("tun_inactive");
    }
    let Some(obs_raw) = observed_country.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err("probe_missing");
    };
    if crate::regions::is_unsupported_exit_country(obs_raw) {
        return Err("unsupported_country");
    }
    if let Some(exp) = expected_country.map(str::trim).filter(|s| !s.is_empty()) {
        if !obs_raw.eq_ignore_ascii_case(exp) {
            return Err("country_mismatch");
        }
    }
    Ok(())
}

fn next_revision(prev: Option<u64>) -> u64 {
    prev.unwrap_or(0).saturating_add(1)
}

fn begin_trip(
    state: &mut GuardState,
    prev_rev: Option<u64>,
    reason: FatalReason,
    origin_slot: Option<String>,
    pending_slots: BTreeSet<String>,
) -> Vec<GuardEffect> {
    let alert = FsmAlert {
        revision: next_revision(prev_rev),
        reason,
        origin_slot,
        closed_slots: Vec::new(),
        failed_slots: Vec::new(),
    };
    *state = GuardState::Tripping {
        alert: alert.clone(),
        pending_slots,
    };
    vec![GuardEffect::TripManagedBrowsers { alert }]
}

/// 无 I/O 纯函数状态转移：`step(&mut GuardState, GuardEvent) -> Vec<GuardEffect>`。
pub fn step(state: &mut GuardState, event: GuardEvent) -> Vec<GuardEffect> {
    match event {
        GuardEvent::SetEnabled(false) => {
            *state = GuardState::Disabled;
            vec![
                GuardEffect::PublishCleared,
                GuardEffect::SchedulePollSecs(60),
            ]
        }
        GuardEvent::SetEnabled(true) => {
            if matches!(state, GuardState::Disabled) {
                *state = GuardState::Idle;
            }
            vec![GuardEffect::SchedulePollSecs(15)]
        }
        GuardEvent::Tick {
            routes,
            tun_active,
            secondary_dns,
        } => {
            if matches!(state, GuardState::Disabled) {
                return vec![GuardEffect::SchedulePollSecs(60)];
            }
            if matches!(state, GuardState::Tripping { .. }) {
                return vec![GuardEffect::SchedulePollSecs(3)];
            }
            // 不变量 3：residual_slots 非空时优先 3s 重杀，绝不被常规探测阻塞。
            if let GuardState::Tripped {
                alert,
                residual_slots,
            } = state
            {
                let active: BTreeSet<&str> = routes.iter().map(|r| r.slot.as_str()).collect();
                let mut exited = Vec::new();
                for s in residual_slots.iter() {
                    if !active.contains(s.as_str()) {
                        exited.push(s.clone());
                    }
                }
                for s in exited {
                    residual_slots.remove(&s);
                    alert.failed_slots.retain(|x| x != &s);
                    if !alert.closed_slots.contains(&s) {
                        alert.closed_slots.push(s);
                    }
                }
                if !residual_slots.is_empty() {
                    return vec![
                        GuardEffect::RekillSlots {
                            revision: alert.revision,
                            slots: residual_slots.iter().cloned().collect(),
                        },
                        GuardEffect::SchedulePollSecs(3),
                    ];
                }
                if routes.is_empty() {
                    return vec![GuardEffect::SchedulePollSecs(60)];
                }
                // Tripped 且无残留但仍有运行槽位（例如显式代理槽位已恢复重启）→ 允许按常规监控检查，但保持告警直到解警或健康重开。
                return vec![GuardEffect::SchedulePollSecs(15)];
            }

            if routes.is_empty() {
                *state = GuardState::Idle;
                return vec![GuardEffect::SchedulePollSecs(60)];
            }

            let mut slots = match std::mem::replace(state, GuardState::Idle) {
                GuardState::Monitoring { slots } => slots,
                _ => BTreeMap::new(),
            };
            let active_set: BTreeSet<&str> = routes.iter().map(|r| r.slot.as_str()).collect();
            slots.retain(|k, _| active_set.contains(k.as_str()));

            let mut recheck_tun_slots = Vec::new();
            let mut startup_tun_verify_slots = Vec::new();
            let mut probe_exit_slots = Vec::new();
            let mut trigger_tun: Option<(Option<String>, String)> = None;

            for route in &routes {
                let st = slots.entry(route.slot.clone()).or_default();
                st.tick_count = st.tick_count.saturating_add(1);
                let proxy = route.effective_proxy.trim().to_string();
                let current_route = (tun_active, secondary_dns, proxy);
                let route_changed = st
                    .last_route
                    .as_ref()
                    .is_some_and(|prev| prev != &current_route);
                st.last_route = Some(current_route);

                let mut force_exit_probe = false;
                if route.explicit_proxy {
                    st.tun_baseline_active = false;
                    st.tun_drop_streak = 0;
                } else if tun_active {
                    st.tun_baseline_active = true;
                    st.tun_drop_streak = 0;
                } else if st.tun_baseline_active {
                    st.tun_drop_streak = st.tun_drop_streak.saturating_add(1);
                    if st.tun_drop_streak >= 2 && trigger_tun.is_none() {
                        trigger_tun = Some((route.expected_country.clone(), route.slot.clone()));
                    } else {
                        recheck_tun_slots.push(route.slot.clone());
                    }
                } else if st.tick_count == 1 || st.tick_count.is_multiple_of(2) {
                    // 不变量 2：TUN 初始 !tun_active 在首轮及每 2 tick 持续核验，绝不退化 120s 盲窗。
                    startup_tun_verify_slots.push(route.slot.clone());
                    force_exit_probe = true;
                }

                let exit_probe_mod = if route.explicit_proxy { 2 } else { 8 };
                if force_exit_probe
                    || st.tick_count == 1
                    || st.tick_count.is_multiple_of(exit_probe_mod)
                    || route_changed
                {
                    probe_exit_slots.push(route.slot.clone());
                }
            }

            if let Some((expected_country, origin_slot)) = trigger_tun {
                let pending: BTreeSet<String> = routes.into_iter().map(|r| r.slot).collect();
                return begin_trip(
                    state,
                    None,
                    FatalReason::TunDropped { expected_country },
                    Some(origin_slot),
                    pending,
                );
            }

            *state = GuardState::Monitoring { slots };
            let mut effects = Vec::new();
            if !recheck_tun_slots.is_empty() {
                effects.push(GuardEffect::RecheckTunAfterDelay {
                    slots: recheck_tun_slots,
                });
            }
            if !probe_exit_slots.is_empty() {
                effects.push(GuardEffect::ProbeExitSlots {
                    probe_slots: probe_exit_slots,
                    startup_tun_verify_slots,
                });
            }
            effects.push(GuardEffect::SchedulePollSecs(15));
            effects
        }
        GuardEvent::TunRecheck {
            routes,
            recheck_slots,
            tun_active,
        } => {
            let GuardState::Monitoring { slots } = state else {
                return Vec::new();
            };
            if routes.is_empty() {
                *state = GuardState::Idle;
                return vec![GuardEffect::SchedulePollSecs(60)];
            }
            let mut tripped: Option<(Option<String>, String)> = None;
            for slot in &recheck_slots {
                let Some(route) = routes.iter().find(|r| &r.slot == slot) else {
                    continue;
                };
                let Some(st) = slots.get_mut(slot) else {
                    continue;
                };
                if route.explicit_proxy || tun_active {
                    if tun_active && !route.explicit_proxy {
                        st.tun_baseline_active = true;
                    }
                    st.tun_drop_streak = 0;
                } else if st.tun_baseline_active {
                    st.tun_drop_streak = st.tun_drop_streak.saturating_add(1);
                    if st.tun_drop_streak >= 2 {
                        tripped = Some((route.expected_country.clone(), route.slot.clone()));
                        break;
                    }
                }
            }
            if let Some((expected_country, origin_slot)) = tripped {
                let pending: BTreeSet<String> = routes.into_iter().map(|r| r.slot).collect();
                return begin_trip(
                    state,
                    None,
                    FatalReason::TunDropped { expected_country },
                    Some(origin_slot),
                    pending,
                );
            }
            Vec::new()
        }
        GuardEvent::StartupTunVerifyFailed {
            slot,
            expected_country,
        } => {
            let GuardState::Monitoring { slots } = state else {
                return Vec::new();
            };
            let pending: BTreeSet<String> = slots.keys().cloned().collect();
            begin_trip(
                state,
                None,
                FatalReason::TunDropped { expected_country },
                Some(slot),
                pending,
            )
        }
        GuardEvent::ExitProbe {
            slot,
            expected_country,
            observed_country,
            is_recheck,
        } => {
            let GuardState::Monitoring { slots } = state else {
                return Vec::new();
            };
            let st = slots.entry(slot.clone()).or_default();
            let res_ref = observed_country.as_deref().map_err(String::as_str);
            match evaluate_country_probe(
                &mut st.drift_streak,
                expected_country.as_deref(),
                res_ref,
                is_recheck,
            ) {
                ExitEval::Healthy | ExitEval::IgnoredTransientError => Vec::new(),
                ExitEval::RecheckAfterDelay { observed_country } => {
                    vec![GuardEffect::RecheckExitAfterDelay {
                        slot,
                        observed_country,
                    }]
                }
                ExitEval::Fatal(reason) => {
                    let pending: BTreeSet<String> = slots.keys().cloned().collect();
                    begin_trip(state, None, reason, Some(slot), pending)
                }
            }
        }
        GuardEvent::TripCompleted {
            revision,
            closed_slots,
            failed_slots,
        } => {
            let GuardState::Tripping { mut alert, .. } =
                std::mem::replace(state, GuardState::Idle)
            else {
                return Vec::new();
            };
            if alert.revision != revision {
                *state = GuardState::Tripping {
                    alert,
                    pending_slots: BTreeSet::new(),
                };
                return Vec::new();
            }
            let residual: BTreeSet<String> = failed_slots.iter().cloned().collect();
            alert.closed_slots = closed_slots;
            alert.failed_slots = failed_slots;
            let has_residual = !residual.is_empty();
            *state = GuardState::Tripped {
                alert,
                residual_slots: residual,
            };
            vec![GuardEffect::SchedulePollSecs(if has_residual { 3 } else { 60 })]
        }
        GuardEvent::RekillAttempted {
            revision,
            slot,
            closed,
        } => {
            let GuardState::Tripped {
                alert,
                residual_slots,
            } = state
            else {
                return Vec::new();
            };
            if alert.revision != revision {
                return Vec::new();
            }
            if closed {
                residual_slots.remove(&slot);
                alert.failed_slots.retain(|s| s != &slot);
                if !alert.closed_slots.contains(&slot) {
                    alert.closed_slots.push(slot);
                }
            }
            vec![GuardEffect::SchedulePollSecs(if residual_slots.is_empty() {
                15
            } else {
                3
            })]
        }
        GuardEvent::PruneRunningSlots { running_slots } => {
            let GuardState::Tripped {
                alert,
                residual_slots,
            } = state
            else {
                return Vec::new();
            };
            let exited: Vec<String> = residual_slots
                .iter()
                .filter(|s| !running_slots.contains(*s))
                .cloned()
                .collect();
            for s in exited {
                residual_slots.remove(&s);
                alert.failed_slots.retain(|x| x != &s);
                if !alert.closed_slots.contains(&s) {
                    alert.closed_slots.push(s);
                }
            }
            Vec::new()
        }
        GuardEvent::HealthyLaunch {
            slot: _,
            target_explicit_proxy,
            origin_slot_deleted: _,
            tun_active,
            observed_country,
            expected_country,
        } => match state {
            GuardState::Disabled => Vec::new(),
            GuardState::Tripping { .. } => {
                vec![GuardEffect::RejectLaunch { reason: "closing" }]
            }
            GuardState::Tripped { residual_slots, .. } => {
                // 不变量 1：即使前态为 TunDropped，只要无残余失败槽位且当前槽位已切显式代理（或 TUN 恢复）
                // 且当前出口国家健康，即允许恢复并清除告警；原触发槽位被删亦不连坐。
                match evaluate_recovery_exit(
                    !residual_slots.is_empty(),
                    target_explicit_proxy,
                    tun_active,
                    observed_country.as_deref(),
                    expected_country.as_deref(),
                ) {
                    Ok(()) => {
                        *state = GuardState::Idle;
                        vec![GuardEffect::PublishCleared, GuardEffect::SchedulePollSecs(15)]
                    }
                    Err(reason) => vec![GuardEffect::RejectLaunch { reason }],
                }
            }
            GuardState::Idle | GuardState::Monitoring { .. } => {
                vec![GuardEffect::SchedulePollSecs(15)]
            }
        },
        GuardEvent::DismissVerified { revision } => {
            let can_clear = matches!(
                state,
                GuardState::Tripped {
                    alert,
                    residual_slots
                } if alert.revision == revision && residual_slots.is_empty()
            );
            if can_clear {
                *state = GuardState::Idle;
                vec![GuardEffect::PublishCleared]
            } else {
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tun_route(slot: &str, country: Option<&str>) -> SlotRouteSpec {
        SlotRouteSpec {
            slot: slot.into(),
            effective_proxy: String::new(),
            explicit_proxy: false,
            expected_country: country.map(str::to_string),
        }
    }

    fn proxy_route(slot: &str, proxy: &str, country: Option<&str>) -> SlotRouteSpec {
        SlotRouteSpec {
            slot: slot.into(),
            effective_proxy: proxy.into(),
            explicit_proxy: true,
            expected_country: country.map(str::to_string),
        }
    }

    #[test]
    fn invariant_1_tun_dropped_recovers_via_explicit_proxy_and_deleted_origin_slot() {
        let mut st = GuardState::default();
        // Establish TUN baseline -> drop twice -> Tripping -> Tripped(no residual)
        step(
            &mut st,
            GuardEvent::Tick {
                routes: vec![tun_route("slot-origin", Some("US"))],
                tun_active: true,
                secondary_dns: false,
            },
        );
        let eff1 = step(
            &mut st,
            GuardEvent::Tick {
                routes: vec![tun_route("slot-origin", Some("US"))],
                tun_active: false,
                secondary_dns: true,
            },
        );
        assert!(eff1
            .iter()
            .any(|e| matches!(e, GuardEffect::RecheckTunAfterDelay { slots } if slots == &vec!["slot-origin".to_string()])));

        let eff2 = step(
            &mut st,
            GuardEvent::TunRecheck {
                routes: vec![tun_route("slot-origin", Some("US"))],
                recheck_slots: vec!["slot-origin".into()],
                tun_active: false,
            },
        );
        let rev = match eff2.first() {
            Some(GuardEffect::TripManagedBrowsers { alert }) => {
                assert_eq!(alert.reason.reason_code(), "tun_dropped");
                alert.revision
            }
            other => panic!("expected TripManagedBrowsers, got {other:?}"),
        };
        assert!(matches!(st, GuardState::Tripping { .. }));

        // Launch while Tripping MUST be rejected.
        assert_eq!(
            step(
                &mut st,
                GuardEvent::HealthyLaunch {
                    slot: "slot-b".into(),
                    target_explicit_proxy: true,
                    origin_slot_deleted: true,
                    tun_active: false,
                    observed_country: Some("US".into()),
                    expected_country: Some("US".into()),
                }
            ),
            vec![GuardEffect::RejectLaunch { reason: "closing" }]
        );

        step(
            &mut st,
            GuardEvent::TripCompleted {
                revision: rev,
                closed_slots: vec!["slot-origin".into()],
                failed_slots: vec![],
            },
        );
        assert!(matches!(st, GuardState::Tripped { .. }));

        // TUN still down + target on TUN -> rejected.
        assert_eq!(
            step(
                &mut st,
                GuardEvent::HealthyLaunch {
                    slot: "slot-tun2".into(),
                    target_explicit_proxy: false,
                    origin_slot_deleted: true,
                    tun_active: false,
                    observed_country: Some("US".into()),
                    expected_country: Some("US".into()),
                }
            ),
            vec![GuardEffect::RejectLaunch {
                reason: "tun_inactive"
            }]
        );

        // TUN still down + origin slot deleted + target switched to explicit proxy -> recovers cleanly!
        let rec = step(
            &mut st,
            GuardEvent::HealthyLaunch {
                slot: "slot-b".into(),
                target_explicit_proxy: true,
                origin_slot_deleted: true,
                tun_active: false,
                observed_country: Some("US".into()),
                expected_country: Some("US".into()),
            },
        );
        assert!(rec.contains(&GuardEffect::PublishCleared));
        assert_eq!(st, GuardState::Idle);
    }

    #[test]
    fn invariant_2_tun_initial_offline_never_drops_to_120s_blind_window() {
        let mut st = GuardState::default();
        let routes = vec![tun_route("slot-tun", Some("US"))];
        let mut probed_ticks = Vec::new();
        for tick in 1..=8 {
            let eff = step(
                &mut st,
                GuardEvent::Tick {
                    routes: routes.clone(),
                    tun_active: false,
                    secondary_dns: false,
                },
            );
            let verified = eff.iter().any(|e| {
                matches!(
                    e,
                    GuardEffect::ProbeExitSlots {
                        startup_tun_verify_slots,
                        ..
                    } if startup_tun_verify_slots.contains(&"slot-tun".to_string())
                )
            });
            if verified {
                probed_ticks.push(tick);
            }
        }
        assert_eq!(probed_ticks, vec![1, 2, 4, 6, 8]);
    }

    #[test]
    fn invariant_3_residual_slots_preempt_normal_probes_with_3s_rekill_until_converged() {
        let mut st = GuardState::default();
        step(
            &mut st,
            GuardEvent::Tick {
                routes: vec![
                    proxy_route("slot-a", "socks5://127.0.0.1:7899", Some("US")),
                    proxy_route("slot-b", "socks5://127.0.0.1:7901", Some("US")),
                ],
                tun_active: false,
                secondary_dns: false,
            },
        );
        // Restricted country CN trips on first probe immediately.
        let eff = step(
            &mut st,
            GuardEvent::ExitProbe {
                slot: "slot-a".into(),
                expected_country: Some("US".into()),
                observed_country: Ok("CN".into()),
                is_recheck: false,
            },
        );
        let rev = match eff.first() {
            Some(GuardEffect::TripManagedBrowsers { alert }) => {
                assert_eq!(alert.reason.reason_code(), "country_drift");
                alert.revision
            }
            other => panic!("expected trip, got {other:?}"),
        };
        // slot-b failed to close.
        let completed = step(
            &mut st,
            GuardEvent::TripCompleted {
                revision: rev,
                closed_slots: vec!["slot-a".into()],
                failed_slots: vec!["slot-b".into()],
            },
        );
        assert_eq!(completed, vec![GuardEffect::SchedulePollSecs(3)]);

        // Subsequent Tick MUST emit RekillSlots + 3s poll and ZERO ProbeExitSlots!
        let tick_eff = step(
            &mut st,
            GuardEvent::Tick {
                routes: vec![proxy_route("slot-b", "socks5://127.0.0.1:7901", Some("US"))],
                tun_active: false,
                secondary_dns: false,
            },
        );
        assert!(tick_eff.contains(&GuardEffect::RekillSlots {
            revision: rev,
            slots: vec!["slot-b".into()],
        }));
        assert!(tick_eff.contains(&GuardEffect::SchedulePollSecs(3)));
        assert!(!tick_eff
            .iter()
            .any(|e| matches!(e, GuardEffect::ProbeExitSlots { .. })));

        // HealthyLaunch & DismissVerified MUST refuse while residual slot remains!
        assert_eq!(
            step(
                &mut st,
                GuardEvent::HealthyLaunch {
                    slot: "slot-a".into(),
                    target_explicit_proxy: true,
                    origin_slot_deleted: false,
                    tun_active: false,
                    observed_country: Some("US".into()),
                    expected_country: Some("US".into()),
                }
            ),
            vec![GuardEffect::RejectLaunch {
                reason: "residual_failed_slots"
            }]
        );
        assert!(step(&mut st, GuardEvent::DismissVerified { revision: rev }).is_empty());

        // Rekill succeeds -> residual_slots empty -> DismissVerified succeeds.
        step(
            &mut st,
            GuardEvent::RekillAttempted {
                revision: rev,
                slot: "slot-b".into(),
                closed: true,
            },
        );
        assert_eq!(
            step(&mut st, GuardEvent::DismissVerified { revision: rev }),
            vec![GuardEffect::PublishCleared]
        );
        assert_eq!(st, GuardState::Idle);
    }

    #[test]
    fn invariant_4_deterministic_interleaving_property_matrix() {
        // Deterministic LCG property test over 300 interleaved events verifying core FSM invariants:
        // 1. Disabled never emits TripManagedBrowsers or RekillSlots.
        // 2. Transient probe errors never trip the guard.
        // 3. Residual failed slots always reject launch and preempt normal probing.
        // 4. Same-country healthy exits never trip regardless of IP/ISP churn.
        let mut seed: u64 = 0x5EED_CAFE_1234_5678;
        let mut next_u32 = || -> u32 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 32) as u32
        };

        let mut st = GuardState::default();
        for _ in 0..300 {
            let op = next_u32() % 10;
            let was_disabled = matches!(st, GuardState::Disabled);
            let event = match op {
                0 => GuardEvent::SetEnabled((next_u32() % 4) != 0),
                1 | 2 => {
                    let routes = match next_u32() % 4 {
                        0 => vec![],
                        1 => vec![tun_route("s-tun", Some("US"))],
                        2 => vec![proxy_route("s-p1", "socks5://127.0.0.1:7899", Some("US"))],
                        _ => vec![
                            tun_route("s-tun", Some("US")),
                            proxy_route("s-p1", "socks5://127.0.0.1:7899", Some("US")),
                        ],
                    };
                    GuardEvent::Tick {
                        routes,
                        tun_active: (next_u32() % 2) == 0,
                        secondary_dns: (next_u32() % 3) == 0,
                    }
                }
                3 => GuardEvent::ExitProbe {
                    slot: "s-p1".into(),
                    expected_country: Some("US".into()),
                    observed_country: match next_u32() % 4 {
                        0 => Ok("US".into()),
                        1 => Ok("JP".into()),
                        2 => Ok("HK".into()),
                        _ => Err("timeout".into()),
                    },
                    is_recheck: (next_u32() % 2) == 0,
                },
                4 => GuardEvent::TunRecheck {
                    routes: vec![tun_route("s-tun", Some("US"))],
                    recheck_slots: vec!["s-tun".into()],
                    tun_active: (next_u32() % 2) == 0,
                },
                5 => {
                    let rev = match &st {
                        GuardState::Tripping { alert, .. } => alert.revision,
                        _ => 999,
                    };
                    let failed = if (next_u32() % 2) == 0 {
                        vec!["s-p1".into()]
                    } else {
                        vec![]
                    };
                    GuardEvent::TripCompleted {
                        revision: rev,
                        closed_slots: vec!["s-tun".into()],
                        failed_slots: failed,
                    }
                }
                6 => {
                    let rev = match &st {
                        GuardState::Tripped { alert, .. } => alert.revision,
                        _ => 999,
                    };
                    GuardEvent::RekillAttempted {
                        revision: rev,
                        slot: "s-p1".into(),
                        closed: (next_u32() % 2) == 0,
                    }
                }
                7 => GuardEvent::PruneRunningSlots {
                    running_slots: BTreeSet::new(),
                },
                8 => GuardEvent::HealthyLaunch {
                    slot: "s-p1".into(),
                    target_explicit_proxy: (next_u32() % 2) == 0,
                    origin_slot_deleted: (next_u32() % 2) == 0,
                    tun_active: (next_u32() % 2) == 0,
                    observed_country: Some(if (next_u32() % 5) == 0 { "CN" } else { "US" }.into()),
                    expected_country: Some("US".into()),
                },
                _ => {
                    let rev = match &st {
                        GuardState::Tripped { alert, .. } => alert.revision,
                        _ => 999,
                    };
                    GuardEvent::DismissVerified { revision: rev }
                }
            };

            let is_transient_err = matches!(
                &event,
                GuardEvent::ExitProbe {
                    observed_country: Err(_),
                    ..
                }
            );
            let is_healthy_same_country = matches!(
                &event,
                GuardEvent::ExitProbe {
                    observed_country: Ok(cc),
                    ..
                } if cc == "US"
            );
            let had_residual = matches!(
                &st,
                GuardState::Tripped { residual_slots, .. } if !residual_slots.is_empty()
            );
            let is_healthy_launch = matches!(&event, GuardEvent::HealthyLaunch { .. });

            let effects = step(&mut st, event);

            if was_disabled && matches!(st, GuardState::Disabled) {
                assert!(
                    !effects.iter().any(|e| matches!(
                        e,
                        GuardEffect::TripManagedBrowsers { .. } | GuardEffect::RekillSlots { .. }
                    )),
                    "Disabled state must never trip or rekill"
                );
            }
            if is_transient_err || is_healthy_same_country {
                assert!(
                    !effects
                        .iter()
                        .any(|e| matches!(e, GuardEffect::TripManagedBrowsers { .. })),
                    "transient error or healthy US exit must never trip guard"
                );
            }
            if had_residual && is_healthy_launch {
                assert_eq!(
                    effects,
                    vec![GuardEffect::RejectLaunch {
                        reason: "residual_failed_slots"
                    }],
                    "residual failed slots must strictly block launch"
                );
            }
        }
    }
}
