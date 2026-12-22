#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat)]
mod a {
    pub macro add($a:expr, $b:expr) { $a + $b }
    pub(crate) macro pick {
        (one) => { 1 },
        (two) => { 2 },
        ($($x:tt)*) => { ${count($x)} }
    }
    pub macro mkfn($n:ident, $v:expr) { pub fn $n() -> i32 { $v } }
    mkfn!(inner, 11);
}
use a::pick;
use a::pick as choose;
a::mkfn!(outer, before!());
macro before() { 5 }
macro_rules! nest {
    ($( [ $($x:ident)* ] )*) => {{
        let mut t = 0;
        $(
            let r = (${index()}, ${len()}); t += r.0 * 100 + r.1;
            $( let r = (${index()}, ${index(1)}, ${len()}, ${len(1)}); ${ignore($x)} t += r.0 * 1000 + r.1 * 10 + r.2 + r.3; )*
            t += ${count($x)};
        )*
        (t, ${count($x)}, ${count($x, 0)}, ${count($x, 1)})
    }};
}
macro_rules! mk { ($name:ident) => { macro_rules! $name { ($$($$v:expr),*) => { 0 $$(+ $$v)* } } } }
mk!(sum);
macro_rules! getset {
    ($($f:ident),*) => {
        struct S { $($f: i32),* }
        impl S { $( fn ${concat(get_, $f)}(&self) -> i32 { self.$f } fn ${concat("set_", $f, "_to")}(&mut self, v: i32) { self.$f = v } )* }
    }
}
getset!(alpha, beta);
macro_rules! cs { ($a:ident) => { ${concat_str($a, "-x")} } }
macro_rules! none { ($($a:ident)*) => { ${count($a)} } }
fn main() {
    macro local($e:expr) { $e * 3 }
    assert!(a::add!(2, 3) == 5);
    assert!(pick!(one) + choose!(two) == 3);
    assert!(pick!(q w e r) == 4);
    assert!(outer() + a::inner() == 16);
    let n = nest!([a b c] [] [d]);
    assert!(n.1 == 4 && n.2 == 4 && n.3 == 3);
    // The groups: 3, 103, 203; the names: 6, 1006, 2006, 24; the counts: 3, 0, 1.
    assert!(n.0 == 3 + 103 + 203 + 6 + 1006 + 2006 + 24 + 4);
    assert!(sum!(1, 2, 3) == 6);
    let mut s = S { alpha: 1, beta: 2 };
    s.set_alpha_to(40);
    assert!(s.get_alpha() + s.get_beta() == 42);
    assert!(local!(1 + 1) == 6);
    assert!(cs!(ab).len() == 4);
    assert!(none!() == 0 && none!(a b) == 2);
}
