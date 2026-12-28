struct Item { name: String, price: u32, tags: Vec<String> }
impl Item { fn new(name: &str, price: u32) -> Item { Item { name: String::from(name), price, tags: Vec::new() } } fn tag(mut self, t: &str) -> Item { self.tags.push(t.to_string()); self } }
struct Shop { items: Vec<Item>, sold: Vec<(String, u32)> }
impl Shop {
    fn new() -> Shop { Shop { items: Vec::new(), sold: Vec::new() } }
    fn add(&mut self, i: Item) -> &mut Shop { self.items.push(i); self }
    fn total(&self) -> u32 { self.items.iter().map(|i| i.price).fold(0, |a, b| a + b) }
    fn sell(&mut self, name: &str) -> Option<u32> {
        let mut at = None;
        for (n, i) in self.items.iter().enumerate() { if i.name == name { at = Some(n); break; } }
        let Item { name, price, tags } = self.items.remove(at?);
        println!("sold {} with {} tags for {:>5}", name, tags.len(), price);
        self.sold.push((name, price));
        Some(price)
    }
}
fn words(s: &str) -> Vec<String> { let mut l = Vec::new(); let mut w = String::new(); for b in s.as_bytes().iter() { if *b == b' ' { if !w.is_empty() { l.push(w); w = String::new(); } } else { w.push(*b as char); } } if !w.is_empty() { l.push(w); } l }
fn main() {
    let mut s = Shop::new();
    s.add(Item::new("pen", 3).tag("blue").tag("thin")).add(Item::new("ink", 12)).add(Item::new("map", 40).tag("old"));
    println!("total {}", s.total());
    println!("{:?} {:?} {:?}", s.sell("ink"), s.sell("cup"), s.sell("map"));
    println!("left {} sold {:?} total {}", s.items.len(), s.sold, s.total());
    let l = words("the quick  brown fox");
    println!("{:?} {}", l, l.iter().map(|w| w.len()).filter(|n| *n > 3).count());
    let up: Vec<String> = l.iter().rev().map(|w| format!("<{}:{}>", w, w.len())).collect();
    println!("{:?}", up);
    let r: Result<u32, String> = s.sell("pen").ok_or_else(|| String::from("none"));
    match &r { Ok(n) => println!("ok {}", n), Err(e) => println!("err {}", e) }
}
