mod infrai_client;
mod media_worker;

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use infrai_client::InfraiClient;
use media_worker::inspect_creator_delivery;

fn raw_waker() -> RawWaker {
    fn clone(_: *const ()) -> RawWaker { raw_waker() }
    fn wake(_: *const ()) {}
    fn wake_by_ref(_: *const ()) {}
    fn drop(_: *const ()) {}
    RawWaker::new(std::ptr::null(), &RawWakerVTable::new(clone, wake, wake_by_ref, drop))
}

fn block_on<F: Future>(future: F) -> F::Output {
    let waker = unsafe { Waker::from_raw(raw_waker()) };
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match Pin::as_mut(&mut future).poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

fn main() {
    let queue = std::env::var("MEDIA_QUEUE").unwrap_or_else(|_| "media-processing".to_string());
    let age = std::env::var("PROCESSING_AGE_SECONDS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let client = match InfraiClient::from_env() {
        Ok(client) => client,
        Err(error) => { eprintln!("configuration error: {error:?}"); std::process::exit(2); }
    };
    match block_on(inspect_creator_delivery(&client, &queue, age)) {
        Ok(decision) => println!("creator delivery: {decision:?}"),
        Err(error) => { eprintln!("inspection error: {error:?}"); std::process::exit(1); }
    }
}
