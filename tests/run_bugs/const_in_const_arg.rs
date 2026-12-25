// `const {}` in a constant argument.
struct P<const A: char, const B: char>;
trait N { fn n(&self) -> String; } impl<const A: char, const B: char> N for P<A, B> { fn n(&self) -> String { format!("{A:?}{B:?}") } }
macro_rules! op { ($(pub $n:ident = $op:literal;)*) => { $(pub type $n = op!(@ty $op);)* };
  (@ty $op:literal) => { P<{ const { assert!($op.len() >= 1 && $op.len() <= 4, "len") }; let c0 = op!(@at 0 $op); assert!(c0.is_ascii_punctuation(), "p"); c0 }, { let c1 = op!(@at 1 $op); c1 }> };
  (@at $at:literal $op:literal) => { const { concat!($op, "\0\0\0").as_bytes()[$at] as char } } }
op! { pub Plus = "+"; pub Arrow = "->"; }
fn main() { let (a, b): (Plus, Arrow) = (P, P); println!("{} {}", a.n(), b.n()); }
