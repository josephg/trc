// A closure made where only `FnOnce` or `AsyncFnOnce` is asked for is no more than that: it is called without `mut`, and drops then what it holds.
#![allow(dead_code, unused)]
mod p0 {
    fn w<F: AsyncFnOnce(&mut u8, bool) -> R, R>(f: F) -> F {
        f
    }
    fn p<F: std::future::Future>(_: F) {}
    pub fn main() {
        let mut n = 1u8;
        let mut x = 0;
        let s: &mut u8 = &mut n;
        let c = w(async |s, b| {
            x += 1;
            if b {
                *s += 1;
            }
            *s
        });
        if x_() {
            p(c(s, true))
        } else {
            p(c(s, false))
        }
        println!("k");
    }
    fn x_() -> bool {
        true
    }
}
mod p1 {
    fn w<F: AsyncFnOnce(&mut u8, bool) -> R, R>(f: F) -> F {
        f
    }
    pub fn main() {
        let mut n = 1u8;
        let s: &mut u8 = &mut n;
        let mut l = vec![1];
        let c = w(async |s: &mut u8, b| {
            l.push(2);
            if b {
                *s += 1;
            }
            *s
        });
        let _ = c(s, false);
        println!("k");
    }
}
mod p2 {
    fn w<F: FnOnce(u8) -> u8>(f: F) -> F {
        f
    }
    pub fn main() {
        let mut x = 0;
        let c = w(|n| {
            x += 1;
            n
        });
        println!("{}", c(1));
    }
}
mod p3 {
    fn w<F: FnOnce() -> u8>(f: F) -> F {
        f
    }
    struct D(u8);
    impl Drop for D {
        fn drop(&mut self) {
            println!("d{}", self.0)
        }
    }
    pub fn main() {
        let mut n = 1;
        let d = D(3);
        let c = w(move || {
            n += d.0;
            n
        });
        println!("{}", c());
        println!("end");
    }
}
mod p4 {
    fn w<F: FnOnce() -> u8>(f: F) -> F {
        f
    }
    struct D(u8);
    impl Drop for D {
        fn drop(&mut self) {
            println!("d{}", self.0)
        }
    }
    pub fn main() {
        let mut n = 1;
        let d = D(3);
        let c = w(move || {
            n += d.0;
            n
        });
        if n == 5 {
            println!("{}", c());
        }
        println!("end");
    }
}
mod p5 {
    fn w<F: FnOnce() -> u8>(f: F) -> u8 {
        f()
    }
    pub fn main() {
        let mut s = String::new();
        for _ in 0..2 {
            println!(
                "{}",
                w(|| {
                    s.push('a');
                    1
                })
            );
        }
        let v: Vec<u8> = Some(1)
            .map(|x| {
                s.push('b');
                x
            })
            .into_iter()
            .collect();
        println!("{} {:?}", s, v);
    }
}
mod p6 {
    trait T: Fn() -> u8 {}
    impl<X: Fn() -> u8> T for X {}
    fn w<F: FnOnce() -> u8 + T>(f: F) -> F {
        f
    }
    pub fn main() {
        let c = w(|| 1);
        println!("{} {}", c(), c());
    }
}
fn main() {
    p0::main();
    p1::main();
    p2::main();
    p3::main();
    p4::main();
    p5::main();
    p6::main();
}
