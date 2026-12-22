fn main() { let b = Some(1); match 1 { _ if let Some(x) = b && x => {} _ => {} } }
