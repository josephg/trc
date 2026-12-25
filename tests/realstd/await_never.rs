// edition: 2021
// The output of what is awaited is `!`: nothing behind it needs a value.
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

async fn endless() -> ! { std::future::pending().await }
async fn no_value() -> i32 { endless().await; }
async fn one_side(short: bool) -> i32 { if short { 1 } else { endless().await } }
async fn any_type() -> i32 { let _x: u8 = endless().await; }

fn once(f: impl Future<Output = i32>) -> Poll<i32> { pin!(f).as_mut().poll(&mut Context::from_waker(Waker::noop())) }

fn main() {
    println!("{:?} {:?} {:?} {:?}", once(no_value()), once(one_side(true)), once(one_side(false)), once(any_type()));
}
