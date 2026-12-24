// An arm of another type than those before it is blamed, not the whole match.
fn main() {
    let x = 3;
    let _ = match x {
        1 => 1,
        2 => 2,
        _ => "three", //~ ERROR
    };
}
