// A closure without braces ends its own values, not those of the statement that it stands in.
struct O { bin: String, lib: String, about: String }

fn chosen(n: u32) -> O {
    let mut o = O { bin: String::new(), lib: "lib".into(), about: String::new() };
    for e in 0..n { match e { 1 => o.bin = "bin".into(), _ => {} } }
    o.about = [&o.bin, &o.lib].into_iter().find(|x| !x.is_empty()).cloned().unwrap_or_default();
    o
}
struct X { ret: u32, args: Vec<u32> }
fn count(v: &[X], from: usize) -> u32 {
    let mut n = 0;
    for i in from..v.len() {
        let x = X { ret: v[i].ret, args: v[i].args.clone() };
        if x.args.iter().chain([&x.ret]).any(|t| *t != 1 && { let mut l = vec![]; l.push(*t); !l.is_empty() }) { continue; }
        n += 1;
    }
    n
}

fn main() {
    println!("{} {}", chosen(1).about, chosen(2).about);
    let o = chosen(2);
    println!("{} {}", o.bin, o.lib);
    println!("{}", count(&[X { ret: 1, args: vec![1] }, X { ret: 2, args: vec![1] }, X { ret: 1, args: vec![] }], 0));
}
