// rustc: error[E0415]: identifier `a` is bound more than once in this parameter list
struct S; impl S { fn f(&self, a: u8, a: i64) {} }
