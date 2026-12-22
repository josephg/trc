macro_rules! m { ($b:block) => { 'a: $b } } fn main() { m!({}); }
