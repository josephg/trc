// The impl for the associated type of a parameter that the trait tells (rkyv).
trait Archive { type Archived; }
trait Read<T> { fn read(&self) -> T; }
trait ReadUnsized<T: ?Sized> { fn read_unsized(&self) -> String; }
impl<T: Archive + std::fmt::Debug> ReadUnsized<T> for T::Archived where T::Archived: Read<T> {
    fn read_unsized(&self) -> String { format!("one {:?}", self.read()) }
}
impl<T: Read<U>, U: std::fmt::Debug> ReadUnsized<[U]> for [T] {
    fn read_unsized(&self) -> String { format!("{} of {:?}", self.len(), self.iter().map(|x| x.read()).collect::<Vec<U>>()) }
}
impl ReadUnsized<str> for str { fn read_unsized(&self) -> String { self.into() } }
#[derive(Debug)] struct Node(u8); struct ArchivedNode(u8);
impl Archive for Node { type Archived = ArchivedNode; }
impl Read<Node> for ArchivedNode { fn read(&self) -> Node { Node(self.0) } }
struct ArchivedBox<T: ?Sized>(Box<T>);
impl<T: Archive> Archive for Box<T> { type Archived = ArchivedBox<T::Archived>; }
impl<T: Archive> ArchivedBox<T> { fn all<U: ?Sized>(&self) -> String where T: ReadUnsized<U> { ReadUnsized::<U>::read_unsized(&*self.0) } }
impl Archive for ArchivedNode { type Archived = (); }
fn generic<T: Archive>(x: &T::Archived) -> String where T::Archived: ReadUnsized<T> { x.read_unsized() }
fn main() {
    println!("{}", ReadUnsized::<Node>::read_unsized(&ArchivedNode(3)));
    println!("{}", ReadUnsized::<[Node]>::read_unsized(&[ArchivedNode(4), ArchivedNode(5)][..]));
    println!("{} {}", ArchivedBox(Box::new(ArchivedNode(6))).all::<Node>(), generic::<Node>(&ArchivedNode(7)));
    println!("{}", ReadUnsized::<str>::read_unsized("text"));
}
