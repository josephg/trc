// E0106
// Two references have the type behind them: neither is the one for the result.
struct S { x: String }
impl S { fn f(self: &&Self) -> &str { &self.x } } //~ ERROR
fn main() { println!("{}", (&S { x: String::new() }).f()); }
