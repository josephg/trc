// E0506
// One closure type in two variables: that the first one gets a new value ends nothing for the second one.
fn main() {
    let mut n = [1, 2];
    let mut f;
    let mut g = None;
    for i in 0..2 {
        n[0] = 5; //~ ERROR
        let r = &n[0];
        f = move || *r;
        if i == 0 { g = Some(f); }
        println!("{}", f());
    }
    println!("{}", g.unwrap()());
}
