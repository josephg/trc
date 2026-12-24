// `let k;` for what has numbers of a type not known yet: a place like any other, that nothing is moved out of by a pattern without such names.
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() {
    { let k; k = [(D(80), 1), (D(81), 2)]; let j; [_, (_, j)] = k; println!("{j}"); }
    { let k; k = [(D(82), 1), (D(83), 2)]; let j; let d; [(d, _), (_, j)] = k; println!("{j} {}", d.0); }
    { let mut k; k = (D(84), 1); k.1 += 2; let r = &k; println!("{} {}", r.0.0, r.1); }
    { let mut k; k = [(D(85), 1)]; k[0].0 = D(86); let (d, n) = { let [x] = k; x }; println!("{} {n}", d.0); }
    { let k; k = Some((D(87), 1)); if let Some((_, n)) = k { println!("{n}"); } match k { Some((d, 1)) => println!("{}", d.0), _ => println!("other") } }
}
