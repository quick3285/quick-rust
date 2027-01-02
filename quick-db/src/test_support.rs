//! Helpers shared by unit tests. Returning `Err` is the failure path, so
//! tests do not rely on assertion macros.

use std::fmt::Debug;
use std::future::Future;
use std::task::{Context, Poll, Waker};

/// Fails with both values when they differ.
pub fn ensure_eq<A, B>(actual: A, expected: B) -> Result<(), String>
where
    A: PartialEq<B> + Debug,
    B: Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}"))
    }
}

/// Drives a future that is expected to finish without external wakeups.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
