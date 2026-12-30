// The guard of an arm may have several conditions with `let` in all editions.
fn main() {
    let o = Some(3);
    match o {
        Some(x) if let Some(y) = o && y > 2 && let 3 = x => println!("{x} {y}"),
        _ => {}
    }
}
