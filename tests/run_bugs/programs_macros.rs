// What the macros of real programs asked: each module is one case.
#![allow(warnings)]
#![recursion_limit = "256"]
mod patterns {
    macro_rules! m { ($i:expr, $( $( #[$meta:meta] )* $( $p:pat_param )|+ $( if $g:expr )? => $t:expr ),+ $(,)?) => { match $i { $( $( #[$meta] )* $( $p )|+ $( if $g )? => $t, )+ } } }
    macro_rules! len { ($($p:expr)+) => { [$($p),+] }; }
    macro_rules! both { ($i:expr, $( $( $p:pat_param )|+ => $t:expr ),+) => { { let l = inner!($($($p)+)+); (l, match $i { $( $($p)|+ => $t, )+ }) } } }
    macro_rules! inner { ($($t:tt)+) => { [$(stringify!($t)),+].len() } }
    pub fn main() {
        println!("{}", m!("b", "a" => 1, "b" | "c" => 2, _ => 3));
        println!("{:?}", both!("b", "a" | "b" => 1, _ => 2));
        println!("{:?}", len!("a" "b"));
    }
}

mod constant_in_guard {
    macro_rules! m {
        ($x:expr, $e:expr, $p:path) => {
            match $x {
                s if s == $e => 1,
                $e => 5,
                y if y > $p => 2,
                _ => 3,
            }
        };
    }
    const A: u8 = 4;
    pub fn main() {
        let k = 3;
        println!("{} {}", m!(4, 4, A), m!(2, 9, A));
        let _ = k;
    }
}

mod alias_in_arm {
    struct U(u128);
    #[allow(non_camel_case_types)]
    type umax = u128;
    macro_rules! sh {
        ($t:ty) => {
            impl std::ops::Shl<$t> for U {
                type Output = U;
                fn shl(self, r: $t) -> U {
                    match r {
                        0 => self,
                        s if s >= umax::BITS as $t => U(0),
                        s => U(self.0 << s),
                    }
                }
            }
        };
    }
    sh!(u8);
    sh!(u32);
    pub fn main() {
        println!("{} {}", (U(3) << 2u8).0, (U(3) << 200u32).0);
    }
}

mod macro_of_patterns {
    #[macro_export(local_inner_macros)]
    macro_rules! defmac {
    (@nest $name:ident ($dol:tt) => ([$($arg:ident)*] $($result_body:tt)+)) => { macro_rules! $name { ($($dol $arg : expr), *) => { $($result_body)+ } } };
    (@nest $name:ident ($dol:tt) => ([$($arg:ident)*] $($result_body:tt)+) $p1:pat $(, $p2:pat)*) => { defmac!{@nest $name ($dol) => ([marg $($arg)*] match {$dol marg} { $p1 => $($result_body)+ }) $($p2),* } };
    (@revpats [$($args:tt)*] [$($pr:pat),*]) => { defmac!{@nest $($args)* $($pr),*} };
    (@revpats [$($args:tt)*] [$($pr:pat),*] $p1:pat $(, $p2:pat)*) => { defmac!{@revpats [$($args)*] [$p1 $(, $pr)*] $($p2),*} };
    ($name:ident $($p1:pat),* => $result:expr) => { defmac!{@revpats [$name ($) => ([] $result)] [] $($p1),*} };
}
    defmac!(edges ref gr, x => gr.len() + x);
    pub fn main() {
        let v = vec![1, 2];
        println!("{}", edges!(&v, 3));
        defmac!(none => 4);
        println!("{}", none!());
    }
}

mod documented_items {
    macro_rules! imp {
        ($(#[$m:meta])* $a:item $b:item) => {
            struct S;
            impl T for S {}
        };
    }
    macro_rules! t {
        ($name:ident { $x:item $y:item }) => {};
    }
    macro_rules! f { ($($f:item)*) => { impl S2 { $( /// doc
 $f )* } } }
    struct S2;
    macro_rules! g { (($($f:tt)*) $h:item) => { impl S2 { /// one
 $($f)*
 /// two
 ///
 /// three
 $h } } }
    g! { (fn a() -> u8 { 1 }) fn b() -> u8 { 2 } }
    f! { fn c() {} #[inline] fn d() {} }
    pub fn main() {
        println!("{} {}", S2::a(), S2::b());
        S2::c();
        S2::d();
    }
}

mod documented_methods {
    macro_rules! a { ($x:item $y:item) => { b!( $x
 ///
 /// # U
 $y ); } }
    macro_rules! b { ($x:item $y:item) => { impl S { $x $y } } }
    struct S;
    a! { #[inline] fn f(self) -> u8 { 1 } #[inline] fn g(self) -> u8 { 2 } }
    pub fn main() {
        println!("{} {}", S.f(), S.g());
    }
}

mod path_with_generics {
    mod syn {
        pub mod punct {
            pub struct P<T, U>(pub T, pub U);
            impl<T: Default, U: Default> P<T, U> {
                pub fn parse(x: u8) -> Result<u8, ()> {
                    let _ = (T::default(), U::default());
                    Ok(x)
                }
            }
        }
    }
    #[macro_export]
    macro_rules! Tk { [,] => { u16 }; }
    macro_rules! pmi {
        ($t:ident as $ty:ty) => {
            $t as $ty
        };
        ($t:ident with $p:path) => {
            match call($p, $t) {
                Ok(d) => d,
                Err(_) => return 0,
            }
        };
        ($t:ident) => {
            pmi!($t as _)
        };
    }
    fn call(f: impl Fn(u8) -> Result<u8, ()>, x: u8) -> Result<u8, ()> {
        f(x)
    }
    use syn::punct::P;
    fn f(attr: u8) -> u8 {
        let a = pmi!(attr with P<u8, Tk![,]>::parse);
        a
    }
    pub fn main() {
        println!("{}", f(3));
    }
}

mod macro_from_macro {
    macro_rules! bt {
        ($sk:ident, $p:ident, $walk:lifetime) => {
            macro_rules! try_b { () => { while let Some(s) = $sk.pop() { if s > 2 { $p = s; continue $walk; } } }; }
        };
    }
    struct N<T>(T);
    impl<T> N<T> {
        pub fn at<'n>(&'n self, full: u8) -> Result<(&'n T, u8), u8> {
            let mut path = full;
            let mut sk = vec![1u8, 2, 3];
            let mut n = 0;
            'walk: loop {
                bt!(sk, path, 'walk);
                n += 1;
                if n > 1 {
                    if path == 3 {
                        if let Some(ref x) = Some(1) {
                            let _ = x;
                            return Ok((&self.0, path));
                        }
                    }
                    try_b!();
                    return Err(1);
                }
                match n {
                    1 => {
                        try_b!();
                        return Err(0);
                    }
                    _ => {}
                }
                try_b!();
                return Err(9);
            }
        }
    }
    pub fn main() {
        println!("{:?}", N(3u8).at(1));
    }
}

mod assigns_what_is_given {
    macro_rules! bt {
        ($w:ident) => {
            macro_rules! try_b {
                () => {
                    $w = 5
                };
            }
        };
    }
    pub fn main() {
        let mut n = 0;
        bt!(n);
        try_b!();
        println!("{n}");
    }
}

mod after_a_let {
    macro_rules! bt {
        ($w:ident) => {
            macro_rules! try_b {
                () => {
                    let _q = 1;
                    $w = 5;
                };
            }
        };
    }
    pub fn main() {
        let mut n = 0;
        bt!(n);
        try_b!();
        println!("{n}");
    }
}

mod statement_and_more {
    struct D<'a>(&'a mut u8);
    impl Drop for D<'_> {
        fn drop(&mut self) {
            *self.0 += 1;
        }
    }
    impl std::ops::Deref for D<'_> {
        type Target = u8;
        fn deref(&self) -> &u8 {
            self.0
        }
    }
    impl std::ops::DerefMut for D<'_> {
        fn deref_mut(&mut self) -> &mut u8 {
            self.0
        }
    }
    impl<'a> D<'a> {
        fn lock(x: &'a mut u8) -> Self {
            D(x)
        }
    }
    macro_rules! a {
        ($v:ident = $e:expr) => {
            let $v = &mut *D::lock($e);
        };
    }
    macro_rules! b { ($v:ident; $c:stmt) => { $c a!($v = $v); }; }
    macro_rules! c { ($v:ident; let $t:ident = $e:expr;) => { c!($v; let $t = $e; {}); }; ($v:ident; let $t:ident = $e:expr; $c:stmt) => { let $t = $e; $c a!($v = $v); }; }
    fn f(g: &mut u8) {
        a!(g = g);
        *g += 3;
        println!("{g}");
    }
    fn h(g: &mut u8) {
        b! { g; let _z = 1 }
        *g += 3;
        println!("{g}");
    }
    fn i(g: &mut u8) {
        c! { g; let _z = 1; }
        *g += 3;
        println!("{g}");
    }
    pub fn main() {
        let mut x = 0;
        f(&mut x);
        h(&mut x);
        i(&mut x);
        println!("{x}");
    }
}

mod future_in_type_macro {
    use std::{
        future::Future,
        net::{SocketAddr, SocketAddrV4},
        pin::Pin,
        task::{Context, Poll},
    };
    macro_rules! ret {
        (impl Future<Output = $out:ty>, $fut:ty) => {
            $fut
        };
    }
    pub enum Fut<I> {
        Ready(std::io::Result<I>),
        Done,
    }
    impl<I> Unpin for Fut<I> {}
    impl<I: Iterator<Item = SocketAddr>> Future for Fut<I> {
        type Output = std::io::Result<I>;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            match std::mem::replace(self.get_mut(), Fut::Done) {
                Fut::Ready(r) => Poll::Ready(r),
                Fut::Done => panic!(),
            }
        }
    }
    pub trait To {
        type Iter: Iterator<Item = SocketAddr>;
        fn to(&self) -> ret!(impl Future<Output = Self::Iter>, Fut<Self::Iter>);
    }
    impl To for SocketAddr {
        type Iter = std::option::IntoIter<SocketAddr>;
        fn to(&self) -> ret!(impl Future<Output = Self::Iter>, Fut<Self::Iter>) {
            Fut::Ready(Ok(Some(*self).into_iter()))
        }
    }
    impl To for SocketAddrV4 {
        type Iter = std::option::IntoIter<SocketAddr>;
        fn to(&self) -> ret!(impl Future<Output = Self::Iter>, Fut<Self::Iter>) {
            SocketAddr::V4(*self).to()
        }
    }
    pub fn main() {
        let a: SocketAddr = "1.2.3.4:5".parse().unwrap();
        if let Fut::Ready(Ok(mut i)) = a.to() {
            println!("{:?}", i.next());
        }
    }
}

mod constant_in_local_macro {
    // The constant argument of an intrinsic, called by a macro of the fn: compiled for itself.
    #[cfg(target_arch = "aarch64")]
    fn quadruple() -> [i32; 4] {
        use std::arch::aarch64::*;
        const fn sum(a: i32, b: i32) -> i32 {
            a + b
        }
        struct Four(int32x4_t);
        unsafe fn f(x: Four, out: &mut [i32; 4]) {
            unsafe {
                macro_rules! shifted {
                    ($x:tt, $n:tt) => {
                        let a = vshlq_n_s32($x, sum(1, $n));
                        let b = vshlq_n_s32(a, {
                            let k = sum(0, 1);
                            k
                        });
                        vst1q_s32(out.as_mut_ptr(), b);
                    };
                }
                shifted!((x.0), 2);
            }
        }
        let mut out = [0; 4];
        unsafe {
            f(Four(vdupq_n_s32(1)), &mut out);
        }
        out
    }
    #[cfg(not(target_arch = "aarch64"))]
    fn quadruple() -> [i32; 4] {
        [16; 4]
    }
    pub fn main() {
        println!("{:?}", quadruple());
    }
}

mod attributes_in_lists {
    macro_rules! m {
        ($e:expr) => {
            #[allow(unused_parens)]
            ($e)
        };
    }
    macro_rules! t {
        ($e:expr) => {
            #[allow(clippy::redundant_closure_call)]
            (stringify!($e), |x: u8| x + $e)
        };
    }
    fn f(a: u8, b: u8) -> u8 {
        a + b
    }
    pub fn main() {
        let l = Box::new([m!(1), m!(2)]);
        let l2: [(&str, fn(u8) -> u8); 2] = [t!(1), t!(2)];
        println!("{:?} {} {:?} {}", l, f(m!(3), m!(4)), (m!(5), m!(6)), 7u8.max(m!(8)));
        for (n, g) in l2 {
            println!("{n} {}", g(1));
        }
    }
}

mod attributes_by_two_macros {
    mod math {
        macro_rules! math {
            ($e:expr, $f:ident) => {
                #[allow(clippy::redundant_closure_call)]
                (stringify!($e), |x: u8| (|| $f(x + $e))())
            };
        }
        macro_rules! f_f {
            ($e:expr) => {
                $crate::attributes_by_two_macros::math::math!($e, id)
            };
        }
        pub(crate) use f_f;
        pub(crate) use math;
    }
    fn id(x: u8) -> u8 {
        x
    }
    type F = (&'static str, fn(u8) -> u8);
    fn all() -> Box<[F]> {
        let rename = |name, (_, f): F| (name, f);
        Box::new([math::f_f!(1), math::f_f!(2), rename("three", math::f_f!(3)), math::f_f!(4)])
    }
    pub fn main() {
        for (n, g) in all().iter() {
            println!("{n} {}", g(1));
        }
    }
}

mod methods_by_two_macros {
    mod a {
        pub struct IA {
            pub s: &'static str,
            pub used: usize,
        }
        pub struct IC<T> {
            pub arg: T,
            pub s: &'static str,
        }
        macro_rules! pass {
            ($macro:ident) => {
                const _: () = {
                    use core::ops;
                    $macro! { fn(self, usize) { let x = self.arg; x .. x + 1 } fn(self, ops::RangeFull) { 0 .. self.s.len() } }
                };
            };
        }
        pub(super) use pass;
        macro_rules! define { ($( fn($self:ident, $ty:ty) $block:block )*) => { $( impl IC<$ty> { pub const fn conv($self) -> IA { let range = $block; IA { s: $self.s, used: range.end - range.start } } } )* }; }
        pass! {define}
    }
    mod b {
        use super::a::{pass, IA, IC};
        pub struct SA {
            pub s: &'static str,
            pub used: usize,
            pub ins: usize,
        }
        pub struct SC<T> {
            pub arg: T,
            pub s: &'static str,
            pub ins: &'static str,
        }
        macro_rules! define { ($( fn($self:ident, $ty:ty) $block:block )*) => { $( impl SC<$ty> { pub const fn conv(self) -> SA { let IA { s, used } = IC { arg: self.arg, s: self.s }.conv(); SA { s, used, ins: self.ins.len() } } } )* }; }
        pass! {define}
    }
    pub fn main() {
        let x = b::SC {
            arg: 1usize,
            s: "abc",
            ins: "xy",
        }
        .conv();
        println!("{} {} {}", x.s, x.used, x.ins);
        let x = b::SC { arg: .., s: "abc", ins: "xy" }.conv();
        println!("{} {} {}", x.s, x.used, x.ins);
    }
}

fn main() {
    print!("patterns: ");
    patterns::main();
    print!("constant_in_guard: ");
    constant_in_guard::main();
    print!("alias_in_arm: ");
    alias_in_arm::main();
    print!("macro_of_patterns: ");
    macro_of_patterns::main();
    print!("documented_items: ");
    documented_items::main();
    print!("documented_methods: ");
    documented_methods::main();
    print!("path_with_generics: ");
    path_with_generics::main();
    print!("macro_from_macro: ");
    macro_from_macro::main();
    print!("assigns_what_is_given: ");
    assigns_what_is_given::main();
    print!("after_a_let: ");
    after_a_let::main();
    print!("statement_and_more: ");
    statement_and_more::main();
    print!("future_in_type_macro: ");
    future_in_type_macro::main();
    print!("constant_in_local_macro: ");
    constant_in_local_macro::main();
    print!("attributes_in_lists: ");
    attributes_in_lists::main();
    print!("attributes_by_two_macros: ");
    attributes_by_two_macros::main();
    print!("methods_by_two_macros: ");
    methods_by_two_macros::main();
}
