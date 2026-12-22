// größer als ASCII: 漢字 🦀
pub fn n() -> i64 { let s = "é漢🦀"; s.len() as i64 * 100 + /* ü🦀 */ column!() as i64 }
