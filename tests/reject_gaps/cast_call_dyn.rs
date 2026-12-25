trait A {} impl A for u32 {} fn main() { let _ = Box::new(300) as Box<dyn A>; }
