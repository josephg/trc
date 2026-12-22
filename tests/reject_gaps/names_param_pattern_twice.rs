// rustc: error[E0415]: identifier `a` is bound more than once in this parameter list
fn f((a, a): (u8, u8)) {}
