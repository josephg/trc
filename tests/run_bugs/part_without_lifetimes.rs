// `x.n = f(&mut x)?.1`: what is taken of the result has no lifetime, so nothing is lent any more when it is written.
#[derive(Debug, PartialEq)]
struct Use<T> { index: Option<u32>, inline: Option<T> }
struct Names;
impl Names {
    fn find<'b, T: Clone>(&self, t: &'b mut Use<T>) -> Result<(&'b u32, Option<T>), String> { let i = t.inline.clone(); Ok((t.index.as_ref().ok_or("none")?, i)) }
    fn set<T: Clone>(&self, t: &mut Use<T>) -> Result<(), String> { t.inline = self.find(t)?.1; Ok(()) }
}
fn main() {
    let mut t = Use { index: Some(1), inline: Some(vec![1]) };
    assert_eq!(Names.set(&mut t), Ok(()));
    assert_eq!(t.inline, Some(vec![1]));
    assert_eq!(Names.set(&mut Use { index: None, inline: Some(2) }), Err("none".to_string()));
}
