use std::{marker::PhantomPinned, pin::pin}; struct P(u8, PhantomPinned); fn main() { let mut x = pin!(P(1, PhantomPinned));
    x.0 = 2;
}
