// rustc: error: right curly brace `}` before `else` in a `let...else` statement not allowed
struct S { x: i64 } fn main() { let S { x: 1 } = S { x: 1 } else { return }; }
