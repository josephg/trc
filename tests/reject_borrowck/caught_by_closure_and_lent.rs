// E0505
fn main() {
    let mut b = String::from("b");
    for e in 0..2 { match e { 1 => b.push('c'), _ => {} } }
    let l = [&b].into_iter().find(|x| !x.is_empty());
    drop(b); //~ ERROR
    println!("{l:?}");
}
