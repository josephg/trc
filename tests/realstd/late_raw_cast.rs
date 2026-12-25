// `as _` of a pointer with a length to one whose type comes later; `&mut T` of a call that leads to what is expected; assignment to what a call gives, whose length comes from the value.
#![allow(dead_code, unused)]
mod p0 {
    use std::{mem::MaybeUninit, ptr::NonNull};
    fn t(p: NonNull<[u8]>) -> usize {
        p.len()
    }
    pub fn main() {
        let mut s = [MaybeUninit::<u8>::uninit(); 4];
        println!("{}", t(NonNull::new(&mut s[..3] as *mut [MaybeUninit<u8>] as _).unwrap()));
    }
}
mod p1 {
    use std::ptr::NonNull;
    fn t(p: NonNull<u16>) -> u16 {
        unsafe { p.read() }
    }
    pub fn main() {
        let mut s = [1u16, 2];
        println!("{}", t(NonNull::new(&mut s as *mut [u16; 2] as _).unwrap()));
    }
}
mod p2 {
    pub fn main() {
        let s = [1u8, 2];
        let p = &s[..] as *const [u8] as _;
        let q: *const [i8] = p;
        println!("{}", q.len());
    }
}
mod p3 {
    use std::cell::UnsafeCell;
    struct C {
        l: UnsafeCell<usize>,
    }
    struct S {
        c: C,
    }
    impl S {
        fn m(&mut self) -> &mut C {
            &mut self.c
        }
        fn r(&mut self, l: usize) -> usize {
            std::mem::replace(&mut self.m().l.get_mut(), l)
        }
    }
    pub fn main() {
        let mut s = S { c: C { l: UnsafeCell::new(1) } };
        println!("{} {}", s.r(5), s.r(6));
    }
}
mod p4 {
    pub fn main() {
        let mut a = 1u8;
        let b = &mut a;
        let c = &mut &mut *b;
        let x: u8 = std::mem::replace(c, 3);
        println!("{} {}", x, a);
        let mut s = Box::new(4u16);
        let y: u16 = std::mem::take(&mut s);
        println!("{} {}", y, s);
    }
}
mod p5 {
    struct L(Vec<u8>);
    impl L {
        fn get<const N: usize>(&mut self, o: usize) -> &mut [u8; N] {
            self.0[o..].first_chunk_mut().unwrap()
        }
    }
    pub fn main() {
        let mut c = L(vec![0; 12]);
        let cx = &mut c;
        *cx.get(1) = 5u32.to_le_bytes();
        *cx.get(6 + 0) = u16::try_from(300).unwrap().to_le_bytes();
        println!("{:?}", c.0);
    }
}
mod p6 {
    fn g<const N: usize>() -> &'static mut [u8; N] {
        Box::leak(Box::new([0; N]))
    }
    pub fn main() {
        *g() = 5u32.to_le_bytes();
        println!("x");
    }
}
mod p7 {
    fn g<const N: usize>() -> &'static mut [u8; N] {
        Box::leak(Box::new([0; N]))
    }
    pub fn main() {
        *g() = [1, 2];
        println!("x");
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
    p7::main();
}
