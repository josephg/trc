// What only follows from a wrong declaration is not told: neither uses of its name nor what its type cannot do.
struct Holder {
    value: Missing,
    list: Vec<Missing>,
}

trait Tr {
    fn get(&self) -> Lost;
}

impl Tr for Holder {
    fn get(&self) -> Lost {
        self.value.clone()
    }
}

fn make(x: Gone) -> Gone {
    x + 1
}

fn uses(h: &Holder) -> u32 {
    let a = make(3);
    let b = h.value + 1;
    for x in &h.list {
        x.print();
    }
    let c = h.get();
    c.0 + a.len() + b
}

fn main() {
    let y: u8 = 'c';
}
