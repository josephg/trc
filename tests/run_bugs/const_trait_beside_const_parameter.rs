// With the feature, headers are looked at for `[const]`: also those whose parameters have a `const` among them.
#![feature(const_trait_impl)]
struct Row<const N: usize>([u8; N]);
trait Count<const M: usize> {
    fn count(&self) -> usize;
}
impl<const N: usize, const M: usize> Count<M> for Row<N> {
    fn count(&self) -> usize {
        self.0.len() + M
    }
}
impl<const N: usize> Row<N> {
    fn first(&self) -> u8 {
        self.0[0]
    }
}
fn main() {
    let row = Row([3, 4]);
    println!("{} {}", <Row<2> as Count<5>>::count(&row), row.first());
}
