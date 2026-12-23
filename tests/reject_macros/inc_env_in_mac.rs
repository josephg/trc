macro_rules! e { ($n:literal) => { env!(concat!("DERUST_", $n)) } } fn main() { let _ = e!("NOT_SET"); }
