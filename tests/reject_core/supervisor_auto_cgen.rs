use std::cell::Cell; struct R<T, const N: usize>([T; N]); fn s<T: Sync>(_: T) {} fn main() { s(R([Cell::new(1u8)])); }
