macro_rules! m { ($l:lifetime $b:block) => { $l: $b } } fn main() { m!('a {}); }
