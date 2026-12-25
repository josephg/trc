// edition: 2024
// A future that goes on in another thread behind an `.await` asks anew for its thread locals: an address that one poll has found is not kept for the next,
// also in a loop around the `.await` and in fns that are taken in there.
#![feature(thread_local)]
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::task::{Context, Poll, Waker};
use std::thread::ThreadId;

#[thread_local]
static DIRECT: Cell<u64> = Cell::new(0);
thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
    static LAZY: Cell<u64> = Cell::new(1000);
    static LIST: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static WHO: ThreadId = std::thread::current().id();
}

/// Ready when it is polled for the second time.
struct Once(bool);
impl Future for Once {
    type Output = u64;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u64> { if std::mem::replace(&mut self.0, true) { Poll::Ready(1) } else { Poll::Pending } }
}

#[inline(always)]
fn bump(by: u64) -> u64 { COUNT.set(COUNT.get() + by); LAZY.set(LAZY.get() + by); COUNT.get() }
#[inline(never)]
fn bump_far(by: u64) -> u64 { COUNT.set(COUNT.get() + by); LAZY.get() }
/// Is what a thread local says of its thread true?
fn at_home() -> bool { WHO.with(|w| *w) == std::thread::current().id() }

async fn around(rounds: u64) -> (u64, bool) {
    let (mut sum, mut home) = (0, true);
    for i in 0..rounds {
        COUNT.set(COUNT.get() + 1);
        DIRECT.set(DIRECT.get() + 1);
        sum += COUNT.get();
        Once(false).await;
        COUNT.set(COUNT.get() + 100);
        DIRECT.set(DIRECT.get() + 100);
        LIST.with_borrow_mut(|l| l.push(i));
        sum += COUNT.get() * 3;
        home &= at_home();
    }
    (sum, home)
}

async fn taken_in(rounds: u64) -> u64 {
    let mut sum = bump(1);
    let mut i = 0;
    while i < rounds {
        sum = sum * 3 + bump(10);
        i += Once(false).await;
        sum = sum * 3 + bump(1000) + bump_far(5);
        if i % 3 == 0 { sum += taken_in_once().await; }
    }
    sum
}
async fn taken_in_once() -> u64 { let a = bump(7); Once(false).await; a + bump(70) }

type Task = Pin<Box<dyn Future<Output = String> + Send>>;

/// Polls what it gets once, sends it back, and says at the end what its thread locals are.
fn worker(tasks: Receiver<Task>, done: Sender<Result<String, Task>>) -> String {
    for mut t in tasks {
        let r = t.as_mut().poll(&mut Context::from_waker(Waker::noop()));
        done.send(match r { Poll::Ready(s) => Ok(s), Poll::Pending => Err(t) }).unwrap();
    }
    format!("count {} direct {} lazy {} list {:?}", COUNT.get(), DIRECT.get(), LAZY.get(), LIST.take())
}

/// Each poll is in another of `n` threads than the one before.
fn run(n: usize, mut task: Task) {
    let (done, back) = channel();
    let (to, threads): (Vec<Sender<Task>>, Vec<_>) = (0..n).map(|_| { let (to, tasks) = channel(); let done = done.clone(); (to, std::thread::spawn(move || worker(tasks, done))) }).unzip();
    for i in 0.. {
        to[i % n].send(task).unwrap();
        match back.recv().unwrap() { Ok(s) => { println!("{n} threads, {} polls: {s}", i + 1); break; } Err(t) => task = t }
    }
    drop(to);
    for t in threads { println!("  {}", t.join().unwrap()); }
}

#[cfg(target_family = "wasm")]
fn main() {}
#[cfg(not(target_family = "wasm"))]
fn main() {
    for n in 1..4 {
        run(n, Box::pin(async { format!("{:?}", around(7).await) }));
        run(n, Box::pin(async { taken_in(8).await.to_string() }));
        run(n, Box::pin(async {
            let mut sum = 0;
            for i in 0..5 { let before = COUNT.replace(i); sum += before; Once(false).await; sum = sum * 2 + COUNT.get(); COUNT.set(sum); }
            format!("{sum} {}", at_home())
        }));
    }
}
