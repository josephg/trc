trait Animal {
    fn name(&self);
}

impl Animal for u8 {
    fn name(&self) {}
    fn age(&self) {} //~ ERROR
}

fn main() {}
