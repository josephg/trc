use std::{marker::PhantomPinned, pin::Pin}; fn main() { let mut x = PhantomPinned;
    let _ = Pin::new(&mut x);
}
