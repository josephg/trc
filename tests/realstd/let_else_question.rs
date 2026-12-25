// `else { Err(..)? }` never comes back, though only its type says so: what the `let` binds is there behind it.
struct Name(String);
impl Name { fn len(self) -> usize { self.0.len() } }

fn pairs(l: Vec<Name>) -> Result<usize, String> {
    let (mut l, mut n) = (l.into_iter(), 0);
    while let Some(a) = l.next() {
        let Some(b) = l.next() else { Err("odd".to_string())? };
        n += a.len() * b.len();
    }
    Ok(n)
}

fn main() {
    let names = |l: &[&str]| l.iter().map(|s| Name(s.to_string())).collect::<Vec<_>>();
    println!("{:?} {:?}", pairs(names(&["ab", "cde"])), pairs(names(&["a", "b", "c"])));
}
