// An array of a type that only the parts of the pattern tell.
#[derive(Default, Debug, PartialEq)]
struct Text(String);
fn one() { let a: i32; let b; [a, b] = Default::default(); assert_eq!((a, b), (0, 0)); }
fn two() { let a: i32; let b; (a, b) = Default::default(); let _: (i32, i32) = (a, b); }
fn three() { let a: i32; let b; [b, .., a] = [1, 2, 3, 4]; assert_eq!((a, b), (4, 1)); }
fn hint() { let a: [_; 3]; let b; [a, b] = Default::default(); let x: i32 = b[1]; assert_eq!((a, x), ([0; 3], 0)); }
fn nested() { let a: i32; [[a, _, _], _, _] = Default::default(); assert_eq!(a, 0); }
fn owned() {
    let (mut a, b) = (Text("a".into()), String::from("b"));
    let c;
    [a, _, c] = Default::default();
    assert_eq!((a, b, c), (Text(String::new()), "b".into(), Text(String::new())));
}
fn from() -> Result<(), std::array::TryFromSliceError> {
    let (a, b): (u8, u8);
    let l = [1u8, 2];
    [a, b] = l[..].try_into()?;
    assert_eq!((a, b), (1, 2));
    Ok(())
}
fn main() { in_struct(); one(); two(); three(); hint(); nested(); owned(); from().unwrap(); println!("done"); }
struct Pair<T>([T; 2]);
impl<T: Default + Copy> Default for Pair<T> { fn default() -> Self { Pair([Default::default(); 2]) } }
fn in_struct() { let a: i32; let b; Pair([a, b]) = Default::default(); println!("{a} {b}"); let c: u8; Pair([_, c]) = Default::default(); println!("{c}"); }
