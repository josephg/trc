// Iterators over slices and strings may go to another thread if the elements may.
fn send<T: Send>(t: T) -> T { t } fn sync<T: Sync>(t: T) -> T { t }
fn main() {
    let mut a = [3u8, 4];
    println!("{} {}", send(sync(a.iter())).sum::<u8>(), send(a.iter().rev()).count());
    for x in send(sync(a.iter_mut().enumerate())) { *x.1 += x.0 as u8; }
    println!("{a:?} {:?} {}", send(sync("ab".chars())).next(), send("a b".split_whitespace()).count());
}
