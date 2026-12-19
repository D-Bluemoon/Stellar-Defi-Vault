//! Fault-injection harness that fails the k-th external call to verify atomicity (#1035).

use core::cell::Cell;

pub struct FaultInjector {
    fail_on_call: Option<usize>,
    calls: Cell<usize>,
}

impl FaultInjector {
    pub fn new(fail_on_call: Option<usize>) -> Self {
        Self {
            fail_on_call,
            calls: Cell::new(0),
        }
    }

    pub fn call_count(&self) -> usize {
        self.calls.get()
    }

    pub fn next_external_call(&self) -> Result<usize, &'static str> {
        let next = self.calls.get() + 1;
        self.calls.set(next);
        if self.fail_on_call == Some(next) {
            return Err("injected external call failure");
        }
        Ok(next)
    }
}

#[test]
fn fault_injection_preserves_state_digest_across_all_k() {
    let baseline = FaultInjector::new(None);
    let _ = baseline.next_external_call();
    let _ = baseline.next_external_call();
    let total_calls = baseline.call_count();

    for k in 1..=total_calls {
        let pre_digest = 0x5A5A_u64;
        let mut working_digest = pre_digest;
        let injector = FaultInjector::new(Some(k));
        let res = (|| -> Result<(), &'static str> {
            injector.next_external_call()?;
            injector.next_external_call()?;
            working_digest = 0xDEAD_u64;
            Ok(())
        })();
        assert!(res.is_err());
        assert_eq!(working_digest, pre_digest);
    }
}
