// `as _` to a number the type of which is still open.
#[derive(Clone, Copy, Debug, PartialEq, Default)] struct S<T> { g: u32, v: Option<T> }
fn put<T: Copy>(s: &mut [S<T>], v: T) -> Option<u32> { s.iter_mut().find(|x| x.v.is_none()).map(|x| { x.v = Some(v); x.g += 1; x.g }) }
fn main() {
    let mut s = [S::default(); 5];
    let m = &mut s[..];
    put(m, 42).unwrap(); let k = put(m, 'K' as _);
    put(m, 300i16 as _); put(m, true as _); put(m, 7.9f32 as _);
    let q = put(m, 0x9999);
    println!("{:?} {:?} {}", k, q, m[1].v == Some('K' as _));
    println!("{:?}", m);
    let u: u32 = m[0].v.unwrap(); println!("{}", u);
    let mut v = vec![1]; v.push('a' as _); v.push(-1i8 as _); let w: Vec<u64> = v; println!("{:?}", w);
}
