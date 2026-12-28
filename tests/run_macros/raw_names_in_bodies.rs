// `r#name` is another word for macros than `name`, and stays that when the body of a macro writes it.
macro_rules! which {
    (r#foo) => { "raw" };
    (foo) => { "plain" };
    ($t:tt) => { stringify!($t) };
}
macro_rules! writes {
    () => { [which!(r#foo), which!(foo), which!(r#bar), which!(bar), which!(r#unsafe)] };
    ($t:tt) => { which!($t) };
}
macro_rules! shows { ($($t:tt)*) => { stringify!($($t)* r#foo foo r#fn 'a) }; }
macro_rules! shown { () => { shows!(r#foo foo r#bar) }; }
// A macro that is made has them in its rules and in its body.
macro_rules! make {
    ($d:tt $($f:ident)*) => {
        macro_rules! made {
            (@start $back:ident) => { $back!(@back ($($f = [()],)*)) };
            (@check ($($f = $d $f:tt,)*)) => { "all are the same" };
            ($d ($d t:tt)*) => { stringify!($d ($d t)*) };
        }
    };
    () => { make!($ std r#unsafe r#foo); };
}
macro_rules! back { (@back ($($n:ident = $v:tt,)*)) => { made!(@check ($($n = $v,)*)) }; }
macro_rules! order {
    (r#foo foo) => { 1 };
    (foo r#foo) => { 2 };
    (foo foo) => { 3 };
    (r#foo r#foo) => { 4 };
}
macro_rules! twice { ($i:ident) => { (order!($i $i), order!($i foo), order!(r#foo $i)) }; }
macro_rules! twice_raw { () => { (twice!(r#foo), twice!(foo)) }; }
macro_rules! between { ($($i:ident)*) => { [$(stringify!($i)) , *, stringify!($($i)r#sep*), stringify!($($i)sep*)] }; }
macro_rules! variable { () => { { let r#foo = 5; let bar = 6; foo + r#bar } }; }
// Several tokens at once: an expression, a group.
macro_rules! show { ($e:expr) => { stringify!($e) }; }
macro_rules! sum { () => { show!(r#foo + 1) }; }
macro_rules! is { ((r#foo)) => { "raw" }; ((foo)) => { "plain" }; }
macro_rules! pass { ($t:tt) => { is!($t) }; }
macro_rules! group { () => { [pass!((r#foo)), pass!((foo))] }; }
make!();
fn main() {
    println!("{} {:?}", sum!(), group!());
    println!("{:?} {} {}", writes!(), writes!(foo), writes!(r#foo));
    println!("{} | {}", shown!(), shows!(foo));
    println!("{} | {}", made!(@start back), made!(r#foo = foo));
    println!("{:?} {:?}", twice_raw!(), twice!(r#foo));
    println!("{:?} {}", between!(a r#b sep), variable!());
}
