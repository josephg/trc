// `K { a }` where `a` is a constant, a unit struct or a variant: that, in expressions and in patterns.
#![allow(non_upper_case_globals, non_camel_case_types)]
const foo: i32 = 1; static bar: i32 = 4; #[derive(Debug, Clone, Copy, PartialEq)] struct unit; #[derive(Debug, PartialEq)] enum E { on, off(i32) } use E::*;
struct T { foo: i32, x: i32 } #[derive(Debug)] struct U { unit: unit, on: E } struct F { f: fn() -> i32, off: fn(i32) -> E, bar: i32 } fn f() -> i32 { 7 }
fn e(t: T) -> i32 { match t { T { foo, x: 5 } => 1, T { foo, x } if x > 5 => x, T { x, .. } => -x } }
fn main() {
    println!("{} {} {}", e(T { foo: 2, x: 5 }), e(T { foo, x: 5 }), e(T { foo, x: 9 }));
    let u = U { unit, on }; println!("{u:?}"); let U { unit, on: _ } = u; match &u { U { on, .. } => println!("on"), _ => println!("off") }
    let g = F { f, off, bar }; println!("{} {:?} {}", (g.f)(), (g.off)(3), g.bar); let y = 3; let c = move || { let t = T { foo, x: y }; t.foo + t.x }; println!("{}", c()); let _ = unit;
}
