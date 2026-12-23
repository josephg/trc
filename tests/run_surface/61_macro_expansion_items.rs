// Items in blocks that macros make which expansions name by a path, and by `macro`s with several steps.
#![feature(decl_macro)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    macro_rules! sel { (@c$([$($b:tt)*])? { $($a:ident : $t:ty = $v:expr),* $(,)? } $( -> $r:ty )? : if const $c:block else $d:block) => {{ fn run$(<$($b)*>)?($($a: $t),*) $( -> $r )? { $d } const fn ct$(<$($b)*>)?($($a: $t),*) $( -> $r )? { $(let _ = $a;)* $c } let _ = 1; run($($val),*) }};
     (@c$([$($b:tt)*])? { $($a:ident : $t:ty),* $(,)? } $( -> $r:ty )? : if const $c:block else $d:block) => { { fn run$(<$($b)*>)?($($a: $t),*) $( -> $r )? { $d } run($($a),*) } } }
    fn f<C: Fn() -> bool + Copy>(cond: C) { sel!(@c[C: Fn() -> bool + Copy] { cond: C } : if const {} else { if !cond() { panic!("no"); } }) }
    fn g<const N: usize, T: Copy>(x: [T; N]) -> T { sel!(@c[T: Copy, const N: usize] { x: [T; N] } -> T : if const { x[0] } else { x[N - 1] }) }
    pub fn main() { f(|| true); assert!(g([1, 2, 3]) == 3); }
}
mod b {
    pub mod i {
    pub(crate) macro sel {
        (@capture$([$($b:tt)*])? { $($a:ident : $t:ty = $v:expr),* $(,)? } $( -> $r:ty )? : if const $c:block else $d:block) => {{
            fn runtime$(<$($b)*>)?($($a: $t),*) $( -> $r )? { $d }
            const fn compiletime$(<$($b)*>)?($($a: $t),*) $( -> $r )? { $(let _ = $a;)* $c }
            if K { compiletime($($v),*) } else { runtime($($v),*) }
        }},
        (@capture$([$($b:tt)*])? { $($a:ident : $t:ty),* $(,)? } $( -> $r:ty )? : if const $c:block else $d:block) => {
            $crate::b::i::sel!(@capture$([$($b)*])? { $($a : $t = $a),* } $(-> $r)? : if const $c else $d)
        },
    }
    const K: bool = false;
    pub fn two(x: u8) -> u8 { sel!(@capture { x: u8 } -> u8 : if const { 1 } else { x + 1 }) }
    pub fn one(x: u8) -> u8 { sel!(@capture { x: u8 = x } -> u8 : if const { 1 } else { x + 1 }) }
    pub fn req<C: Fn() -> bool + Copy>(cond: C) { sel!(@capture[C: Fn() -> bool + Copy] { cond: C } : if const {} else { if !cond() { panic!() } }) }
    }
    pub fn main() { i::req(|| true); assert!(i::two(3) == 4 && i::one(3) == 4); }
}
mod c {
    pub mod i { const K: bool = false;
    macro_rules! m { (@) => {{ fn cc() -> u8 { 1 } cc() }}; () => { crate::c::i::m!(@) } } pub(crate) use m; pub fn a() -> u8 { m!() } }
    pub fn main() { assert!(i::a() == 1); }
}
mod d {
    pub mod i { const K: bool = false;
    macro n { () => {{ fn cc() -> u8 { 1 } cc() }}, } macro m { () => { crate::d::i::n!() }, } pub fn a() -> u8 { m!() } }
    pub fn main() { assert!(i::a() == 1); }
}
fn main() { a::main(); b::main(); c::main(); d::main(); }
