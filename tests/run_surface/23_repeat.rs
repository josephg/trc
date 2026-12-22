// `[x; n]` needs `Copy` of `x` unless there is at most one, or `x` is a constant.
struct S(u8);
impl S { const K: S = S(4); }
const C: S = S(3);
trait T { const N: S; } impl T for u8 { const N: S = S(9); }
fn one(s: S) -> [S; 1] { [s; 1] }
fn none(s: S) -> [S; 0] { [s; 0] }
fn param<X: Copy, const N: usize>(x: X) -> [X; N] { [x; N] }
macro_rules! three { ($e:expr) => { [$e; 3] } }
fn main() {
    assert!([(C); 2][1].0 == 3 && [((S::K)); 2][1].0 == 4 && three!(C)[2].0 == 3 && three!((S::K))[2].0 == 4);
    assert!([self::C; 2][1].0 == 3);
    let (a, b, c, d) = ([C; 3], [S::K; 2], [const { S(5) }; 4], [<u8 as T>::N; 2]);
    assert!(a[2].0 + b[1].0 + c[3].0 + d[0].0 == 21);
    let e: [S; 1] = [S(6); _];
    assert!(one(S(1))[0].0 == 1 && none(S(1)).len() == 0 && e[0].0 == 6);
    let r = &a[0];
    let l = [r; 5];
    assert!(l[4].0 == 3 && param::<_, 3>('x') == ['x', 'x', 'x'] && [(1, 'a'); 2] == [(1, 'a'), (1, 'a')]);
    let f = [|x: i32| x + 1; 2];
    let g = [None::<u8>; 3];
    assert!(f[1](1) == 2 && g[2].is_none());
    let mut z = [Default::default(); 2]; z[0] = 7u16;
    assert!(z == [7, 0]);
}
