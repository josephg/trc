// rustc: error[E0415]: identifier `a` is bound more than once in this parameter list
trait T { fn f(a: u8, a: u8) {} }
