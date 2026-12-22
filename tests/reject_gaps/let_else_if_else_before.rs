// rustc: error: right curly brace `}` before `else` in a `let...else` statement not allowed
fn main() { let 1 = if true { 1 } else { 2 } else { return }; }
