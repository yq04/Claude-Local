---- MODULE RelayProactiveHandoff ----
(***************************************************************************)
(* Formal TLA+ model for Claude-Local CLI Smart Relay proactive handoff:   *)
(* 2-stage proactive threshold relay, defer_forced_stop bounded external   *)
(* worker wait, hard-blocked same-exit fork_resume, 5h auth_failure        *)
(* quarantine, confirmed-modal-only Option '2', and fork-ignore-sessions   *)
(* zero double-counting guarantee.                                         *)
(*                                                                         *)
(* Source mapping:                                                         *)
(*   - src-tauri/src/identities/orchestrator/relay_engine.rs (RelayState)  *)
(*   - src-tauri/src/identities/orchestrator/evaluator.rs (cooldowns)      *)
(*   - src-tauri/src/identities/usage.rs (fork-ignore-sessions.json)       *)
(*   - scripts/claude-relay.ps1 (2-stage proactive wrap-up & handoff)      *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Accounts,           \* e.g. {"a1", "a2", "a3"}
    Exits,              \* e.g. {"e1", "e2"}
    Sessions,           \* e.g. {"sess1", "sess2"}
    SoftThresholdPct,   \* e.g. 85
    HardCapPct,         \* e.g. 95
    MaxExternalWait,    \* e.g. 2 (scaled representation of 300s)
    AuthQuarantineTicks \* e.g. 3 (scaled representation of 5h = 18000s)

ASSUME Accounts # {} /\ Exits # {} /\ Sessions # {}
ASSUME 0 < SoftThresholdPct /\ SoftThresholdPct < HardCapPct /\ HardCapPct <= 100
ASSUME MaxExternalWait >= 1 /\ AuthQuarantineTicks >= 1

RelayStates == {"Running", "WaitingExternalWorker", "Exiting", "Switching", "Stopped"}
SwitchReasons == {"None", "ProactiveThreshold", "RateLimit", "AuthFailure"}
CooldownKinds == {"None", "RateLimit", "AuthFailure"}
HandoffModes == {"clean_handoff", "fork_resume"}

VARIABLES
    relayState,                 \* RelayStates
    switchReason,               \* SwitchReasons
    activeAccount,              \* Accounts
    accountExit,                \* [Accounts -> Exits]
    cooldownKind,               \* [Accounts -> CooldownKinds]
    cooldownUntil,              \* [Accounts -> Nat]
    nowTick,                    \* Nat
    spentPct,                   \* 0..100
    proactiveStage,             \* 0..2
    hasExternalWorker,          \* BOOLEAN
    externalWaitTicks,          \* 0..MaxExternalWait
    hasConfirmedBgModal,        \* BOOLEAN
    sentBgChoice,               \* BOOLEAN
    forkedSessions,             \* SUBSET Sessions
    forkIgnoreRegistry,         \* SUBSET Sessions
    countedUsageSessions,       \* SUBSET Sessions
    sameExitForkViolated,       \* BOOLEAN (must stay FALSE)
    quarantinedAuthSelected     \* BOOLEAN (must stay FALSE)

vars == <<
    relayState, switchReason, activeAccount, accountExit,
    cooldownKind, cooldownUntil, nowTick, spentPct, proactiveStage,
    hasExternalWorker, externalWaitTicks, hasConfirmedBgModal,
    sentBgChoice, forkedSessions, forkIgnoreRegistry,
    countedUsageSessions, sameExitForkViolated, quarantinedAuthSelected
>>

TypeOK ==
    /\ relayState \in RelayStates
    /\ switchReason \in SwitchReasons
    /\ activeAccount \in Accounts
    /\ accountExit \in [Accounts -> Exits]
    /\ cooldownKind \in [Accounts -> CooldownKinds]
    /\ cooldownUntil \in [Accounts -> Nat]
    /\ nowTick \in Nat
    /\ spentPct \in 0..100
    /\ proactiveStage \in 0..2
    /\ hasExternalWorker \in BOOLEAN
    /\ externalWaitTicks \in 0..MaxExternalWait
    /\ hasConfirmedBgModal \in BOOLEAN
    /\ sentBgChoice \in BOOLEAN
    /\ forkedSessions \subseteq Sessions
    /\ forkIgnoreRegistry \subseteq Sessions
    /\ countedUsageSessions \subseteq Sessions
    /\ sameExitForkViolated \in BOOLEAN
    /\ quarantinedAuthSelected \in BOOLEAN

Init ==
    /\ relayState = "Running"
    /\ switchReason = "None"
    /\ activeAccount \in Accounts
    /\ accountExit \in [Accounts -> Exits]
    /\ cooldownKind = [a \in Accounts |-> "None"]
    /\ cooldownUntil = [a \in Accounts |-> 0]
    /\ nowTick = 0
    /\ spentPct = 0
    /\ proactiveStage = 0
    /\ hasExternalWorker \in BOOLEAN
    /\ externalWaitTicks = 0
    /\ hasConfirmedBgModal = FALSE
    /\ sentBgChoice = FALSE
    /\ forkedSessions = {}
    /\ forkIgnoreRegistry = {}
    /\ countedUsageSessions = {}
    /\ sameExitForkViolated = FALSE
    /\ quarantinedAuthSelected = FALSE

\* Advance usage consumption and arm Stage 1 (wrapping_up) at SoftThresholdPct.
AdvanceUsage(nextPct) ==
    /\ relayState = "Running"
    /\ nextPct \in {SoftThresholdPct, HardCapPct}
    /\ nextPct > spentPct
    /\ spentPct' = nextPct
    /\ proactiveStage' = IF nextPct >= SoftThresholdPct /\ proactiveStage = 0
                            THEN 1
                            ELSE proactiveStage
    /\ UNCHANGED <<relayState, switchReason, activeAccount, accountExit,
                   cooldownKind, cooldownUntil, nowTick, hasExternalWorker,
                   externalWaitTicks, hasConfirmedBgModal, sentBgChoice,
                   forkedSessions, forkIgnoreRegistry, countedUsageSessions,
                   sameExitForkViolated, quarantinedAuthSelected>>

\* Stage 2 (forced_stop): defers into WaitingExternalWorker while external
\* worker is active and spentPct < HardCapPct; otherwise transitions to Exiting.
TriggerProactiveForcedStop ==
    /\ relayState = "Running"
    /\ proactiveStage = 1
    /\ proactiveStage' = 2
    /\ switchReason' = "ProactiveThreshold"
    /\ IF hasExternalWorker /\ spentPct < HardCapPct
        THEN /\ relayState' = "WaitingExternalWorker"
             /\ externalWaitTicks' = 0
        ELSE /\ relayState' = "Exiting"
             /\ externalWaitTicks' = 0
    /\ UNCHANGED <<activeAccount, accountExit, cooldownKind, cooldownUntil,
                   nowTick, spentPct, hasExternalWorker, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

\* Bounded wait while WaitingExternalWorker: either external worker finishes,
\* hard cap is reached, or timeout expires -> fall through to Exiting.
StepExternalWorkerWait(stillBusy, hitHardCap) ==
    /\ relayState = "WaitingExternalWorker"
    /\ stillBusy \in BOOLEAN
    /\ hitHardCap \in BOOLEAN
    /\ LET nextPct == IF hitHardCap THEN HardCapPct ELSE spentPct
       IN /\ spentPct' = nextPct
          /\ hasExternalWorker' = stillBusy
          /\ IF ~stillBusy \/ nextPct >= HardCapPct \/ externalWaitTicks = MaxExternalWait
                THEN /\ relayState' = "Exiting"
                     /\ externalWaitTicks' = 0
                ELSE /\ externalWaitTicks' = externalWaitTicks + 1
                     /\ UNCHANGED relayState
    /\ nowTick' = nowTick + 1
    /\ UNCHANGED <<switchReason, activeAccount, accountExit, cooldownKind,
                   cooldownUntil, proactiveStage, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

\* Fatal auth_failure (401/403/invalid_grant): 5h quarantine + immediate Exiting.
TriggerFatalAuthFailure ==
    /\ relayState \in {"Running", "WaitingExternalWorker"}
    /\ cooldownKind' = [cooldownKind EXCEPT ![activeAccount] = "AuthFailure"]
    /\ cooldownUntil' = [cooldownUntil EXCEPT ![activeAccount] = nowTick + AuthQuarantineTicks]
    /\ switchReason' = "AuthFailure"
    /\ relayState' = "Exiting"
    /\ externalWaitTicks' = 0
    /\ UNCHANGED <<activeAccount, accountExit, nowTick, spentPct,
                   proactiveStage, hasExternalWorker, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

\* Fatal 429 rate limit: rate-limit cooldown + immediate Exiting.
TriggerFatalRateLimit ==
    /\ relayState \in {"Running", "WaitingExternalWorker"}
    /\ cooldownKind' = [cooldownKind EXCEPT ![activeAccount] = "RateLimit"]
    /\ cooldownUntil' = [cooldownUntil EXCEPT ![activeAccount] = nowTick + 1]
    /\ switchReason' = "RateLimit"
    /\ relayState' = "Exiting"
    /\ externalWaitTicks' = 0
    /\ UNCHANGED <<activeAccount, accountExit, nowTick, spentPct,
                   proactiveStage, hasExternalWorker, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

\* Option '2' ("Move to background and exit") is sent ONLY after modal confirmation.
ConfirmBgModal ==
    /\ relayState = "Exiting"
    /\ ~hasConfirmedBgModal
    /\ hasConfirmedBgModal' = TRUE
    /\ UNCHANGED <<relayState, switchReason, activeAccount, accountExit,
                   cooldownKind, cooldownUntil, nowTick, spentPct,
                   proactiveStage, hasExternalWorker, externalWaitTicks,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

SendBackgroundChoice ==
    /\ relayState = "Exiting"
    /\ hasConfirmedBgModal
    /\ ~sentBgChoice
    /\ sentBgChoice' = TRUE
    /\ UNCHANGED <<relayState, switchReason, activeAccount, accountExit,
                   cooldownKind, cooldownUntil, nowTick, spentPct,
                   proactiveStage, hasExternalWorker, externalWaitTicks,
                   hasConfirmedBgModal, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

ChildExited ==
    /\ relayState = "Exiting"
    /\ relayState' = "Switching"
    /\ UNCHANGED <<switchReason, activeAccount, accountExit, cooldownKind,
                   cooldownUntil, nowTick, spentPct, proactiveStage,
                   hasExternalWorker, externalWaitTicks, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

\* Cross-account switch with:
\*   - Hard block on selecting an account under active AuthFailure quarantine.
\*   - Hard block on same-exit fork_resume (downgrades to clean_handoff).
\*   - Atomic registration in fork-ignore-sessions.json on cross-exit fork_resume.
CompleteSwitch(target, requestedMode, newSess) ==
    /\ relayState = "Switching"
    /\ target \in Accounts /\ target # activeAccount
    /\ requestedMode \in HandoffModes
    /\ newSess \in Sessions \ (forkedSessions \cup countedUsageSessions)
    /\ ~(cooldownKind[target] = "AuthFailure" /\ nowTick < cooldownUntil[target])
    /\ LET sameExit == accountExit[target] = accountExit[activeAccount]
           effectiveMode == IF requestedMode = "fork_resume" /\ sameExit
                              THEN "clean_handoff"
                              ELSE requestedMode
       IN /\ sameExitForkViolated' =
                (sameExitForkViolated \/ (effectiveMode = "fork_resume" /\ sameExit))
          /\ quarantinedAuthSelected' =
                (quarantinedAuthSelected \/ (cooldownKind[target] = "AuthFailure" /\ nowTick < cooldownUntil[target]))
          /\ IF effectiveMode = "fork_resume"
                THEN /\ forkedSessions' = forkedSessions \cup {newSess}
                     /\ forkIgnoreRegistry' = forkIgnoreRegistry \cup {newSess}
                ELSE UNCHANGED <<forkedSessions, forkIgnoreRegistry>>
    /\ activeAccount' = target
    /\ relayState' = "Running"
    /\ switchReason' = "None"
    /\ spentPct' = 0
    /\ proactiveStage' = 0
    /\ hasConfirmedBgModal' = FALSE
    /\ sentBgChoice' = FALSE
    /\ externalWaitTicks' = 0
    /\ nowTick' = nowTick + 1
    /\ UNCHANGED <<accountExit, cooldownKind, cooldownUntil,
                   hasExternalWorker, countedUsageSessions>>

\* Usage ledger scanner counts ordinary sessions but skips forkIgnoreRegistry.
ScanUsageSession(s) ==
    /\ s \in Sessions
    /\ s \notin forkIgnoreRegistry
    /\ countedUsageSessions' = countedUsageSessions \cup {s}
    /\ UNCHANGED <<relayState, switchReason, activeAccount, accountExit,
                   cooldownKind, cooldownUntil, nowTick, spentPct,
                   proactiveStage, hasExternalWorker, externalWaitTicks,
                   hasConfirmedBgModal, sentBgChoice, forkedSessions,
                   forkIgnoreRegistry, sameExitForkViolated,
                   quarantinedAuthSelected>>

AdvanceClock ==
    /\ nowTick < AuthQuarantineTicks + 2
    /\ nowTick' = nowTick + 1
    /\ UNCHANGED <<relayState, switchReason, activeAccount, accountExit,
                   cooldownKind, cooldownUntil, spentPct, proactiveStage,
                   hasExternalWorker, externalWaitTicks, hasConfirmedBgModal,
                   sentBgChoice, forkedSessions, forkIgnoreRegistry,
                   countedUsageSessions, sameExitForkViolated,
                   quarantinedAuthSelected>>

Next ==
    \/ \E p \in {SoftThresholdPct, HardCapPct} : AdvanceUsage(p)
    \/ TriggerProactiveForcedStop
    \/ \E b \in BOOLEAN, h \in BOOLEAN : StepExternalWorkerWait(b, h)
    \/ TriggerFatalAuthFailure
    \/ TriggerFatalRateLimit
    \/ ConfirmBgModal
    \/ SendBackgroundChoice
    \/ ChildExited
    \/ \E a \in Accounts, m \in HandoffModes, s \in Sessions : CompleteSwitch(a, m, s)
    \/ \E s \in Sessions : ScanUsageSession(s)
    \/ AdvanceClock

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Formal Safety Invariants                                                *)
(***************************************************************************)

\* Option '2' is never injected blindly without a confirmed background modal.
NoBlindBgChoice ==
    sentBgChoice => hasConfirmedBgModal

\* External-worker deferral is strictly bounded and never exceeds HardCapPct.
BoundedExternalDeferral ==
    relayState = "WaitingExternalWorker" =>
        (externalWaitTicks <= MaxExternalWait /\ spentPct < HardCapPct)

\* Cross-account fork_resume is hard-blocked whenever source and target share an exit.
SameExitForkBlocked ==
    ~sameExitForkViolated

\* Accounts in active 5h auth_failure quarantine are never selected for switch.
AuthFailureQuarantined ==
    ~quarantinedAuthSelected

\* Every scrubbed fork_resume transcript is registered in fork-ignore-sessions.json
\* and is never double-counted in usage analytics.
NoForkDoubleCounting ==
    /\ forkedSessions \subseteq forkIgnoreRegistry
    /\ forkedSessions \cap countedUsageSessions = {}

====
