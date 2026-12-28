use lab::*; trait T { fn who(self) -> &'static str; }
struct S;
impl T for S { fn who(self) -> &'static str { "value" } }
impl T for &S { fn who(self) -> &'static str { "ref" } }
fn main() { let s = S; let r = &s; show!(r.who(), (&&s).who(), s.who()); }
