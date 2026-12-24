// What has `Index` but no `IndexMut` is blamed where it is changed, not at the fn.
struct Row([u8; 2]);

impl std::ops::Index<usize> for Row {
    type Output = u8;
    fn index(&self, i: usize) -> &u8 {
        &self.0[i]
    }
}

fn main() {
    let mut row = Row([1, 2]);
    let first = row[0];
    row[1] = first; //~ ERROR
}
