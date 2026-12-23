use std::{future::{Future, ready}, task::{Context, Waker}}; fn main() { let mut f = ready(1); let mut c = Context::from_waker(Waker::noop());
    let _ = f.poll(&mut c);
}
