mod strs {
    pub mod indexing {
        pub enum IndexValidity {
            Valid,
            EndOob(usize),
        }
        impl IndexValidity {
            #[allow(unconditional_panic)]
            pub const fn assert_valid(self) {
                match self {
                    Self::Valid => {}
                    Self::EndOob(i) => {
                        let _: () = [][i];
                    }
                }
            }
        }
        macro_rules! pass_range_types {
            ($macro:ident) => {
                const _: () = {
                    #[allow(unused_imports)]
                    use crate::max_usize;
                    use core::ops;
                    $macro! {
                        fn(self, usize) { let mut end = self.arg + 1; if end < self.str.len() { while end % 1 != 0 { end = end + 1; } } self.arg .. end }
                        fn(self, ops::Range<usize>) { let ops::Range{start, end} = self.arg; start .. max_usize(start, end) }
                        fn(self, ops::RangeTo<usize>) { 0..self.arg.end }
                        fn(self, ops::RangeFull) { 0 .. self.str.len() }
                    }
                };
            };
        }
        pub(super) use pass_range_types;
        macro_rules! define_conversions {
            ($( fn($self:ident, $ty:ty) $block:block )*) => { $(
                impl IndexConv<$ty> {
                    pub const fn conv($self) -> IndexArgs {
                        let range = $block;
                        let len = $self.str.len();
                        IndexArgs { str: $self.str, valid: if range.end > len { IndexValidity::EndOob(range.end) } else { IndexValidity::Valid }, used: range.end - range.start }
                    }
                }
            )* };
        }
        pass_range_types! {define_conversions}
        pub struct IndexArgs {
            pub str: &'static str,
            pub valid: IndexValidity,
            pub used: usize,
        }
        pub struct IndexConv<R> {
            pub arg: R,
            pub str: &'static str,
        }
    }
    pub mod splice {
        use super::indexing::{pass_range_types, IndexArgs, IndexConv, IndexValidity};
        pub struct SpliceConv<R> {
            pub arg: R,
            pub str: &'static str,
            pub insert: &'static str,
        }
        pub struct SpliceArgs {
            pub str: &'static str,
            pub valid: IndexValidity,
            pub len: usize,
        }
        macro_rules! define_conversions {
            ($( fn($self:ident, $ty:ty) $block:block )*) => { $(
                impl SpliceConv<$ty> {
                    pub const fn conv(self) -> SpliceArgs {
                        let IndexArgs{ str, valid, used, } = IndexConv{ arg: self.arg, str: self.str, }.conv();
                        SpliceArgs { str, valid, len: str.len() - used + self.insert.len() }
                    }
                }
            )* };
        }
        pass_range_types! {define_conversions}
    }
}
pub const fn max_usize(a: usize, b: usize) -> usize {
    if a > b {
        a
    } else {
        b
    }
}
fn main() {
    const X: strs::splice::SpliceArgs = strs::splice::SpliceConv {
        arg: 1..2,
        str: "hello",
        insert: "xyz",
    }
    .conv();
    const Y: strs::splice::SpliceArgs = strs::splice::SpliceConv {
        arg: ..,
        str: "hello",
        insert: "xyz",
    }
    .conv();
    X.valid.assert_valid();
    println!("{} {} {}", X.str, X.len, Y.len);
}
