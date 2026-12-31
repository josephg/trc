// A fn that calls itself with the opaque type that it gives.
struct Sum(u32);
impl Sum {
    fn build<'a>(&mut self, mut words: impl Iterator<Item = &'a str> + 'a) -> Option<impl Iterator<Item = &'a str> + 'a> {
        let word = words.next()?;
        match word {
            "skip" => self.build(words),
            "end" => Some(words),
            "in" => {
                let mut inner = Sum(0);
                let rest = inner.build(words);
                self.0 += inner.0 * 10;
                self.build(rest?)
            }
            n => {
                self.0 += n.parse::<u32>().unwrap();
                self.build(words)
            }
        }
    }
}
fn main() {
    let mut sum = Sum(0);
    let rest = sum.build("1 in 2 3 end skip 4 end e f".split(' ')).map(|rest| rest.collect::<Vec<_>>());
    println!("{} {rest:?}", sum.0);
}
