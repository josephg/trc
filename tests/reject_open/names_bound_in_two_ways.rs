trait Foo {}
trait Bar: Foo {}
impl Foo for dyn Bar {} //~ ERROR E0371
impl Bar for dyn Bar {} //~ ERROR E0371
fn main() {
    match (0, 2) {
        (0, ref _y) | (_y, 0) => {} //~ ERROR E0409
        _ => {}
    }
}
