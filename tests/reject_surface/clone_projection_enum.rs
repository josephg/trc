trait Dt { type Type; } #[derive(Clone)] struct V<A>(A); #[derive(Clone)] enum E<B: Dt> { A(V<<B as Dt>::Type>) } fn main() {}
