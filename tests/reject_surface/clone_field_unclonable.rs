#[derive(Clone)] struct V<A>(A); struct N; #[derive(Clone)] struct E<T>(V<N>, T); fn main() {}
