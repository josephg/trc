trait Dt { type Type; } #[derive(Clone)] struct E<B: Dt>(<B as Dt>::Type); fn main() {}
