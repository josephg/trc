// E0499
// Each round gives the variable a new closure, but the old one lives on in the list.
fn main() {
    let mut s = String::new();
    let mut l = vec![];
    for _ in 0..2 {
        let x = &mut s; //~ ERROR
        let f = move || x.push('a');
        l.push(f);
    }
    for mut f in l { f(); }
}
