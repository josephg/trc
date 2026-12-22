// rustc: error: expected one of `)`, `,`, `.`, `?`, or an operator, found `;`
struct D(i64, i64, i64); impl Clone for D { fn clone(&self) -> D { D(self.0 + 1, self.1, self.2) } } fn t<T: Clone>(a: T, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: &T, j: &T) -> (T, T, i64) { (i.clone(), j.clone(), a.clone().clone(); b + h) } fn main() { }
