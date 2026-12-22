impl crate::types::Pt { pub const ORIGIN: Self = Self { x: 0, y: 0 }; pub fn norm(&self) -> i64 { self.x * self.x + self.y * self.y } }
