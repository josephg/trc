// `impl Deref for dyn V` says nothing about `dyn A`.
#![allow(dead_code, unused)]
mod p0 {
    use std::ops::Deref;
    trait A {
        fn d(&self) -> u8;
    }
    struct O;
    impl A for O {
        fn d(&self) -> u8 {
            1
        }
    }
    struct P;
    impl A for P {
        fn d(&self) -> u8 {
            2
        }
    }
    trait V {
        fn v(&self) -> &u8;
    }
    impl Deref for dyn V + '_ {
        type Target = u8;
        fn deref(&self) -> &u8 {
            self.v()
        }
    }
    pub fn main() {
        let b: Box<dyn A> = Box::new(P);
        let a = &*b;
        for i in 0..3 {
            let a = match i {
                1 => &O,
                _ => a,
            };
            println!("{}", a.d());
        }
    }
}
fn main() {
    p0::main();
}
