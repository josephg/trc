#[derive(Clone)] struct N(u64); #[derive(Clone)] #[repr(packed)] struct P(u8, N); fn main() {}
