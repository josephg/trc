// The trait of the object is public, so the type that the impl gives is seen by all.
pub trait Seed { type Value; }
mod e { struct Hidden; pub trait Open {} impl super::Seed for &mut dyn Open { type Value = Hidden; } }
fn main() {}
