// Behind a wrong pattern the others are looked at, and the code they are for; the names in it have no type.
struct Pair(u8, u8);
fn main() {
    match Some(1u8) {
        Ok(a) => {
            let b: u16 = a;
            let c: u8 = "c";
        }
        Some(3u16) => {}
        Some("a") => {}
        None if 1 => {}
        _ => {}
    }
    if let Some(x) = Ok::<u8, u8>(1) {
        x.nothing();
        let y: u8 = "a";
    }
    for (i, j) in [1u8] {
        let y: u8 = "c";
        let k: u16 = j;
    }
    let (g, h, i) = (1u8, 2);
    let (g,) = (1u8, 2);
    let (g, h) = (1u8, 2);
    let j: u16 = g;
    let Pair(a, .., b, c) = Pair(1, 2);
    match Pair(1, 2) {
        Pair(a) => {}
        Pair(a, b, c) => {}
        Pair(..) => {}
    }
}
