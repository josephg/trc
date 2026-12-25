// Variables declared by the pattern of an array, and given values later.
fn main() {
    let [a, b];
    if std::env::args().count() == 1 { a = 1; b = 2u8; } else { a = 3; b = 4; }
    let [c, mut d]: [i64; 2];
    c = 5;
    d = 6;
    d += c;
    let ([e, (f, _)], g): ([(String, i32); 2], u8);
    e = ("e".to_string(), 1);
    f = "f".to_string();
    g = 9;
    println!("{a} {b} {d} {e:?} {f} {g}");
}
