#![allow(coherence_leak_check)]
trait Name { fn name(&self) -> &'static str; }
impl Name for for<'a> fn(&'a u8) { fn name(&self) -> &'static str { "any" } }
impl Name for fn(&'static u8) { fn name(&self) -> &'static str { "static" } }
fn f(_: &u8) {}
fn main() { let a: for<'a> fn(&'a u8) = f; let b: fn(&'static u8) = f; println!("{} {}", a.name(), b.name()); println!("{} {}", b.name(), a.name()); }
