// `assert!` takes whatever `!` makes a `bool` of.
struct F(bool); impl std::ops::Not for F { type Output = bool; fn not(self) -> bool { !self.0 } }
const _: () = assert!(1 + 1 == 2 && !false);
fn main() {
    assert!(F(true)); let g = &true; assert!(g, "x {}", 1); let mut n = 0;
    assert!({ n += 1; n == 1 } || n > 5); assert!(n == 1 && (n != 2 || n == 3), "no"); assert!(if n == 1 { true } else { false });
}
