// E0603: a macro whose `$vis` is empty
mod a { macro_rules! d { ($v:vis $n:ident) => { $v fn $n() {} } } d!(pub f); d!(g); pub fn ok() { g() } }
fn main() {
    a::f();
    a::ok();
    a::g(); //~
}
