// E0583: a missing file that a macro asks for
macro_rules! m { ($n:ident) => { mod $n; } } //~
fn f() {}
m!(gone); //~
fn main() { f(); }
