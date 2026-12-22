mod inherent;
mod more;
use crate::{traits::Show, types::Pt};
impl Show for Pt { const K: i64 = 50; fn show(&self) -> i64 { self.x * 10 + self.y } }
impl Show for i64 { fn show(&self) -> i64 { *self } }
