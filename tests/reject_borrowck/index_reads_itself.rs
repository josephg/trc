// E0503
// An own `IndexMut` has it borrowed while the index is read.
struct V { n: usize, l: [i32; 3] }
impl std::ops::Index<usize> for V { type Output = i32; fn index(&self, i: usize) -> &i32 { &self.l[i] } }
impl std::ops::IndexMut<usize> for V { fn index_mut(&mut self, i: usize) -> &mut i32 { &mut self.l[i] } }
fn main() {
    let mut v = V { n: 1, l: [0; 3] };
    v[v.n] = 3; //~ ERROR
    println!("{}", v.l[1]);
}
