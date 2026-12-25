// E0106
// Two references have the type behind them: neither is the one for the result.
struct S { x: String }
impl S { fn f(self: &Box<&Self>) -> &str { &self.x } } //~ ERROR
fn main() { println!("{}", Box::new(&S { x: String::new() }).f()); }
