mod account_deletion;

use account_deletion::delete_account;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

fn noop_waker() -> Waker {
    unsafe fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    unsafe fn wake(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake, drop);
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = Box::pin(future);
    let waker = noop_waker();
    let mut context = Context::from_waker(&waker);
    loop {
        match Pin::new(&mut future).poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() != 4 {
        eprintln!("usage: account-delete <user-id> <comma-separated-session-ids> <credential-id>");
        std::process::exit(2);
    }
    let sessions: Vec<&str> = arguments[2]
        .split(',')
        .filter(|id| !id.is_empty())
        .collect();
    let result = block_on(delete_account(&arguments[1], &sessions, &arguments[3]));
    match result {
        Ok(receipt) => println!(
            "deleted {}: revoked {} sessions and its credential",
            receipt.user_id, receipt.sessions_revoked
        ),
        Err(error) => eprintln!("deletion rejected: {error:?}"),
    }
}
