// What a closure takes with it is told where the closure begins, also if another one is around it.
fn again(s: String) {
    for _ in 0..2 {
        let f = move || { //~ ERROR
            println!("x");
            drop(s);
        };
        f();
    }
}
fn call<F: FnMut() -> H, H: FnMut()>(_: F) {}
fn inner() {
    let mut var = Some(String::new());
    call(|| {
        println!("x");
        move || { //~ ERROR
            var = None;
        }
    });
}
async fn later(s: String) {
    for _ in 0..2 {
        async { //~ ERROR
            drop(s);
        }.await
    }
}
fn main() {}
