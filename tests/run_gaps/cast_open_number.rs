// What a cast says of a number whose type is open is settled later.
trait Named { fn name(&self) -> &'static str; }
impl Named for u32 { fn name(&self) -> &'static str { "u32" } }
#[allow(overflowing_literals)]
fn main() {
    let x = 300;
    let d = &x as &dyn Named;
    assert_eq!(d.name(), "u32");
    let y: u32 = x;
    let z = 300;
    let w: u32 = z;
    assert_eq!((&z as &dyn Named).name(), "u32");
    assert_eq!(y, w);
    // A number that is cast itself is an `f64` or `i32` if nothing says more.
    let f = 0.5 as f32;
    let mut l = [1.0f32];
    l[0] = 0.25 as (f32);
    assert_eq!((f, l[0], 3.7 as i32, 300 as u8 as char), (0.5, 0.25, 3, ','));
    // Both arrays turn out to be of `u8` only later.
    let (a, b) = ([1, 2, 3], [4, 5]);
    let mut v: Vec<*const [u8]> = vec![&a[..]];
    let p = &a as *const [u8] as *const u8 as usize;
    let q = &b as *const [u8] as *const u8 as usize;
    v.insert(0, &b);
    assert!(p != q && v.len() == 2);
}
