// `dyn [` begins no type, so the first rule does not take these.
macro_rules! which {
    ($t:ty) => { "a type" };
    (dyn [$($any:tt)*] Trait) => { "dyn and brackets" };
    (impl [$($any:tt)*] Trait) => { "impl and brackets" };
}

fn main() {
    println!("{} {}", which!(dyn [T] Trait), which!(dyn Send));
    println!("{} {}", which!(impl [T] Trait), which!(impl [T: Bound] Trait));
}
