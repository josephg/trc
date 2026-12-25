trait Dt { type Type; } #[derive(PartialEq)] struct V<A, B>(A, B); trait Du: Dt { type Type2; } #[derive(PartialEq)] struct E<B: Du>(V<u8, <B as Dt>::Type>, u8, B::Type2); fn main() {}
