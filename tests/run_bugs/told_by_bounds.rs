// flags: --edition 2021
// Lifetimes and types that only the bounds tell, also in the `where` behind a tuple struct and in what an `Fn` returns.
use std::collections::HashMap;
use std::fmt::Debug;
struct Copying<'a, I, V>(I) where V: 'a, I: Iterator<Item = (&'a String, &'a V)>;
impl<'a, I, V> Iterator for Copying<'a, I, V> where V: 'a + Clone, I: Iterator<Item = (&'a String, &'a V)> {
    type Item = (String, V);
    fn next(&mut self) -> Option<(String, V)> {
        self.0.next().map(|(a, b)| (a.clone(), b.clone()))
    }
}
#[derive(Clone, Debug)]
struct Reader<'a, 's, F> where F: Clone + Fn(&'a str) -> Option<&'s [u8]> {
    of: &'a str,
    get: F,
}
fn main() {
    let mut m = HashMap::new();
    m.insert("a".to_string(), 7);
    for x in Copying(m.iter()) { println!("{x:?}"); }
    let bytes = vec![1u8, 2];
    let r = Reader { of: "x", get: |_: &str| Some(&bytes[..]) };
    println!("{:?} {}", (r.get)(r.of), r.of);
}
