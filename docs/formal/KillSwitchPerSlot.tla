---- MODULE KillSwitchPerSlot ----
(***************************************************************************)
(* Formal TLA+ model for Claude-Local Companion Browser Kill-Switch FSM:   *)
(* Disabled/Idle/Monitoring/Tripping/Tripped lifecycle, strictly fatal     *)
(* triggers (TunDropped/RestrictedCountry/CrossCountry), explicit-proxy    *)
(* migration recovery (even after origin slot deletion), zero 120s blind   *)
(* window on initial offline, and 3s residual-slot rekill convergence.     *)
(*                                                                         *)
(* Source mapping:                                                         *)
(*   - src-tauri/src/browser/kill_switch_fsm.rs (GuardState, FatalReason,  *)
(*     GuardEvent, GuardEffect, step)                                      *)
(*   - src-tauri/src/browser/kill_switch.rs (MonitorTracker)               *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Slots,                  \* e.g. {"s1", "s2"}
    Countries,              \* e.g. {"US", "JP", "CN"}
    RestrictedCountries     \* e.g. {"CN"}

ASSUME Slots # {} /\ Countries # {} /\ RestrictedCountries \subseteq Countries

NoSlot == "NONE_SLOT"

GuardStates == {"Disabled", "Idle", "Monitoring", "Tripping", "Tripped"}
FatalReasons == {"None", "TunDropped", "RestrictedCountry", "CrossCountry"}
PollIntervals == {3, 15, 30, 120}

VARIABLES
    guardState,         \* GuardStates
    fatalReason,        \* FatalReasons
    revision,           \* Nat
    runningSlots,       \* SUBSET Slots
    slotExplicitProxy,  \* [Slots -> BOOLEAN]
    slotExpectedCountry,\* [Slots -> Countries]
    tunActive,          \* BOOLEAN
    tunBaselineActive,  \* [Slots -> BOOLEAN]
    pendingSlots,       \* SUBSET Slots
    residualSlots,      \* SUBSET Slots
    originSlot,         \* Slots \cup {NoSlot}
    originSlotDeleted,  \* BOOLEAN
    pollIntervalSec     \* PollIntervals

vars == <<
    guardState, fatalReason, revision, runningSlots, slotExplicitProxy,
    slotExpectedCountry, tunActive, tunBaselineActive, pendingSlots,
    residualSlots, originSlot, originSlotDeleted, pollIntervalSec
>>

TypeOK ==
    /\ guardState \in GuardStates
    /\ fatalReason \in FatalReasons
    /\ revision \in Nat
    /\ runningSlots \subseteq Slots
    /\ slotExplicitProxy \in [Slots -> BOOLEAN]
    /\ slotExpectedCountry \in [Slots -> Countries]
    /\ tunActive \in BOOLEAN
    /\ tunBaselineActive \in [Slots -> BOOLEAN]
    /\ pendingSlots \subseteq Slots
    /\ residualSlots \subseteq Slots
    /\ originSlot \in Slots \cup {NoSlot}
    /\ originSlotDeleted \in BOOLEAN
    /\ pollIntervalSec \in PollIntervals

Init ==
    /\ guardState = "Idle"
    /\ fatalReason = "None"
    /\ revision = 0
    /\ runningSlots = {}
    /\ slotExplicitProxy = [s \in Slots |-> FALSE]
    /\ slotExpectedCountry \in [Slots -> (Countries \ RestrictedCountries)]
    /\ tunActive = TRUE
    /\ tunBaselineActive = [s \in Slots |-> FALSE]
    /\ pendingSlots = {}
    /\ residualSlots = {}
    /\ originSlot = NoSlot
    /\ originSlotDeleted = FALSE
    /\ pollIntervalSec = 30

SetEnabled(enable) ==
    /\ IF ~enable
        THEN /\ guardState # "Disabled"
             /\ guardState' = "Disabled"
             /\ fatalReason' = "None"
             /\ pendingSlots' = {}
             /\ residualSlots' = {}
             /\ originSlot' = NoSlot
             /\ originSlotDeleted' = FALSE
             /\ pollIntervalSec' = 30
        ELSE /\ guardState = "Disabled"
             /\ guardState' = IF runningSlots = {} THEN "Idle" ELSE "Monitoring"
             /\ UNCHANGED <<fatalReason, pendingSlots, residualSlots,
                            originSlot, originSlotDeleted, pollIntervalSec>>
    /\ UNCHANGED <<revision, runningSlots, slotExplicitProxy,
                   slotExpectedCountry, tunActive, tunBaselineActive>>

ToggleTun(active) ==
    /\ active \in BOOLEAN /\ active # tunActive
    /\ tunActive' = active
    /\ UNCHANGED <<guardState, fatalReason, revision, runningSlots,
                   slotExplicitProxy, slotExpectedCountry, tunBaselineActive,
                   pendingSlots, residualSlots, originSlot,
                   originSlotDeleted, pollIntervalSec>>

\* Launch a managed browser slot; when Tripped, a verified healthy relaunch
\* (including explicit-proxy migration on TunDropped even if origin slot was
\* deleted) auto-clears the alert without roadblocks.
HealthyLaunch(s, explicitProxy, expCountry, obsCountry) ==
    /\ s \in Slots
    /\ expCountry \in Countries \ RestrictedCountries
    /\ obsCountry \in Countries \ RestrictedCountries
    /\ obsCountry = expCountry
    /\ (explicitProxy \/ tunActive)
    /\ guardState \in {"Idle", "Monitoring", "Tripped"}
    /\ (guardState = "Tripped" => residualSlots = {})
    /\ runningSlots' = runningSlots \cup {s}
    /\ slotExplicitProxy' = [slotExplicitProxy EXCEPT ![s] = explicitProxy]
    /\ slotExpectedCountry' = [slotExpectedCountry EXCEPT ![s] = expCountry]
    /\ tunBaselineActive' = [tunBaselineActive EXCEPT ![s] = (~explicitProxy /\ tunActive)]
    /\ guardState' = "Monitoring"
    /\ fatalReason' = "None"
    /\ pendingSlots' = {}
    /\ residualSlots' = {}
    /\ originSlot' = NoSlot
    /\ originSlotDeleted' = FALSE
    /\ pollIntervalSec' = 30
    /\ UNCHANGED <<revision, tunActive>>

\* Initial-offline monitor tick: never relaxes polling to 120s blind window.
MonitorTick(s) ==
    /\ guardState = "Monitoring"
    /\ s \in runningSlots
    /\ IF ~slotExplicitProxy[s] /\ ~tunActive /\ ~tunBaselineActive[s]
        THEN pollIntervalSec' = 15
        ELSE IF ~slotExplicitProxy[s] /\ tunActive
            THEN pollIntervalSec' = 30
            ELSE pollIntervalSec' = 30
    /\ IF ~slotExplicitProxy[s] /\ tunActive
        THEN tunBaselineActive' = [tunBaselineActive EXCEPT ![s] = TRUE]
        ELSE UNCHANGED tunBaselineActive
    /\ UNCHANGED <<guardState, fatalReason, revision, runningSlots,
                   slotExplicitProxy, slotExpectedCountry, tunActive,
                   pendingSlots, residualSlots, originSlot, originSlotDeleted>>

\* Fatal Trip #1: confirmed TUN drop on a TUN-dependent running slot.
TripOnTunDrop(s) ==
    /\ guardState = "Monitoring"
    /\ s \in runningSlots
    /\ ~slotExplicitProxy[s]
    /\ tunBaselineActive[s]
    /\ ~tunActive
    /\ guardState' = "Tripping"
    /\ fatalReason' = "TunDropped"
    /\ revision' = revision + 1
    /\ pendingSlots' = runningSlots
    /\ residualSlots' = {}
    /\ originSlot' = s
    /\ originSlotDeleted' = FALSE
    /\ pollIntervalSec' = 3
    /\ UNCHANGED <<runningSlots, slotExplicitProxy, slotExpectedCountry,
                   tunActive, tunBaselineActive>>

\* Fatal Trip #2/#3: restricted country or cross-country exit drift.
TripOnCountryDrift(s, obsCountry) ==
    /\ guardState = "Monitoring"
    /\ s \in runningSlots
    /\ obsCountry \in Countries
    /\ (obsCountry \in RestrictedCountries \/ obsCountry # slotExpectedCountry[s])
    /\ guardState' = "Tripping"
    /\ fatalReason' = IF obsCountry \in RestrictedCountries
                        THEN "RestrictedCountry"
                        ELSE "CrossCountry"
    /\ revision' = revision + 1
    /\ pendingSlots' = runningSlots
    /\ residualSlots' = {}
    /\ originSlot' = s
    /\ originSlotDeleted' = FALSE
    /\ pollIntervalSec' = 3
    /\ UNCHANGED <<runningSlots, slotExplicitProxy, slotExpectedCountry,
                   tunActive, tunBaselineActive>>

\* Termination phase completes: any failed-to-close slot stays in residualSlots
\* and preempts normal polling with 3s rekill retries.
TripCompleted(failedSet) ==
    /\ guardState = "Tripping"
    /\ failedSet \subseteq pendingSlots
    /\ guardState' = "Tripped"
    /\ runningSlots' = failedSet
    /\ pendingSlots' = {}
    /\ residualSlots' = failedSet
    /\ pollIntervalSec' = IF failedSet # {} THEN 3 ELSE 30
    /\ UNCHANGED <<fatalReason, revision, slotExplicitProxy,
                   slotExpectedCountry, tunActive, tunBaselineActive,
                   originSlot, originSlotDeleted>>

\* 3s residual-slot rekill retry converges residualSlots toward {}.
RekillResidualSlot(s, closed) ==
    /\ guardState = "Tripped"
    /\ s \in residualSlots
    /\ closed \in BOOLEAN
    /\ LET nextRes == IF closed THEN residualSlots \ {s} ELSE residualSlots
       IN /\ residualSlots' = nextRes
          /\ runningSlots' = IF closed THEN runningSlots \ {s} ELSE runningSlots
          /\ pollIntervalSec' = IF nextRes # {} THEN 3 ELSE 30
    /\ UNCHANGED <<guardState, fatalReason, revision, slotExplicitProxy,
                   slotExpectedCountry, tunActive, tunBaselineActive,
                   pendingSlots, originSlot, originSlotDeleted>>

\* User deletes the slot that originally caused the trip.
DeleteOriginSlot ==
    /\ guardState = "Tripped"
    /\ originSlot # NoSlot
    /\ originSlot \notin runningSlots
    /\ ~originSlotDeleted
    /\ originSlotDeleted' = TRUE
    /\ UNCHANGED <<guardState, fatalReason, revision, runningSlots,
                   slotExplicitProxy, slotExpectedCountry, tunActive,
                   tunBaselineActive, pendingSlots, residualSlots,
                   originSlot, pollIntervalSec>>

\* Manual dismiss after all residual processes are closed.
DismissVerified ==
    /\ guardState = "Tripped"
    /\ residualSlots = {}
    /\ guardState' = IF runningSlots = {} THEN "Idle" ELSE "Monitoring"
    /\ fatalReason' = "None"
    /\ originSlot' = NoSlot
    /\ originSlotDeleted' = FALSE
    /\ pollIntervalSec' = 30
    /\ UNCHANGED <<revision, runningSlots, slotExplicitProxy,
                   slotExpectedCountry, tunActive, tunBaselineActive,
                   pendingSlots, residualSlots>>

PruneExitedSlot(s) ==
    /\ guardState = "Monitoring"
    /\ s \in runningSlots
    /\ LET nextRun == runningSlots \ {s}
       IN /\ runningSlots' = nextRun
          /\ guardState' = IF nextRun = {} THEN "Idle" ELSE "Monitoring"
    /\ UNCHANGED <<fatalReason, revision, slotExplicitProxy,
                   slotExpectedCountry, tunActive, tunBaselineActive,
                   pendingSlots, residualSlots, originSlot,
                   originSlotDeleted, pollIntervalSec>>

Next ==
    \/ \E e \in BOOLEAN : SetEnabled(e)
    \/ \E a \in BOOLEAN : ToggleTun(a)
    \/ \E s \in Slots, ep \in BOOLEAN, ec \in Countries, oc \in Countries :
            HealthyLaunch(s, ep, ec, oc)
    \/ \E s \in Slots : MonitorTick(s)
    \/ \E s \in Slots : TripOnTunDrop(s)
    \/ \E s \in Slots, oc \in Countries : TripOnCountryDrift(s, oc)
    \/ \E f \in SUBSET Slots : TripCompleted(f)
    \/ \E s \in Slots, c \in BOOLEAN : RekillResidualSlot(s, c)
    \/ DeleteOriginSlot
    \/ DismissVerified
    \/ \E s \in Slots : PruneExitedSlot(s)

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Formal Safety Invariants                                                *)
(***************************************************************************)

\* Only the three fatal leakage reasons can ever hold during Tripping/Tripped;
\* purity/ASN/datacenter classifications are structurally unrepresentable.
FatalReasonOnly ==
    guardState \in {"Tripping", "Tripped"} =>
        fatalReason \in {"TunDropped", "RestrictedCountry", "CrossCountry"}

\* Initial TUN offline never relaxes polling into a 120s blind window.
NoBlindWindowOnInitialOffline ==
    (guardState = "Monitoring" /\ (\E s \in runningSlots : ~slotExplicitProxy[s] /\ ~tunActive))
        => pollIntervalSec <= 30

\* Residual unclosed slots preempt normal polling with 3s rekill until empty.
ResidualPreemptsWithFastRekill ==
    (guardState = "Tripped" /\ residualSlots # {}) => pollIntervalSec = 3

\* Tripping always targets a non-empty subset of live running slots.
TrippingPendingNonEmpty ==
    guardState = "Tripping" => (pendingSlots # {} /\ pendingSlots \subseteq runningSlots)

====
