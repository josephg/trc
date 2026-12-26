// What a pattern binds is known to be `Copy` only by its later use: no move out of the value (monoio).
fn set(b: &mut Vec<u8>, n: usize) { b.resize(n, 1); }
fn read(r: Result<u32, String>) -> (Result<usize, String>, Vec<u8>) {
    let res = r.map(|v| v as _);
    let mut b = vec![];
    if let Ok(n) = res { set(&mut b, n); }
    (res, b)
}
fn by_match(r: Option<u32>, s: String) -> (Option<(u64, String)>, u64) {
    let res = r.map(|v| (v as _, s));
    let mut sum = 0u64;
    match res { Some((n, _)) => sum += n, None => {} }
    (res, sum)
}
fn by_field(v: u32, s: String) -> ((u64, String), u64) {
    let t = (v.into(), s);
    let n = t.0;
    let m: u64 = n;
    (t, m)
}
fn main() {
    println!("{:?} {:?}", read(Ok(3)), read(Err("no".into())));
    println!("{:?} {:?}", by_match(Some(4), "s".into()), by_field(5, "t".into()));
}
