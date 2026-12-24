fn f<A>() -> A { loop {} }
fn main() {
    let _ = f; //~ ERROR
}
