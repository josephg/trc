// `arithmetic_overflow` is an error, so it must see no more than rustc's lint: a variable that is written twice is
// known only up to the next operation that may panic, and one that is lent not at all.
fn main() {
    if std::env::args().count() > 5 {
        let mut s = 200u8;
        let mut v = s;
        v += 40;
        s ^= v;
        let mut w = s;
        w += 100;
        s ^= w;
        let mut z = 250u8;
        z += 3;
        z += 3;
        println!("{s} {z}");
        let lent = 255u8;
        println!("{lent}");
        println!("{}", lent + 1);
    }
    println!("ends");
}
