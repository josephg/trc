// What is not known yet of one value must not decide of what type numbers elsewhere are.
use std::collections::HashMap;
fn sums(l: &[u32]) -> bool { l.iter().copied().sum::<u32>() == (0..4).sum() }
struct Tree(Vec<f64>);
impl Tree {
    fn update(&mut self, i: usize, x: f64) -> Result<(), String> { self.0[i] = x; Ok(()) }
}
fn main() {
    println!("{}", sums(&[1, 2, 3]));
    let end = 3;
    let made: Vec<f64> = (0..end).map(|x| x as f64).collect();
    let mut tree = Tree(made);
    let mut weights = vec![0.0; end];
    for i in 0..end {
        tree.update(i, i as f64).unwrap();
        weights[i] = i as f64;
    }
    println!("{weights:?} {:?}", tree.0);
    let hour = "23".parse().ok().unwrap_or(0);
    let ok = (0..=24).contains(&hour) && (hour < 24 || hour == 0);
    let as_byte: i8 = hour;
    println!("{ok} {as_byte}");
    let sets = HashMap::from([("a".to_owned(), (1..=3).collect()), ("b".to_owned(), vec![2, 3])]);
    let mut all: Vec<_> = sets.into_iter().collect();
    all.sort();
    println!("{all:?}");
    let sets: HashMap<String, Vec<u32>> = HashMap::from([("a".to_owned(), (2..=9).step_by(2).collect()), ("b".to_owned(), vec![2, 3])]);
    println!("{:?}", sets["a"]);
}
