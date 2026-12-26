// E0502
struct Doc(Vec<u32>); struct Node<'a> { id: u32, doc: &'a Doc } impl Doc { fn root(&self) -> Node<'_> { Node { id: 0, doc: self } } } fn add<'i>(id: u32, d: &mut Doc, p: &'i str) -> u8 { d.0.push(id); let _ = p; 1 } fn ad(id: u32, d: &mut Doc, p: &str) -> u8 { d.0.push(id); let _ = p; 1 } fn ad3(id: u32, d: &mut Doc, p: u8) -> u8 { d.0.push(id); let _ = p; 1 } struct Two<'a>(u32, &'a Doc); fn two(d: &Doc) -> Two<'_> { Two(0, d) } fn put(a: &Doc, d: &mut Doc) {} fn put0(a: u32, d: &mut Doc) {}
fn j(mut d: Doc) { let t = two(&d); put0(t.0, &mut d); t.1; } //~ ERROR
fn main() {}
