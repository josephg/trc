// A `let` that a macro was given as a statement ends with the fragment, also without a `;`. An expression with attributes may be a statement.
macro_rules! block { ($s:stmt) => { { $s } } }
macro_rules! two { ($s:stmt; $t:stmt) => { { $s $t } } }
macro_rules! semi { ($s:stmt) => { { $s; } } }
macro_rules! inner { ({$e:expr}) => { inner!(x {$e}) }; (x {$e:expr}) => { { $e } } }

fn main() {
    block!(let _x = 5);
    block!(#[allow(unused)] let y = 5);
    semi!(let _z = 6);
    block!(println!("a"));
    two!(let a = 7; println!("{}", a + 1));
    let v = inner!({ #[allow(deprecated)] 9 });
    println!("{v}");
}
