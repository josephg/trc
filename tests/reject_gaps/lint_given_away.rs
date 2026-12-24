#![deny(dropping_references, dropping_copy_types, forgetting_references, forgetting_copy_types)]
use std::mem::forget;
struct S;
fn some<T: Copy, U>(t: T, u: U) {
    drop(&u); //~ ERROR calls to `std::mem::drop` with a reference
    drop(t); //~ ERROR calls to `std::mem::drop` with a value that implements `Copy`
    drop(u);
}
fn main() {
    some(1, S);
    drop(S);
    let x = &mut S;
    forget(x); //~ ERROR calls to `std::mem::forget` with a reference
    std::mem::forget((1, 'a')); //~ ERROR calls to `std::mem::forget` with a value that implements `Copy`
    match 3 { 0 => drop(String::new()), 1 => drop("a".len()), _ => drop(4) } //~ ERROR calls to `std::mem::drop` with a value that implements `Copy`
}
