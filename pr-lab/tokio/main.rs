use std::{
    future::Future,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    task::{Context, Poll, Wake, Waker},
    time::{Duration, Instant},
};
use tokio::runtime::{Builder, UnhandledPanic};

struct ReadyProbe<'a>(&'a AtomicBool);

impl Future for ReadyProbe<'_> {
    type Output = u32;
    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
        self.0.store(true, Ordering::SeqCst);
        Poll::Ready(42)
    }
}

struct Noop;
impl Wake for Noop {
    fn wake(self: Arc<Self>) {}
}

fn wait_finished<T>(task: &tokio::task::JoinHandle<T>) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !task.is_finished() {
        assert!(Instant::now() < deadline, "task did not finish");
        std::thread::yield_now();
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let ignore = std::env::args().nth(1).as_deref() == Some("ignore");
    let behavior = if ignore {
        UnhandledPanic::Ignore
    } else {
        UnhandledPanic::ShutdownRuntime
    };
    let runtime = Builder::new_multi_thread()
        .worker_threads(1)
        .unhandled_panic(behavior)
        .build()
        .unwrap();
    let task = runtime.spawn(async { panic!("deliberate task panic") });
    wait_finished(&task);
    let mut after = runtime.spawn(async { 7_u32 });
    wait_finished(&after);
    let waker = Waker::from(Arc::new(Noop));
    let mut cx = Context::from_waker(&waker);
    let shutdown = match Pin::new(&mut after).poll(&mut cx) {
        Poll::Ready(Err(e)) => e.is_cancelled(),
        Poll::Ready(Ok(7)) => false,
        other => panic!("unexpected post-panic task: {other:?}"),
    };
    // A cancelled post-panic task confirms that shutdown was already visible.
    let polled = AtomicBool::new(false);
    let result = catch_unwind(AssertUnwindSafe(|| runtime.block_on(ReadyProbe(&polled))));
    match result {
        Ok(value) => println!(
            "shutdown={shutdown} returned={value} polled={}",
            polled.load(Ordering::SeqCst)
        ),
        Err(_) => println!(
            "shutdown={shutdown} panicked polled={}",
            polled.load(Ordering::SeqCst)
        ),
    }
}
