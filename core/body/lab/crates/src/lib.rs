//! Bodies for what the 11 crates have too little of, read like theirs.

/// Names that core has as well, but unstable: rustc takes those of the trait. If only core has a name, it is E0658.
pub mod unstable {
    use std::time::Duration;
    pub trait Extra: Sized {
        const SECOND: u8 = 1;
        fn widen(self) -> u8 {
            2
        }
    }
    impl Extra for Duration {}
    impl Extra for i64 {}
    pub fn method(n: i64) -> u8 {
        n.widen()
    }
    pub fn path() -> fn(i64) -> u8 {
        i64::widen
    }
    pub fn constant() -> u8 {
        Duration::SECOND
    }
}

/// The scope of `../unstable.rs`.
pub mod names {
    use std::time::Duration;
    pub fn all() {
        let d: Duration = Duration::ZERO;
        let n: u16 = u8::MAX as u16;
    }
}
