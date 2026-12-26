// Parentheses around what is given to a macro as an expression are looked at where the macro puts it.
#![allow(unused)]
#![deny(unused_parens)]
macro_rules! lets { ($e:expr) => { let x = $e; }; }
macro_rules! call { ($e:expr) => { id($e) }; }
macro_rules! two { ($e:expr) => { add($e, $e) }; }
macro_rules! ret { ($e:expr) => { return $e }; }
macro_rules! ifs { ($e:expr) => { if $e { 1 } else { 2 } }; }
macro_rules! nest { ($e:expr) => { call!($e) }; }
macro_rules! tts { ($($e:tt)*) => { id($($e)*) }; }
macro_rules! idx { ($e:expr) => { [1, 2][$e] }; }
macro_rules! own { ($e:expr) => { id(($e)) }; }
macro_rules! block { ($e:expr) => { { $e } }; }
macro_rules! whi { ($e:expr) => { while $e {} }; }
macro_rules! met { ($e:expr) => { 1i32.max($e) }; }
fn id(x: i32) -> i32 { x }
fn add(x: i32, y: i32) -> i32 { x }
fn r() -> i32 { ret!((1)) } //~ ERROR
fn main() {
    lets!((1)); //~ ERROR
    call!((2)); //~ ERROR
    two!((3)); //~ ERROR
    ifs!((true)); //~ ERROR
    nest!((4));
    tts!((5)); //~ ERROR
    tts!((5 + 1), ); //~ ERROR
    idx!((1)); //~ ERROR
    own!(6);
    own!((7));
    block!((8)); //~ ERROR
    whi!((false)); //~ ERROR
    met!((9)); //~ ERROR
    call!((1 + 2)); //~ ERROR
    call!(((1))); //~ ERROR
}
