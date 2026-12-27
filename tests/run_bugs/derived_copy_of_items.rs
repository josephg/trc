// What `derive(Clone, Copy)` asks of `S::Item` in a field holds here, also in generic code, for open types and for a
// type that comes back to itself.
trait Has {
    type Item;
}
impl Has for u8 {
    type Item = String;
}
impl Has for u16 {
    type Item = u64;
}
#[derive(Clone, Copy, Debug)]
struct Direct<S: Has>(S::Item);
#[derive(Clone, Debug)]
struct Nested<S: Has> {
    of: Vec<(S::Item, u8)>,
}
#[derive(Clone, Debug)]
struct Tree<S: Has> {
    kids: Vec<Tree<S>>,
    of: Option<S::Item>,
}
#[derive(Clone, Debug)]
struct Me;
impl Has for Me {
    type Item = Box<Tree<u8>>;
}
fn twice<S: Has + Copy>(d: Direct<S>) -> (Direct<S>, Direct<S>)
where
    S::Item: Copy,
{
    (d, d)
}
fn cloned<S: Has + Clone>(d: &Nested<S>) -> Nested<S>
where
    S::Item: Clone,
{
    d.clone()
}
fn main() {
    let d = Direct::<u16>(1);
    let (a, b) = twice(d);
    println!("{:?} {:?} {:?}", a.0, b.0, d.0);
    println!("{:?}", Direct::<u8>("a".into()).clone().0);
    println!("{:?}", cloned(&Nested::<u8> { of: vec![("b".into(), 1)] }).of);
    let leaf = Tree::<u8> { kids: vec![], of: Some("c".into()) };
    let tree = Tree::<Me> { kids: vec![], of: Some(Box::new(Tree { kids: vec![leaf], of: None })) };
    println!("{:?}", tree.clone().of.unwrap().kids[0].of);
    let mut numbers = [1, 2, 3].iter().map(|x| x * 2).peekable();
    numbers.peek();
    println!("{:?} {:?}", numbers.clone().collect::<Vec<_>>(), numbers.next());
    let open = (0..3).peekable();
    println!("{}", open.clone().sum::<u8>());
}
