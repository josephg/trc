#[derive(Clone)] struct N(u64); #[derive(Clone)] #[repr(packed)] struct P<T>(u8, T); fn main() { let a = P(1, N(2)); let b = a.clone(); }
