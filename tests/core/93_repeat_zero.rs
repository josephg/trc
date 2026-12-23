// `[K; 0]` drops nothing if `K` is a constant, also one that is coerced; any other operand is made and dropped once.
use std::fmt::Display; struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } } impl Display for D { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self.0) } }
const K: D = D(1); const O: Option<Box<D>> = None; type T = D;
fn f(n: i32) -> D { D(n) }
fn main() {
    let _a: [D; 0] = [K; 0]; println!("a"); let _b: [D; 0] = [f(2); 0]; println!("b"); let _c: [D; 0] = [K as T; 0]; println!("c"); let _d = [(K) as T; 0]; println!("d");
    let _e: [Option<Box<D>>; 0] = [O; 0]; println!("e"); let _g: [Box<dyn Display>; 0] = [Box::new(f(3)) as Box<dyn Display>; 0]; println!("g"); let _h: [D; 0] = [f(4) as T; 0]; println!("h"); let _i: [D; 0] = [const { D(5) }; 0]; println!("i");
}
