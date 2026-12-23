//! Matrices as `Vec<f64>` and as `Vec<Vec<f64>>`: product, transposition, elimination, with `Index` and with iterators.
static mut SIZE: usize = 200;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// A small random generator (xorshift).
struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s } }
use std::ops::{Index, IndexMut};

#[derive(Clone)]
struct Matrix { rows: usize, cols: usize, data: Vec<f64> }
impl Index<(usize, usize)> for Matrix { type Output = f64; fn index(&self, (i, j): (usize, usize)) -> &f64 { &self.data[i * self.cols + j] } }
impl IndexMut<(usize, usize)> for Matrix { fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut f64 { &mut self.data[i * self.cols + j] } }
impl Matrix {
    fn new(rows: usize, cols: usize) -> Self { Matrix { rows, cols, data: vec![0.0; rows * cols] } }
    fn random(n: usize, r: &mut Rng) -> Self { Matrix { rows: n, cols: n, data: (0..n * n).map(|_| (r.next() % 1000) as f64 / 64.0).collect() } }
    fn transposed(&self) -> Self { let mut m = Matrix::new(self.cols, self.rows); for i in 0..self.rows { for j in 0..self.cols { m[(j, i)] = self[(i, j)]; } } m }
    fn times(&self, o: &Matrix) -> Self {
        let mut m = Matrix::new(self.rows, o.cols);
        for i in 0..self.rows { for k in 0..self.cols { let x = self[(i, k)]; for j in 0..o.cols { m[(i, j)] += x * o[(k, j)]; } } }
        m
    }
    fn rows(&self) -> Vec<Vec<f64>> { self.data.chunks(self.cols).map(|r| r.to_vec()).collect() }
}
fn times(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    a.iter().map(|r| b.iter().map(|c| r.iter().zip(c).map(|(x, y)| x * y).sum()).collect()).collect()
}
fn determinant(mut m: Vec<Vec<f64>>) -> f64 {
    let n = m.len();
    let mut d = 1.0;
    for i in 0..n {
        let p = (i..n).fold(i, |a, b| if m[b][i].abs() > m[a][i].abs() { b } else { a });
        if p != i { m.swap(p, i); d = -d; }
        let row = m[i].clone();
        d *= row[i] / 8.0;
        for r in m[i + 1..].iter_mut() { let f = r[i] / row[i]; for j in i..n { r[j] -= f * row[j]; } }
    }
    d
}
fn main() {
    let n = size();
    let mut r = Rng { s: 31337 };
    let (a, b) = (Matrix::random(n, &mut r), Matrix::random(n, &mut r));
    let mut sum = 0.0;
    for _ in 0..3 {
        let c = a.times(&b);
        let d = times(&a.rows(), &b.transposed().rows());
        sum += c.data.iter().zip(d.iter().flat_map(|r| r.iter())).map(|(x, y)| (x - y).abs()).sum::<f64>() + c[(n / 2, n / 3)];
    }
    println!("{sum:.3} {}", determinant(a.rows()) > 0.0);
}
