---- MODULE VaultSwitchAndSlotLease ----
(***************************************************************************)
(* Formal TLA+ model for Claude-Local dual-lane lock ordering,             *)
(* five-stage SwitchTx Typestate protocol, and isolated cli-slots leases.  *)
(*                                                                         *)
(* Source mapping:                                                         *)
(*   - src-tauri/src/lock_rank.rs (LockLayer, LockRankGuard)               *)
(*   - src-tauri/src/identities/switch_tx.rs (SwitchTx<'a, S>)             *)
(*   - src-tauri/src/identities/database.rs (ImmediateWriteTx)             *)
(*   - src-tauri/src/identities/orchestrator/slots.rs (cli-slots leases)   *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Threads,        \* e.g. {"t1", "t2"}
    Accounts,       \* e.g. {"a1", "a2"}
    Slots,          \* e.g. {"s1", "s2"}
    Proxies         \* e.g. {"p1", "p2"}

ASSUME Threads # {} /\ Accounts # {} /\ Slots # {} /\ Proxies # {}

NoneAccount == "NONE_ACCOUNT"
NoneProxy   == "NONE_PROXY"
NoThread    == "NONE_THREAD"

Locks == {
    "CleanerWrite",     \* L0 Shared
    "CleanerQuota",     \* L0 Shared (re-entrant reader)
    "SlotGate",         \* L1B Browser lane
    "BrowserGate",      \* L2B Browser lane
    "Leaf",             \* L3 Browser lane
    "OrchestrateLock",  \* L1O Orchestrator lane
    "ImmediateDbTx"     \* L2O Orchestrator lane
}

LockLane(l) ==
    CASE l \in {"CleanerWrite", "CleanerQuota"}       -> "Shared"
      [] l \in {"SlotGate", "BrowserGate", "Leaf"}    -> "Browser"
      [] l \in {"OrchestrateLock", "ImmediateDbTx"}   -> "Orchestrator"

LockRank(l) ==
    CASE l \in {"CleanerWrite", "CleanerQuota"}       -> 0
      [] l \in {"SlotGate", "OrchestrateLock"}        -> 1
      [] l \in {"BrowserGate", "ImmediateDbTx"}       -> 2
      [] l = "Leaf"                                   -> 3

TxStages == {
    "Idle",
    "PreflightChecked",
    "BaselinePersisted",
    "OutgoingArchived",
    "WorkspaceMutated",
    "Committed"
}

VARIABLES
    lockStack,          \* [Threads -> Seq(Locks)]
    lockHolder,         \* [Locks \ {"CleanerQuota"} -> Threads \cup {NoThread}]
    quotaReaders,       \* [Threads -> Nat]
    txOwner,            \* Threads \cup {NoThread}
    txStage,            \* TxStages
    activeAccount,      \* Accounts
    targetAccount,      \* Accounts \cup {NoneAccount}
    persistedBaseline,  \* Proxies \cup {NoneProxy}
    workspaceProxy,     \* Proxies \cup {NoneProxy}
    settingsMutated,    \* BOOLEAN
    slotLease,          \* [Slots -> Accounts \cup {NoneAccount}]
    slotRunner          \* [Slots -> SUBSET Threads]

vars == <<
    lockStack, lockHolder, quotaReaders, txOwner, txStage,
    activeAccount, targetAccount, persistedBaseline, workspaceProxy,
    settingsMutated, slotLease, slotRunner
>>

HeldLocks(t) == { lockStack[t][i] : i \in 1..Len(lockStack[t]) }

CanAcquireRank(t, l) ==
    \A held \in HeldLocks(t) :
        (held = "CleanerQuota" /\ l = "CleanerQuota")
        \/ (
            /\ ~(LockLane(held) # "Shared" /\ LockLane(l) # "Shared" /\ LockLane(held) # LockLane(l))
            /\ LockRank(l) > LockRank(held)
           )

LockAvailable(t, l) ==
    IF l = "CleanerQuota"
        THEN lockHolder["CleanerWrite"] = NoThread
    ELSE IF l = "CleanerWrite"
        THEN lockHolder["CleanerWrite"] = NoThread /\ (\A u \in Threads : quotaReaders[u] = 0)
    ELSE
        lockHolder[l] = NoThread

TypeOK ==
    /\ lockStack \in [Threads -> Seq(Locks)]
    /\ lockHolder \in [Locks \ {"CleanerQuota"} -> Threads \cup {NoThread}]
    /\ quotaReaders \in [Threads -> Nat]
    /\ txOwner \in Threads \cup {NoThread}
    /\ txStage \in TxStages
    /\ activeAccount \in Accounts
    /\ targetAccount \in Accounts \cup {NoneAccount}
    /\ persistedBaseline \in Proxies \cup {NoneProxy}
    /\ workspaceProxy \in Proxies \cup {NoneProxy}
    /\ settingsMutated \in BOOLEAN
    /\ slotLease \in [Slots -> Accounts \cup {NoneAccount}]
    /\ slotRunner \in [Slots -> SUBSET Threads]

Init ==
    /\ lockStack = [t \in Threads |-> <<>>]
    /\ lockHolder = [l \in (Locks \ {"CleanerQuota"}) |-> NoThread]
    /\ quotaReaders = [t \in Threads |-> 0]
    /\ txOwner = NoThread
    /\ txStage = "Idle"
    /\ activeAccount \in Accounts
    /\ targetAccount = NoneAccount
    /\ persistedBaseline = NoneProxy
    /\ workspaceProxy \in Proxies
    /\ settingsMutated = FALSE
    /\ slotLease = [s \in Slots |-> NoneAccount]
    /\ slotRunner = [s \in Slots |-> {}]

AcquireLock(t, l) ==
    /\ l \in Locks
    /\ CanAcquireRank(t, l)
    /\ LockAvailable(t, l)
    /\ IF l = "CleanerQuota"
        THEN /\ quotaReaders' = [quotaReaders EXCEPT ![t] = @ + 1]
             /\ UNCHANGED lockHolder
        ELSE /\ lockHolder' = [lockHolder EXCEPT ![l] = t]
             /\ UNCHANGED quotaReaders
    /\ lockStack' = [lockStack EXCEPT ![t] = Append(@, l)]
    /\ UNCHANGED <<txOwner, txStage, activeAccount, targetAccount,
                   persistedBaseline, workspaceProxy, settingsMutated,
                   slotLease, slotRunner>>

ReleaseTopLock(t) ==
    /\ Len(lockStack[t]) > 0
    /\ LET top == lockStack[t][Len(lockStack[t])]
       IN /\ ~(t = txOwner /\ txStage \notin {"Idle", "Committed"} /\ top = "CleanerWrite")
          /\ lockStack' = [lockStack EXCEPT ![t] = SubSeq(@, 1, Len(@) - 1)]
          /\ IF top = "CleanerQuota"
                THEN /\ quotaReaders' = [quotaReaders EXCEPT ![t] = @ - 1]
                     /\ UNCHANGED lockHolder
                ELSE /\ lockHolder' = [lockHolder EXCEPT ![top] = NoThread]
                     /\ UNCHANGED quotaReaders
    /\ UNCHANGED <<txOwner, txStage, activeAccount, targetAccount,
                   persistedBaseline, workspaceProxy, settingsMutated,
                   slotLease, slotRunner>>

SwitchPreflight(t, target) ==
    /\ txStage \in {"Idle", "Committed"}
    /\ "CleanerWrite" \in HeldLocks(t)
    /\ target \in Accounts /\ target # activeAccount
    /\ \A s \in Slots : slotLease[s] # target
    /\ txOwner' = t
    /\ txStage' = "PreflightChecked"
    /\ targetAccount' = target
    /\ settingsMutated' = FALSE
    /\ persistedBaseline' = NoneProxy
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, activeAccount,
                   workspaceProxy, slotLease, slotRunner>>

SwitchPersistBaseline(t) ==
    /\ txOwner = t
    /\ txStage = "PreflightChecked"
    /\ "ImmediateDbTx" \in HeldLocks(t)
    /\ persistedBaseline' = workspaceProxy
    /\ txStage' = "BaselinePersisted"
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, txOwner,
                   activeAccount, targetAccount, workspaceProxy,
                   settingsMutated, slotLease, slotRunner>>

SwitchArchiveOutgoing(t) ==
    /\ txOwner = t
    /\ txStage = "BaselinePersisted"
    /\ persistedBaseline # NoneProxy
    /\ txStage' = "OutgoingArchived"
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, txOwner,
                   activeAccount, targetAccount, persistedBaseline,
                   workspaceProxy, settingsMutated, slotLease, slotRunner>>

SwitchMutateWorkspace(t, nextProxy) ==
    /\ txOwner = t
    /\ txStage = "OutgoingArchived"
    /\ nextProxy \in Proxies
    /\ persistedBaseline # NoneProxy
    /\ settingsMutated' = TRUE
    /\ workspaceProxy' = nextProxy
    /\ txStage' = "WorkspaceMutated"
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, txOwner,
                   activeAccount, targetAccount, persistedBaseline,
                   slotLease, slotRunner>>

SwitchCommit(t) ==
    /\ txOwner = t
    /\ txStage = "WorkspaceMutated"
    /\ "ImmediateDbTx" \in HeldLocks(t)
    /\ activeAccount' = targetAccount
    /\ targetAccount' = NoneAccount
    /\ txStage' = "Committed"
    /\ txOwner' = NoThread
    /\ settingsMutated' = FALSE
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders,
                   persistedBaseline, workspaceProxy, slotLease, slotRunner>>

SwitchRollback(t) ==
    /\ txOwner = t
    /\ txStage \in {"PreflightChecked", "BaselinePersisted", "OutgoingArchived", "WorkspaceMutated"}
    /\ IF settingsMutated /\ persistedBaseline # NoneProxy
        THEN workspaceProxy' = persistedBaseline
        ELSE UNCHANGED workspaceProxy
    /\ txStage' = "Idle"
    /\ txOwner' = NoThread
    /\ targetAccount' = NoneAccount
    /\ persistedBaseline' = NoneProxy
    /\ settingsMutated' = FALSE
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, activeAccount,
                   slotLease, slotRunner>>

AcquireSlotLease(t, s, a) ==
    /\ "OrchestrateLock" \in HeldLocks(t)
    /\ s \in Slots /\ a \in Accounts
    /\ a # activeAccount /\ a # targetAccount
    /\ slotLease[s] = NoneAccount
    /\ slotRunner[s] = {}
    /\ \A other \in Slots : slotLease[other] # a
    /\ slotLease' = [slotLease EXCEPT ![s] = a]
    /\ slotRunner' = [slotRunner EXCEPT ![s] = {t}]
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, txOwner, txStage,
                   activeAccount, targetAccount, persistedBaseline,
                   workspaceProxy, settingsMutated>>

ReleaseSlotLease(t, s) ==
    /\ "OrchestrateLock" \in HeldLocks(t)
    /\ s \in Slots
    /\ t \in slotRunner[s]
    /\ slotLease' = [slotLease EXCEPT ![s] = NoneAccount]
    /\ slotRunner' = [slotRunner EXCEPT ![s] = {}]
    /\ UNCHANGED <<lockStack, lockHolder, quotaReaders, txOwner, txStage,
                   activeAccount, targetAccount, persistedBaseline,
                   workspaceProxy, settingsMutated>>

Next ==
    \/ \E t \in Threads, l \in Locks : AcquireLock(t, l)
    \/ \E t \in Threads : ReleaseTopLock(t)
    \/ \E t \in Threads, a \in Accounts : SwitchPreflight(t, a)
    \/ \E t \in Threads : SwitchPersistBaseline(t)
    \/ \E t \in Threads : SwitchArchiveOutgoing(t)
    \/ \E t \in Threads, p \in Proxies : SwitchMutateWorkspace(t, p)
    \/ \E t \in Threads : SwitchCommit(t)
    \/ \E t \in Threads : SwitchRollback(t)
    \/ \E t \in Threads, s \in Slots, a \in Accounts : AcquireSlotLease(t, s, a)
    \/ \E t \in Threads, s \in Slots : ReleaseSlotLease(t, s)

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Formal Safety Invariants                                                *)
(***************************************************************************)

\* Lock-rank partial order + zero Browser<->Orchestrator cross-lane nesting
\* guarantees an acyclic lock-acquisition DAG (freedom from AB-BA deadlock).
NoDeadlock ==
    \A t \in Threads :
        \A i, j \in 1..Len(lockStack[t]) :
            i < j =>
                LET a == lockStack[t][i]
                    b == lockStack[t][j]
                IN (a = "CleanerQuota" /\ b = "CleanerQuota")
                   \/ (
                        /\ ~(LockLane(a) # "Shared" /\ LockLane(b) # "Shared" /\ LockLane(a) # LockLane(b))
                        /\ LockRank(a) < LockRank(b)
                      )

\* SwitchTx Typestate invariant: live ~/.claude/settings(.local).json is NEVER
\* mutated before state.proxy_baseline has been durably persisted in SQLite.
NoProxyBaselinePollution ==
    settingsMutated => (persistedBaseline # NoneProxy /\ txStage = "WorkspaceMutated")

\* Isolated cli-slots lease mutual exclusion & active-account disjointness.
NoConcurrentSlotConflict ==
    /\ \A s \in Slots :
        /\ Cardinality(slotRunner[s]) <= 1
        /\ (slotRunner[s] # {} => slotLease[s] # NoneAccount)
        /\ slotLease[s] # activeAccount
    /\ \A s1, s2 \in Slots :
        (s1 # s2 /\ slotLease[s1] # NoneAccount) => slotLease[s1] # slotLease[s2]

====
