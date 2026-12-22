// `Self` by value and `Sized`; impls on `str` and slices; integers of open type; associated types in provided methods.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn p(n: u8) {
    unsafe {
        putchar(n as i32);
    }
}
mod a_byval_decl {
    use super::p;
    trait A {
        fn f(self) -> u8;
        fn g() -> Self;
    }
    impl A for u8 {
        fn f(self) -> u8 {
            self
        }
        fn g() -> u8 {
            66
        }
    }
    pub fn main() {
        p(65u8.f());
        p(u8::g());
    }
}
mod a_byval_fnwhere {
    use super::p;
    trait A {
        fn f(self) -> u8
        where
            Self: Sized,
        {
            67
        }
    }
    impl A for u8 {}
    pub fn main() {
        p(1u8.f());
    }
}
mod a_byval_ok_clone {
    use super::p;
    trait A: Clone {
        fn f(self) -> Self {
            self
        }
    }
    impl A for u8 {}
    pub fn main() {
        p(65u8.f());
    }
}
mod a_byval_ok_where {
    use super::p;
    trait A: Sized {
        fn f(self) -> Self {
            let x = self;
            x
        }
    }
    impl A for u8 {}
    pub fn main() {
        p(65u8.f());
    }
}
mod a_byval_super_yes {
    use super::p;
    trait B: Copy {}
    trait A: B {
        fn f(self) -> Self {
            self
        }
    }
    impl B for u8 {}
    impl A for u8 {}
    pub fn main() {
        p(65u8.f());
    }
}
mod b_slice_gen {
    use super::p;
    trait A {
        fn f(&self) -> u8;
    }
    impl A for u8 {
        fn f(&self) -> u8 {
            *self
        }
    }
    impl<T: A> A for [T] {
        fn f(&self) -> u8 {
            self[self.len() - 1].f()
        }
    }
    pub fn main() {
        let s: &[u8] = &[65, 66];
        p(s.f());
        p([1u8, 2, 68].f());
    }
}
mod b_slice {
    use super::p;
    trait A {
        fn f(&self) -> u8;
    }
    impl A for [u8] {
        fn f(&self) -> u8 {
            self[0] + self.len() as u8
        }
    }
    impl<T: A> A for [T; 1] {
        fn f(&self) -> u8 {
            self[0].f()
        }
    }
    impl A for bool {
        fn f(&self) -> u8 {
            70
        }
    }
    pub fn main() {
        let s: &[u8] = &[65, 66];
        p(s.f());
        let a = [67u8, 1, 1];
        p(a.f());
        p([true].f());
    }
}
mod b_str {
    use super::p;
    trait A {
        fn f(&self) -> u8;
    }
    impl A for str {
        fn f(&self) -> u8 {
            self.as_bytes()[0]
        }
    }
    fn g(x: &str) -> u8 {
        x.f()
    }
    pub fn main() {
        p("abc".f());
        p(g("B"));
        p(<str as A>::f("C"));
    }
}
mod c_conv_ok {
    use super::p;
    trait C<T> {
        fn conv(self) -> T;
    }
    impl C<u8> for bool {
        fn conv(self) -> u8 {
            65
        }
    }
    impl C<u32> for bool {
        fn conv(self) -> u32 {
            65
        }
    }
    pub fn main() {
        let x: u8 = true.conv();
        p(x + 0);
        let y = true.conv();
        p(y);
    }
}
mod d_int {
    use super::p;
    trait A {
        fn tag(&self) -> u8;
    }
    impl A for u8 {
        fn tag(&self) -> u8 {
            65
        }
    }
    impl A for u32 {
        fn tag(&self) -> u8 {
            66
        }
    }
    impl A for i32 {
        fn tag(&self) -> u8 {
            67
        }
    }
    pub fn main() {
        p(5.tag());
        let b = 8;
        p(b.tag());
        p(b);
    }
}
mod ok_refs {
    use super::p;
    trait A {
        fn f(&self) -> &Self {
            let x = self;
            x
        }
        fn g(&mut self) -> *const Self {
            self as *const Self
        }
        fn n() -> u8;
        fn h(&self) -> u8 {
            Self::n() + self.f().k()
        }
        fn k(&self) -> u8 {
            1
        }
    }
    impl A for u8 {
        fn n() -> u8 {
            64
        }
    }
    pub fn main() {
        let mut a = 1u8;
        p(a.h());
        if a.g() == &a as *const u8 {
            p(66);
        }
    }
}
mod ok_empty_byval_decl_out {
    use super::p;
    trait O {
        type T;
        fn t(&self) -> Self::T;
    }
    trait A: O {
        fn f(&self) -> Self::T {
            let x = self.t();
            x
        }
    }
    impl O for u8 {
        type T = (u8, u8);
        fn t(&self) -> (u8, u8) {
            (*self, 66)
        }
    }
    impl A for u8 {}
    pub fn main() {
        let (a, b) = 65u8.f();
        p(a);
        p(b);
    }
}
fn main() {
    a_byval_decl::main();
    p(10);
    a_byval_fnwhere::main();
    p(10);
    a_byval_ok_clone::main();
    p(10);
    a_byval_ok_where::main();
    p(10);
    a_byval_super_yes::main();
    p(10);
    b_slice_gen::main();
    p(10);
    b_slice::main();
    p(10);
    b_str::main();
    p(10);
    c_conv_ok::main();
    p(10);
    d_int::main();
    p(10);
    ok_refs::main();
    p(10);
    ok_empty_byval_decl_out::main();
    p(10);
}
