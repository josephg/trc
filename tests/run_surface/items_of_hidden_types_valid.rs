// Bounds on the items of an `impl Trait`, and one in a fn whose bounds are on types that have impls: neither has a trait of its own.
trait Item {
    type Of;
}
impl<T> Item for Vec<T> {
    type Of = T;
}

fn numbers() -> impl Iterator<Item: Clone + std::fmt::Debug> {
    vec![1, 2].into_iter()
}

fn hidden<'a>(l: &'a [u8]) -> impl Iterator<Item = &'a u8> + 'a {
    l.iter()
}

fn first<'a>(l: &'a [u8]) -> Option<&'a u8>
where
    Vec<&'a u8>: Item,
{
    let mut i = hidden(l);
    i.next()
}

fn main() {
    for n in numbers() {
        assert_eq!(format!("{:?}", n.clone()).len(), 1);
    }
    assert_eq!(first(&[7, 8]), Some(&7));
}
