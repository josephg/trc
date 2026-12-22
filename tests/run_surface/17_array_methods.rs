// Methods of arrays of any length, and that nothing is dropped twice or not at all.
static mut LOG: i32 = 0;
fn log() -> i32 { unsafe { LOG } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { unsafe { LOG = LOG * 10 + self.0; } } }
fn sum<const N: usize>(a: [i32; N]) -> i32 { let mut s = 0; for x in a { s += x; } s }
fn twice<T: Copy, const N: usize>(a: &[T; N]) -> [(T, T); N] { a.map(|x| (x, x)) }
struct Grid<const W: usize, const H: usize> { d: [[u8; W]; H] }
impl<const W: usize, const H: usize> Grid<W, H> {
    fn turn(&self) -> Grid<H, W> { Grid { d: std::array::from_fn(|y| std::array::from_fn(|x| self.d[x][y])) } }
}
fn main() {
    assert_eq!(sum([1, 2, 3].map(|x| x + 1)), 9);
    assert_eq!([1u8, 2].map(|x| x as i64 * 1000), [1000i64, 2000]);
    assert_eq!([(); 3].map(|_| 5), [5, 5, 5]);
    let none: [i32; 0] = [];
    assert_eq!(none.map(|x| x as u8).len(), 0);
    assert_eq!(twice(&['a', 'b'])[1], ('b', 'b'));
    {
        let a = [D(1), D(2), D(3)];
        let r = a.each_ref();
        assert_eq!(r[2].0, 3);
        let b = a.map(|d| { let n = d.0; (d, n + 3) });
        assert_eq!(log(), 0);
        assert_eq!(b[0].1, 4);
        for (d, n) in b { if n == 5 { break; } let _d = d; }
        assert_eq!(log(), 123);
    }
    assert_eq!(log(), 123);
    let g = Grid { d: [[1, 2, 3], [4, 5, 6]] }.turn();
    assert_eq!(g.d, [[1, 4], [2, 5], [3, 6]]);
    let mut a = [3, 4];
    for x in a.each_mut() { *x += 1; }
    a.as_mut_slice()[0] = 9;
    assert_eq!(a.as_slice(), &[9, 5][..]);
    assert!(a.iter().count() == 2 && a.len() == 2);
    let f: [usize; 4] = std::array::from_fn(|i| i * i);
    assert!(f == [0, 1, 4, 9] && f > [0, 1, 4, 8]);
}
