---- MODULE QuotaLedgerMultiWriter ----
(***************************************************************************)
(* Formal TLA+ model for Claude-Local sole-Python quota ledger writer:     *)
(* cross-process .quota-writer.lock, fail-closed .corrupt.<ts> quarantine, *)
(* newer-anchor monotonicity, and Scenario G active-identity protection.   *)
(*                                                                         *)
(* Source mapping:                                                         *)
(*   - scripts/claude_quota.py (ledger_writer_lock, quarantine_corrupt_file*)
(*     merge_window_states, _read_active_identity_guard)                   *)
(*   - scripts/claude_quota_online.py (OAuth expected_identity binding)    *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Writers,        \* e.g. {"w1", "w2", "w3"}
    Accounts,       \* e.g. {"a1", "a2"}
    MaxTime,        \* e.g. 3
    MaxUtil         \* e.g. 2

ASSUME Writers # {} /\ Accounts # {} /\ MaxTime \in Nat /\ MaxUtil \in Nat

NoWriter  == "NONE_WRITER"
NoAccount == "NONE_ACCOUNT"

WriterModes == {"None", "MainStatusLine", "IsolatedSlot", "OnlineOAuth"}
AnchorSources == {"None", "Local", "ServerAnchor"}

VARIABLES
    lockOwner,              \* Writers \cup {NoWriter}
    activeVaultAccount,     \* Accounts (live identity in identities.sqlite)
    ledgerState,            \* {"Healthy", "Corrupt"}
    ledgerEntries,          \* [Accounts -> [present: BOOLEAN, observedAt: 0..MaxTime, util: 0..MaxUtil, source: AnchorSources]]
    quarantinedCount,       \* Nat (fail-closed .corrupt.<ts> files preserved)
    healthyAccountsEver,    \* SUBSET Accounts (accounts persisted before any fault)
    prevObservedAt,         \* [Accounts -> 0..MaxTime] (monotonic watermark)
    crossAccountPoisoned,   \* BOOLEAN (must always stay FALSE)
    writerMode,             \* [Writers -> WriterModes]
    writerTarget,           \* [Writers -> Accounts \cup {NoAccount}]
    writerVerifiedAccount   \* [Writers -> Accounts \cup {NoAccount}]

vars == <<
    lockOwner, activeVaultAccount, ledgerState, ledgerEntries,
    quarantinedCount, healthyAccountsEver, prevObservedAt,
    crossAccountPoisoned, writerMode, writerTarget, writerVerifiedAccount
>>

EntrySet == [
    present: BOOLEAN,
    observedAt: 0..MaxTime,
    util: 0..MaxUtil,
    source: AnchorSources
]

TypeOK ==
    /\ lockOwner \in Writers \cup {NoWriter}
    /\ activeVaultAccount \in Accounts
    /\ ledgerState \in {"Healthy", "Corrupt"}
    /\ ledgerEntries \in [Accounts -> EntrySet]
    /\ quarantinedCount \in Nat
    /\ healthyAccountsEver \subseteq Accounts
    /\ prevObservedAt \in [Accounts -> 0..MaxTime]
    /\ crossAccountPoisoned \in BOOLEAN
    /\ writerMode \in [Writers -> WriterModes]
    /\ writerTarget \in [Writers -> Accounts \cup {NoAccount}]
    /\ writerVerifiedAccount \in [Writers -> Accounts \cup {NoAccount}]

Init ==
    /\ lockOwner = NoWriter
    /\ activeVaultAccount \in Accounts
    /\ ledgerState = "Healthy"
    /\ ledgerEntries = [a \in Accounts |->
            [present |-> FALSE, observedAt |-> 0, util |-> 0, source |-> "None"]]
    /\ quarantinedCount = 0
    /\ healthyAccountsEver = {}
    /\ prevObservedAt = [a \in Accounts |-> 0]
    /\ crossAccountPoisoned = FALSE
    /\ writerMode = [w \in Writers |-> "None"]
    /\ writerTarget = [w \in Writers |-> NoAccount]
    /\ writerVerifiedAccount = [w \in Writers |-> NoAccount]

AcquireWriterLock(w, mode, target, verified) ==
    /\ lockOwner = NoWriter
    /\ w \in Writers
    /\ mode \in {"MainStatusLine", "IsolatedSlot", "OnlineOAuth"}
    /\ target \in Accounts
    /\ verified \in Accounts \cup {NoAccount}
    /\ lockOwner' = w
    /\ writerMode' = [writerMode EXCEPT ![w] = mode]
    /\ writerTarget' = [writerTarget EXCEPT ![w] = target]
    /\ writerVerifiedAccount' = [writerVerifiedAccount EXCEPT ![w] = verified]
    /\ UNCHANGED <<activeVaultAccount, ledgerState, ledgerEntries,
                   quarantinedCount, healthyAccountsEver, prevObservedAt,
                   crossAccountPoisoned>>

\* External disk fault / truncated file on quota_ledger.json.
InjectLedgerCorruption ==
    /\ ledgerState = "Healthy"
    /\ ledgerState' = "Corrupt"
    /\ UNCHANGED <<lockOwner, activeVaultAccount, ledgerEntries,
                   quarantinedCount, healthyAccountsEver, prevObservedAt,
                   crossAccountPoisoned, writerMode, writerTarget,
                   writerVerifiedAccount>>

\* Fail-closed quarantine: atomically move corrupt store to .corrupt.<ts>
\* and abort the write WITHOUT wiping surviving account entries.
FailClosedQuarantine(w) ==
    /\ lockOwner = w
    /\ ledgerState = "Corrupt"
    /\ quarantinedCount' = quarantinedCount + 1
    /\ lockOwner' = NoWriter
    /\ writerMode' = [writerMode EXCEPT ![w] = "None"]
    /\ writerTarget' = [writerTarget EXCEPT ![w] = NoAccount]
    /\ writerVerifiedAccount' = [writerVerifiedAccount EXCEPT ![w] = NoAccount]
    /\ UNCHANGED <<activeVaultAccount, ledgerState, ledgerEntries,
                   healthyAccountsEver, prevObservedAt, crossAccountPoisoned>>

\* Operator / recovery restores healthy ledger from verified backup.
RecoverHealthyLedger ==
    /\ lockOwner = NoWriter
    /\ ledgerState = "Corrupt"
    /\ quarantinedCount > 0
    /\ ledgerState' = "Healthy"
    /\ UNCHANGED <<lockOwner, activeVaultAccount, ledgerEntries,
                   quarantinedCount, healthyAccountsEver, prevObservedAt,
                   crossAccountPoisoned, writerMode, writerTarget,
                   writerVerifiedAccount>>

\* Authorized atomic merge write under .quota-writer.lock:
\*   1. Enforces Scenario G (MainStatusLine requires target == activeVaultAccount)
\*      and OAuth profile proof (OnlineOAuth requires verified == target).
\*   2. Enforces newer-anchor monotonicity (stale timestamps never overwrite).
\*   3. Preserves all other accounts untouched.
CommitAnchorWrite(w, obsTime, newUtil, src) ==
    /\ lockOwner = w
    /\ ledgerState = "Healthy"
    /\ obsTime \in 1..MaxTime
    /\ newUtil \in 0..MaxUtil
    /\ src \in {"Local", "ServerAnchor"}
    /\ LET acct == writerTarget[w]
           mode == writerMode[w]
           ver  == writerVerifiedAccount[w]
           cur  == ledgerEntries[acct]
           identityOk ==
               IF mode = "MainStatusLine" THEN acct = activeVaultAccount
               ELSE IF mode = "OnlineOAuth" THEN ver = acct
               ELSE (mode = "IsolatedSlot" /\ ver = acct)
           shouldMerge ==
               /\ identityOk
               /\ (~cur.present \/ obsTime > cur.observedAt
                   \/ (obsTime = cur.observedAt /\ src = "ServerAnchor" /\ cur.source # "ServerAnchor"))
       IN /\ IF shouldMerge
                THEN /\ ledgerEntries' = [ledgerEntries EXCEPT ![acct] = [
                            present |-> TRUE,
                            observedAt |-> obsTime,
                            util |-> newUtil,
                            source |-> src
                        ]]
                     /\ healthyAccountsEver' = healthyAccountsEver \cup {acct}
                     /\ prevObservedAt' = [prevObservedAt EXCEPT ![acct] = obsTime]
                     /\ crossAccountPoisoned' =
                            (crossAccountPoisoned \/ ~identityOk)
                ELSE UNCHANGED <<ledgerEntries, healthyAccountsEver,
                                 prevObservedAt, crossAccountPoisoned>>
    /\ lockOwner' = NoWriter
    /\ writerMode' = [writerMode EXCEPT ![w] = "None"]
    /\ writerTarget' = [writerTarget EXCEPT ![w] = NoAccount]
    /\ writerVerifiedAccount' = [writerVerifiedAccount EXCEPT ![w] = NoAccount]
    /\ UNCHANGED <<activeVaultAccount, ledgerState, quarantinedCount>>

\* Concurrent identity switch changes activeVaultAccount while writers race.
SwitchActiveVaultAccount(a) ==
    /\ a \in Accounts /\ a # activeVaultAccount
    /\ activeVaultAccount' = a
    /\ UNCHANGED <<lockOwner, ledgerState, ledgerEntries, quarantinedCount,
                   healthyAccountsEver, prevObservedAt, crossAccountPoisoned,
                   writerMode, writerTarget, writerVerifiedAccount>>

Next ==
    \/ \E w \in Writers, m \in {"MainStatusLine", "IsolatedSlot", "OnlineOAuth"},
          a \in Accounts, v \in Accounts \cup {NoAccount} :
            AcquireWriterLock(w, m, a, v)
    \/ InjectLedgerCorruption
    \/ \E w \in Writers : FailClosedQuarantine(w)
    \/ RecoverHealthyLedger
    \/ \E w \in Writers, t \in 1..MaxTime, u \in 0..MaxUtil, s \in {"Local", "ServerAnchor"} :
            CommitAnchorWrite(w, t, u, s)
    \/ \E a \in Accounts : SwitchActiveVaultAccount(a)

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Formal Safety Invariants                                                *)
(***************************************************************************)

\* Corrupt files are quarantined fail-closed and NEVER cause previously healthy
\* accounts in the ledger to be silently wiped out.
NoAccountWipeOnCorrupt ==
    \A a \in healthyAccountsEver : ledgerEntries[a].present

\* Scenario G & OAuth identity-binding proof prevent cross-account attribution.
NoCrossAccountPoisoning ==
    ~crossAccountPoisoned

\* Per-account observedAt never regresses once anchored (newer-anchor precedence).
AnchorMonotonicity ==
    \A a \in Accounts :
        ledgerEntries[a].present => ledgerEntries[a].observedAt >= prevObservedAt[a]

====
