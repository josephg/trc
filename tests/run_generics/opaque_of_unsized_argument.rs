use std::collections::HashMap;
fn main() {
    let mut m: HashMap<String, i32> = HashMap::new(); println!("{:?}", m.insert("a".into(), 2)); println!("{:?}", m.get("a"));
    let mut m: HashMap<u32, u32> = HashMap::new(); println!("{:?}", m.insert(5, 5)); println!("{:?}", m.get(&5));
}
