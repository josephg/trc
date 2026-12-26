// A bound with `for<'a>` need not hold: rustc leaves it to the caller, and derives use that (bevy_ecs). Nobody can call
// these fns, so they are checked and have no code.
trait Release {
    fn release(&self) -> u8;
}
trait Data {
    type ReadOnly;
}
struct No;
struct Yes;
impl Release for Yes {
    fn release(&self) -> u8 {
        1
    }
}
impl Data for No {
    type ReadOnly = No;
}
struct Both(No, Yes);
struct Read(No, Yes);
struct Fits(Yes);
impl Release for Both
where
    for<'a> No: Release,
    for<'a> Yes: Release,
{
    fn release(&self) -> u8 {
        self.0.release() + self.1.release()
    }
}
impl Release for Read
where
    for<'a> No: Data<ReadOnly: Release>,
{
    fn release(&self) -> u8 {
        <No as Data>::ReadOnly::release(&self.0) + self.1.release()
    }
}
impl Release for Fits
where
    for<'a> Yes: Release,
{
    fn release(&self) -> u8 {
        self.0.release()
    }
}
#[allow(dead_code)]
fn free() -> u8
where
    for<'a> No: Release,
{
    No.release()
}
fn main() {
    let _ = (Both(No, Yes), Read(No, Yes));
    println!("{}", Fits(Yes).release());
}
