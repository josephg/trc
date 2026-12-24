macro_rules! m { ($n:ident) => { fn $n(&self) {} } }
struct S;
impl S {
    pub m!(f); //~ ERROR can't qualify macro invocation with `pub`
}
fn main() { S.f(); }
