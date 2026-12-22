trait T { type X; } struct N; struct S; impl T for S { type X = N; } #[derive(PartialEq)] struct D<I: T> { i: I::X } fn main() { let _ = D::<S> { i: N } == D { i: N }; }
