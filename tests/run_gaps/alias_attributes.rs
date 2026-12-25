// Attributes on the lifetimes of `for<..>` in an alias.
type F = for<#[cfg(all())] 'a, #[cfg(any())] T> fn(&'a u8) -> u8;
type G = for<#[cfg_attr(any(), unknown)] 'a> fn(&'a u8) -> u8;
fn f(x: &u8) -> u8 { *x + 1 }
fn main() { let (a, b): (F, G) = (f, f); println!("{} {}", a(&1), b(&2)); }
