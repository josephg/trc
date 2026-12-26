// A method of slices called on an array makes a slice of the `&mut` first: that is no longer a borrow that waits for the
// call, as it is with a slice or a `Vec`.
struct Row([usize; 4]);
struct All<'a> {
    row: &'a mut Row,
    boxed: Box<[usize; 4]>,
    n: usize,
}
impl All<'_> {
    fn n(&self) -> usize {
        self.n
    }
    fn behind_a_field(&mut self) {
        self.row.0.swap(self.row.0.len(), 1); //~ ERROR cannot borrow `self.row.0` as immutable
    }
    fn an_element(&mut self) {
        self.row.0.swap(self.row.0[0], 1); //~ ERROR cannot use `self.row.0[_]` because it was mutably borrowed
    }
    fn in_a_box(&mut self) {
        self.boxed.swap(self.boxed.len(), 1); //~ ERROR cannot borrow `*self.boxed` as immutable
    }
    fn by_another_method(&mut self) {
        self.row.0.swap(self.n(), 1); //~ ERROR cannot borrow `*self` as immutable
    }
    fn another_field(&mut self) {
        self.row.0.swap(self.n, 1);
    }
}
fn a_variable(mut row: [usize; 4]) {
    row.swap(row.len(), 1); //~ ERROR cannot borrow `row` as immutable
}
fn a_reference(row: &mut [usize; 4]) {
    row.fill(row.len()); //~ ERROR cannot borrow `*row` as immutable
}
fn slices_wait(row: &mut [usize], list: &mut Vec<usize>) {
    row.swap(row.len() - 1, 0);
    list.push(list.len());
}
fn main() {}
