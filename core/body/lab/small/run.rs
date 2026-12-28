//! The programs of `programs.rs` with the real `core`, for rustc to run: prints for each what is dropped, in order,
//! without a panic and with one at each call that may have one. `NAME N: 1 2 !`: with a panic at step N (0: none); `!`
//! is the panic.
#![allow(unused)]
pub mod iter {
    pub mod traits {
        pub mod iterator {
            pub use std::iter::Iterator;
        }
    }
}
pub mod ops {
    pub mod function {
        pub use std::ops::{Fn, FnMut, FnOnce};
    }
}
pub mod option {
    pub use std::option::Option;
}
pub mod result {
    pub use std::result::Result;
}
pub mod values {
    use std::cell::{Cell, RefCell};
    thread_local! {
        static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// How many steps there were, and at which one it panics.
        static STEPS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    }
    pub struct R(pub i32);
    impl Drop for R {
        fn drop(&mut self) {
            SAID.with(|said| said.borrow_mut().push(self.0.to_string()));
            // A second panic would end the program.
            if !std::thread::panicking() {
                step()
            }
        }
    }
    pub fn make(n: i32) -> R {
        step();
        R(n)
    }
    pub fn step() {
        let (n, at) = STEPS.get();
        STEPS.set((n + 1, at));
        if n + 1 == at {
            SAID.with(|said| said.borrow_mut().push("!".into()));
            std::panic::resume_unwind(Box::new(()))
        }
    }
    /// What `f` does with a panic at step `at`, and how many steps it took.
    pub fn told(f: fn(), at: u32) -> (String, u32) {
        STEPS.set((0, at));
        let _ = std::panic::catch_unwind(f);
        (SAID.with(|said| std::mem::take(&mut *said.borrow_mut())).join(" "), STEPS.get().0)
    }
}
pub mod programs;

fn main() {
    let text = include_str!("programs.rs");
    let text = &text[text.find("pub mod drops {").unwrap()..];
    let names = text.lines().filter_map(|l| l.trim().strip_prefix("pub fn ")?.split('(').next());
    for (name, f) in names.zip(LIST) {
        let (said, steps) = values::told(*f, 0);
        println!("{name} 0: {said}");
        for at in 1..=steps {
            println!("{name} {at}: {}", values::told(*f, at).0)
        }
    }
}
include!(concat!(env!("SMALL_LIST")));
