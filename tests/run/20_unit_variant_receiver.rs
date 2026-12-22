// A unit variant or unit struct as a method receiver: the statement's destination belongs to the method's result.
extern "C" {
    fn putchar(c: i32) -> i32;
}
struct Out {
    a: u8,
    b: u8,
}
enum E {
    A,
    B(u64),
}
struct U;
impl E {
    fn out(self, k: u8) -> Out {
        match self {
            E::A => Out { a: 65 + k, b: 66 },
            E::B(n) => Out { a: n as u8, b: 90 },
        }
    }
    fn same(self) -> E {
        match self {
            E::A => E::B(67),
            E::B(_) => E::A,
        }
    }
}
impl U {
    fn out(&self) -> Out {
        Out { a: 68, b: 69 }
    }
}
fn show(o: Out) {
    unsafe {
        putchar(o.a as i32);
        putchar(o.b as i32);
        putchar(10);
    }
}
fn main() {
    let x: Out = E::A.out(1);
    show(x);
    let y: E = E::A.same();
    show(y.out(0));
    let z: Out = U.out();
    show(z);
    show(E::A.out(2));
}
