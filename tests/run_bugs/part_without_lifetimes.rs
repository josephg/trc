// `x.n = f(&mut x)?.1`: what is taken of the result has no lifetime, so nothing is lent any more when it is written. The same if it has others than what was lent.
#[derive(Debug, PartialEq)]
struct Use<T> { index: Option<u32>, inline: Option<T> }
struct Names;
impl Names {
    fn find<'b, T: Clone>(&self, t: &'b mut Use<T>) -> Result<(&'b u32, Option<T>), String> { let i = t.inline.clone(); Ok((t.index.as_ref().ok_or("none")?, i)) }
    fn set<T: Clone>(&self, t: &mut Use<T>) -> Result<(), String> { t.inline = self.find(t)?.1; Ok(()) }
}
#[derive(Debug, Clone, PartialEq)]
struct Name<'a>(&'a str);
fn take<'a, 'b>(t: &'b mut Use<Name<'a>>) -> Option<(&'b u32, Option<Name<'a>>)> { Some((t.index.as_ref()?, t.inline.take())) }
fn again<'a>(l: &mut [Use<Name<'a>>]) -> Option<()> { for t in l { t.inline = take(t)?.1; } Some(()) }
fn main() {
    let text = String::from("name");
    let mut l = [Use { index: Some(1), inline: Some(Name(&text)) }, Use { index: Some(2), inline: None }];
    assert_eq!(again(&mut l), Some(()));
    assert_eq!(l[0].inline, Some(Name("name")));
    let mut t = Use { index: Some(1), inline: Some(vec![1]) };
    assert_eq!(Names.set(&mut t), Ok(()));
    assert_eq!(t.inline, Some(vec![1]));
    assert_eq!(Names.set(&mut Use { index: None, inline: Some(2) }), Err("none".to_string()));
}
