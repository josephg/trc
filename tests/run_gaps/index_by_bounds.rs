// `HashMap<u8, _>` with `&&3`: only `&u8` can be meant.
use std::collections::*;
    fn main() { let mut m = BTreeMap::new();
    m.insert(String::from("a"), 2i32);
    let k = String::from("a");
    println!("{} {} {}", m[&k], m["a"], m[&*k]);
    let mut h: HashMap<u8, u8> = HashMap::new();
    h.insert(3, 4);
    let r = &&3;
    println!("{}", h[r]);
    }
