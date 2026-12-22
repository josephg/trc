// E0282: nothing fixes the type argument of a fn item
fn id<T>(t: T) -> T {
    t
}
fn main() {
    let f = id;
}
