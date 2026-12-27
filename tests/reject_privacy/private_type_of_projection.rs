pub trait Ser { type Len; }
struct Core;
impl Ser for Core { type Len = u32; }
pub struct H;
impl Ser for H { type Len = <Core as Ser>::Len; }
fn main() {}
