type A = for<'b, 'a: 'b> fn(&'a u8, &'b u8); //~ ERROR bounds cannot be used in this context
fn main() { let _: Option<A> = None; }
