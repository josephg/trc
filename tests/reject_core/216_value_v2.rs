// E0277
fn num(n: usize) { let _ = n; }
struct F<T: ?Sized>(T); fn main() { let f: F<[isize; 3]> = F([5, 6, 7]); let g: &F<[isize]> = &f; let h: &F<F<[isize]>> = &F(*g); }
