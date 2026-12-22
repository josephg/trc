#[derive(PartialEq)] struct N(u64); #[derive(PartialEq)] #[repr(packed)] struct P<T>(u8, T); fn main() { let a = P(1, N(2)); let b = P(1, N(2)); let c = a == b; }
