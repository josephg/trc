trait Dt { type Type; } #[derive(Clone)] struct V<A>(A); #[derive(Clone)] struct E<B: Dt>(V<<B as Dt>::Type>); fn main() {}
