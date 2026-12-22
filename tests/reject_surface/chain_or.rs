fn main() { let (a, b) = (true, Some(1)); match 1 { _ if a || b.is_some() && let Some(_) = b => {} _ => {} } }
