// An operator on a reference to a number is a call for rustc: nothing is said of what fails for certain in it.
fn main() {
    let (r, n) = (&1u32, std::env::args().count());
    let v = [1u32, 2];
    if n > 5 {
        println!("{}", r << -1);
        println!("{}", &5u8 / 0);
        println!("{}", v.iter().map(|x| x << 40).sum::<u32>());
        println!("{}", v.iter().map(|x| x % 0).sum::<u32>());
        for x in &v {
            println!("{}", x >> 32);
        }
        let mut c = 1u8;
        c <<= &9;
        println!("{c}");
    }
    println!("{}", r << 3);
}
