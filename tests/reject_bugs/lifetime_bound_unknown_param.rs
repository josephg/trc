// `$allow` is no parameter of the macro, and is not left out either.
macro_rules! made {
    ($l:lifetime) => {
        fn f<$l: $allow>(s: &$l str) -> &$l str { //~ ERROR cannot find macro parameter `$allow` in this scope
            s
        }
    };
}
made!('a);

fn main() {
    f("x");
}
