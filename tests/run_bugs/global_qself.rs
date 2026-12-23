// Paths that begin with `<::`.
fn main() { let x = <::std::option::Option<u8>>::None; let y = <<::std::ops::Range<u8> as Iterator>::Item>::MAX; assert!(y == 255); }
