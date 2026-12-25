// The parameters of a closure come from the bound that says them, also if it is not the first.
trait Trait<'a> { type Assoc; }
impl<'a, F> Trait<'a> for F { type Assoc = u32; }
fn call<F>(f: F) where F: for<'a> Fn(<F as Trait<'a>>::Assoc) + Fn(u32) { let _ = f; }
fn main() {
    call(move |x| { let y: u64 = x.into(); println!("{y}"); });
    println!("fine");
}
