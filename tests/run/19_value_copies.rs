// A block yields a value, not the place its tail names; every use of a `const` is a new value.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn say(n: u32) {
    if n > 9 {
        say(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn show(n: u32) {
    say(n);
    unsafe {
        putchar(10);
    }
}
#[derive(Clone, Copy)]
struct P {
    a: u32,
    b: [u32; 3],
}
impl P {
    fn inc(&mut self) -> u32 {
        self.a += 1;
        self.b[1] += 1;
        self.a
    }
    fn get(self) -> u32 {
        self.a * 100 + self.b[1]
    }
}
const K: P = P { a: 3, b: [4, 5, 6] };
const T: [P; 2] = [K, K];
static mut SM: P = P { a: 3, b: [4, 5, 6] };
fn bump(p: &mut P) -> u32 {
    p.inc() + p.get()
}
fn main() {
    let mut x = P { a: 1, b: [2, 3, 4] };
    show(({ x }).inc());
    show(x.get());
    let r = &{ x };
    x.a = 9;
    show(r.a);
    let r = &mut {
        {
            x
        }
    };
    r.a = 50;
    show(x.a);
    match { x } {
        P { ref mut a, .. } => {
            *a = 7;
        }
    }
    let y = &mut ({ x }).b[1];
    *y = 8;
    show(
        ({ x }).b[{
            x.b[1] = 90;
            1
        }],
    );
    show(x.get());
    let r = &mut unsafe { SM };
    r.a = 50;
    show(unsafe { SM.a });
    let mut arr = [x; 3];
    let i = arr.len() - 2;
    ({ arr[i] }).inc();
    arr[i].inc();
    show(arr[i].get());
    show(bump(&mut K));
    show(K.inc());
    show(K.inc());
    show(T[i].inc() + T[i].inc());
    let r = &mut K.b[1..];
    r[0] = 9;
    let r = &mut { K };
    r.a = 9;
    match K {
        P { ref mut a, .. } => {
            *a = 7;
        }
    }
    for _ in 0..2 {
        let q = &mut K;
        show(q.inc());
    }
    show(K.get() + T[1].get());
}
