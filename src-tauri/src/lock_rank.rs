// [INPUT]: 当前线程持锁层级声明（CleanerWrite/CleanerQuota、Browser 车道 SlotGate/BrowserGate/Leaf、Orchestrator 车道 OrchestrateLock/ImmediateDbTx）。
// [OUTPUT]: `!Send` 零发布开销锁序守卫 `LockRankGuard` 与 `LockLayer` 枚举；在 debug/test 构建中通过线程局部栈强校验双车道单调递增与零交叉嵌套，发布非测试构建编译为零字节空操作。
// [POS]: 全仓并发锁序不变量的运行期（debug/test）与编译期（!Send 防跨 .await 持锁）底座。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use std::marker::PhantomData;

#[cfg(any(debug_assertions, test))]
use std::cell::RefCell;

/// Dual-lane lock hierarchy:
/// - `L0` (Shared root): `CleanerWrite` / `CleanerQuota`
/// - Browser lane:       `SlotGate (L1B)` -> `BrowserGate (L2B)` -> `Leaf (L3)`
/// - Orchestrator lane:  `OrchestrateLock (L1O)` -> `ImmediateDbTx (L2O)`
///
/// Invariants enforced in `#[cfg(any(debug_assertions, test))]`:
/// 1. Same-thread acquisitions must be strictly increasing in rank (with shared
///    `CleanerQuota` reader re-entry explicitly permitted).
/// 2. Browser lane (`SlotGate`/`BrowserGate`/`Leaf`) and Orchestrator lane
///    (`OrchestrateLock`/`ImmediateDbTx`) must NEVER nest in either direction.
/// 3. `LockRankGuard` is `!Send` + `!Sync` in ALL builds (including release),
///    preventing thread-bound locks from being held across `.await` points.
///
/// Wave 1B note: before wiring `SlotGate`/`BrowserGate` into `browser/workspaces.rs`,
/// decouple `workspaces::transition` / `delete_saved` so `SlotGate`/`BrowserGate` are
/// released across the CLI `action` closure (which acquires `OrchestrateLock` + `ImmediateDbTx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LockLayer {
    CleanerWrite,
    CleanerQuota,
    #[allow(dead_code)]
    SlotGate,
    #[allow(dead_code)]
    BrowserGate,
    #[allow(dead_code)]
    Leaf,
    OrchestrateLock,
    ImmediateDbTx,
}

#[cfg(any(debug_assertions, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LockLane {
    Shared,
    Browser,
    Orchestrator,
}

#[cfg(any(debug_assertions, test))]
impl LockLayer {
    const fn lane(self) -> LockLane {
        match self {
            Self::CleanerWrite | Self::CleanerQuota => LockLane::Shared,
            Self::SlotGate | Self::BrowserGate | Self::Leaf => LockLane::Browser,
            Self::OrchestrateLock | Self::ImmediateDbTx => LockLane::Orchestrator,
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::CleanerWrite | Self::CleanerQuota => 0,
            Self::SlotGate | Self::OrchestrateLock => 1,
            Self::BrowserGate | Self::ImmediateDbTx => 2,
            Self::Leaf => 3,
        }
    }
}

#[cfg(any(debug_assertions, test))]
thread_local! {
    static LOCK_STACK: RefCell<Vec<LockLayer>> = const { RefCell::new(Vec::new()) };
}

/// Thread-bound (`!Send`, `!Sync`) RAII guard tracking lock rank on the active thread.
/// In release non-test builds this struct is zero-sized and compiles down to nothing.
#[must_use = "LockRankGuard must be held for the lifetime of its underlying lock"]
pub(crate) struct LockRankGuard {
    #[cfg(any(debug_assertions, test))]
    layer: LockLayer,
    _not_send_or_sync: PhantomData<*const ()>,
}

/// Validates lock ordering on the current thread and pushes `layer` onto the
/// thread-local lock stack (debug/test only; no-op in release non-test builds).
pub(crate) fn acquire(layer: LockLayer) -> LockRankGuard {
    #[cfg(any(debug_assertions, test))]
    {
        LOCK_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            let next_lane = layer.lane();
            let next_rank = layer.rank();
            for &held in stack.iter() {
                if held == LockLayer::CleanerQuota && layer == LockLayer::CleanerQuota {
                    continue;
                }
                let held_lane = held.lane();
                if held_lane != LockLane::Shared
                    && next_lane != LockLane::Shared
                    && held_lane != next_lane
                {
                    panic!(
                        "LockRank cross-lane violation: cannot acquire {layer:?} while holding {held:?} (stack: {stack:?})"
                    );
                }
                let held_rank = held.rank();
                if next_rank <= held_rank {
                    panic!(
                        "LockRank order violation: cannot acquire {layer:?} (L{next_rank}) while holding {held:?} (L{held_rank}) (stack: {stack:?})"
                    );
                }
            }
            stack.push(layer);
        });
        LockRankGuard {
            layer,
            _not_send_or_sync: PhantomData,
        }
    }
    #[cfg(not(any(debug_assertions, test)))]
    {
        let _ = layer;
        LockRankGuard {
            _not_send_or_sync: PhantomData,
        }
    }
}

/// Pops the most recent matching `layer` if present on the current thread's stack.
/// Used exclusively when ownership of an acquired `CleanerQuotaGuard` is transferred
/// across a manual `std::mem::forget` boundary (e.g., `online.rs::grant_door`).
pub(crate) fn pop_if_held(layer: LockLayer) {
    #[cfg(any(debug_assertions, test))]
    {
        LOCK_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            if let Some(pos) = stack.iter().rposition(|&held| held == layer) {
                stack.remove(pos);
            }
        });
    }
    #[cfg(not(any(debug_assertions, test)))]
    {
        let _ = layer;
    }
}

#[cfg(any(debug_assertions, test))]
impl Drop for LockRankGuard {
    fn drop(&mut self) {
        LOCK_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            if let Some(pos) = stack.iter().rposition(|&held| held == self.layer) {
                stack.remove(pos);
            } else if !std::thread::panicking() {
                panic!(
                    "LockRank stack corrupted: attempted to release {:?} not present in {:?}",
                    self.layer, *stack
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack_snapshot() -> Vec<LockLayer> {
        LOCK_STACK.with(|cell| cell.borrow().clone())
    }

    #[test]
    fn valid_browser_lane_order_passes() {
        assert!(stack_snapshot().is_empty());
        {
            let _w = acquire(LockLayer::CleanerWrite);
            let _s = acquire(LockLayer::SlotGate);
            let _b = acquire(LockLayer::BrowserGate);
            let _l = acquire(LockLayer::Leaf);
            assert_eq!(
                stack_snapshot(),
                vec![
                    LockLayer::CleanerWrite,
                    LockLayer::SlotGate,
                    LockLayer::BrowserGate,
                    LockLayer::Leaf,
                ]
            );
        }
        assert!(stack_snapshot().is_empty());
        {
            let _q = acquire(LockLayer::CleanerQuota);
            let _s = acquire(LockLayer::SlotGate);
            let _b = acquire(LockLayer::BrowserGate);
            let _l = acquire(LockLayer::Leaf);
        }
        assert!(stack_snapshot().is_empty());
    }

    #[test]
    fn valid_orchestrator_lane_order_passes() {
        assert!(stack_snapshot().is_empty());
        {
            let _w = acquire(LockLayer::CleanerWrite);
            let _o = acquire(LockLayer::OrchestrateLock);
            let _tx = acquire(LockLayer::ImmediateDbTx);
            assert_eq!(
                stack_snapshot(),
                vec![
                    LockLayer::CleanerWrite,
                    LockLayer::OrchestrateLock,
                    LockLayer::ImmediateDbTx,
                ]
            );
        }
        assert!(stack_snapshot().is_empty());
        {
            let _q = acquire(LockLayer::CleanerQuota);
            let _tx = acquire(LockLayer::ImmediateDbTx);
        }
        assert!(stack_snapshot().is_empty());
        {
            let _tx = acquire(LockLayer::ImmediateDbTx);
        }
        assert!(stack_snapshot().is_empty());
    }

    #[test]
    fn sibling_cleaner_quota_reentry_and_fifo_drop_passes() {
        let q1 = acquire(LockLayer::CleanerQuota);
        let q2 = acquire(LockLayer::CleanerQuota);
        assert_eq!(
            stack_snapshot(),
            vec![LockLayer::CleanerQuota, LockLayer::CleanerQuota]
        );
        drop(q1);
        assert_eq!(stack_snapshot(), vec![LockLayer::CleanerQuota]);
        drop(q2);
        assert!(stack_snapshot().is_empty());
        let _w = acquire(LockLayer::CleanerWrite);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn abba_inversion_browser_gate_then_slot_gate_panics() {
        let _b = acquire(LockLayer::BrowserGate);
        let _s = acquire(LockLayer::SlotGate);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn abba_inversion_leaf_then_browser_gate_panics() {
        let _l = acquire(LockLayer::Leaf);
        let _b = acquire(LockLayer::BrowserGate);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn abba_inversion_immediate_db_tx_then_orchestrate_lock_panics() {
        let _tx = acquire(LockLayer::ImmediateDbTx);
        let _o = acquire(LockLayer::OrchestrateLock);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn inversion_orchestrate_lock_then_cleaner_write_panics() {
        let _o = acquire(LockLayer::OrchestrateLock);
        let _w = acquire(LockLayer::CleanerWrite);
    }

    #[test]
    #[should_panic(expected = "LockRank cross-lane violation")]
    fn cross_lane_slot_gate_then_orchestrate_lock_panics() {
        let _s = acquire(LockLayer::SlotGate);
        let _o = acquire(LockLayer::OrchestrateLock);
    }

    #[test]
    #[should_panic(expected = "LockRank cross-lane violation")]
    fn cross_lane_browser_gate_then_orchestrate_lock_panics() {
        let _b = acquire(LockLayer::BrowserGate);
        let _o = acquire(LockLayer::OrchestrateLock);
    }

    #[test]
    #[should_panic(expected = "LockRank cross-lane violation")]
    fn cross_lane_orchestrate_lock_then_slot_gate_panics() {
        let _o = acquire(LockLayer::OrchestrateLock);
        let _s = acquire(LockLayer::SlotGate);
    }

    #[test]
    #[should_panic(expected = "LockRank cross-lane violation")]
    fn cross_lane_orchestrate_lock_then_browser_gate_panics() {
        let _o = acquire(LockLayer::OrchestrateLock);
        let _b = acquire(LockLayer::BrowserGate);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn reentry_orchestrate_lock_panics() {
        let _o1 = acquire(LockLayer::OrchestrateLock);
        let _o2 = acquire(LockLayer::OrchestrateLock);
    }

    #[test]
    #[should_panic(expected = "LockRank order violation")]
    fn reentry_immediate_db_tx_panics() {
        let _tx1 = acquire(LockLayer::ImmediateDbTx);
        let _tx2 = acquire(LockLayer::ImmediateDbTx);
    }

    #[test]
    fn cleaner_write_guard_releases_atomic_bit_on_rank_panic() {
        let cleaner = crate::cleaner::Cleaner::default();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _o = acquire(LockLayer::OrchestrateLock);
            let _w = cleaner.acquire_write().unwrap();
        }));
        assert!(caught.is_err(), "L1O -> L0 must panic");
        assert!(stack_snapshot().is_empty(), "stack must unwind cleanly");
        // Atomic writer bit must have been released during unwind.
        let _w2 = cleaner.acquire_write().expect("writer bit leaked after panic");
    }
}
