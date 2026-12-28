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

/// Constants as arguments, whose types only the parameters tell.
pub mod constants {
    pub struct Of<const LEFT: i8, const RIGHT: bool>;
    pub type Right<const LEFT: i8> = Of<LEFT, true>;
    pub trait Has<const N: u16> {
        type Row<const M: u32>;
        fn number(&self) -> u32;
    }
    impl Has<7> for Of<1, true> {
        type Row<const M: u32> = [u8; 3];
        fn number(&self) -> u32 {
            1
        }
    }
    impl Has<8> for Of<1, false> {
        type Row<const M: u32> = u64;
        fn number(&self) -> u32 {
            2
        }
    }
    impl<const LEFT: i8> Of<LEFT, false> {
        pub fn left<const MORE: i32>(&self) -> i32 {
            LEFT as i32 + MORE
        }
    }
    pub fn of_types() -> u32 {
        let a = Of::<1, false>;
        let b: Right<1> = Of::<1, true>;
        Has::<8>::number(&a) + <Right<1> as Has<7>>::number(&b)
    }
    pub fn of_functions() -> i32 {
        Of::<1, false>.left::<5>() + Of::<{ 3 }, false>::left::<6>(&Of)
    }
    pub fn of_associated() -> <Of<1, true> as Has<7>>::Row<4> {
        let row: <Of<1, true> as Has<7>>::Row<4> = [1, 2, 3];
        row
    }
}

/// Valid forms that the reader has called wrong.
pub mod valid {
    use std::any::Any;
    use std::sync::Arc;
    pub struct Table {
        double: fn(u8) -> u8,
        most: u8,
    }
    fn double(n: u8) -> u8 {
        n * 2
    }
    pub fn fields_that_are_items() -> Table {
        #[allow(non_upper_case_globals)]
        const most: u8 = 3;
        Table { double, most }
    }
    pub fn all_of_u128(n: u128, m: i128) -> u8 {
        let of_n = match n {
            0 => 1,
            1..=0xFFFF_FFFF_FFFF_FFFF_FFFF => 2,
            0x1_0000_0000_0000_0000_0000.. => 3,
        };
        match (m, n) {
            (..0, _) => of_n,
            (0.., ..5) => 4,
            (_, 5..) => 5,
        }
    }
    pub fn length_by_pattern(all: &[u8]) -> bool {
        all.array_windows().all(|[a, b, c]| a < b && b < c)
    }
    pub fn allocator_by_argument(any: Arc<dyn Any + Send + Sync>) -> Option<Arc<u8>> {
        Arc::downcast::<u8>(any).ok()
    }
    pub trait Key<A> {
        fn call(&mut self, of: A) -> u8;
    }
    pub fn bound_for_all_lifetimes<F: for<'a> Key<&'a str>, S: for<'a> From<&'a str>>(mut f: F, s: String) -> (u8, S) {
        (f.call(&s), S::from(&s))
    }
}

/// The scope of `../refused.rs`.
pub mod names {
    use std::time::Duration;
    pub fn all() {
        let d: Duration = Duration::ZERO;
        let n: u16 = u8::MAX as u16;
        let m: u128 = 0;
    }
}
