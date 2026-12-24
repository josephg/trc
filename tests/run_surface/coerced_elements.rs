// What the elements of an array become, and what is on the right of `==`.
#[derive(Debug, PartialEq)] struct P(u8);
impl PartialEq<u8> for P { fn eq(&self, o: &u8) -> bool { self.0 == *o } }
fn g<T: std::fmt::Debug>(a: [T; 2]) -> [T; 2] { println!("{a:?}"); a }
fn h<T: Default + std::fmt::Debug>(a: [T; 2], b: T) { println!("{a:?} {b:?}"); }
fn main() {
    let s = String::from("x"); let v = vec![1u8, 2];
    g([&s, "abc"]); g([&v[..1], &v]); g([&v, &v[..1]]); g(["q", &s]);
    h([1, 2], 3u8); h([Default::default(), 2], 3u8); h([None, Some(1)], Some(2i64));
    let r: [&dyn std::fmt::Debug; 2] = g([&1, &"a"]); println!("{r:?}");
    let mut w = vec![vec![], vec![1u8]]; w.push(vec![3]); println!("{w:?}");
    assert_eq!([P(1), P(2)], [1, 2]); assert_eq!([P(1)], [P(1)]);
    assert_eq!([s.clone()], ["x"]); assert_eq!(&[s.clone()], &["x"]); assert!([[s.clone()]] == [["x"]]);
    assert_eq!([Some(1u8)], [Some(1)]); assert_eq!([(1u8, "a")], [(1, "a")]); assert_eq!([s.clone(), s.clone()][..], ["x", "x"]);
    assert_ne!([vec![1u8]], [vec![2]]); assert_eq!([v.clone()], [[1, 2]]);
    let a = vec![&s, "abc"]; let b = <[_]>::into_vec(Box::new([&s, "abc"])); println!("{a:?} {b:?}");
    let x = loop { break if false { break [String::from("Hello")] } else { ["Yes".into()] }; }; assert_eq!(x, ["Yes"]);
    let x = loop { if false { break [String::from("Hello")]; } else { break Default::default(); }; }; assert_eq!(x, [""]);
    let (c, mut d); (c, d) = ("c".to_owned(), "d".to_owned()); (d, ..) = (c + &d, 1); println!("{d}"); (..) = (); let e; ((e, .., _), .., (..)) = ((4, 5), ()); println!("{e}");
    let f: [fn(i32) -> i32; 2] = [|x| x + 1, |x| x * 2]; println!("{}", f[1](4));
}
