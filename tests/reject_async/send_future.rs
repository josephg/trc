// The future in `f` is not used again, but it lives until the end. Nothing in this program has a `Drop`.
struct S(*const u8); async fn fut() {} async fn h() { let s = S(&1); fut().await; let t = s.0; } fn send<X: Send>(x: X) {}
fn main() { send(async { let f = h(); fut().await; }); }
