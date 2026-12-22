#[derive(PartialEq)] struct N(u64); #[derive(PartialEq)] #[repr(packed)] struct P(u8, N); fn main() {}
