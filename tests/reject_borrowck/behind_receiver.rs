struct S(String); impl S { fn eat(self) {} }
fn main() { let s = S(String::new());
 (&s).eat(); //~ cannot move out of a shared reference
}
