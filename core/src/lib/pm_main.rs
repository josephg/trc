// What a crate of macros calls, see `Fx::macros`: `table` with the text by which `pm.rs` knows them, `derive`,
// `attribute` or `bang` for each, and `serve` as its `main`.
static LIST: std::sync::Mutex<Vec<(&'static str, u8, Client)>> = std::sync::Mutex::new(Vec::new());
// So that the text is in the program: `black_box` does not keep it with `-O`.
static TABLE: std::sync::Mutex<&'static str> = std::sync::Mutex::new("");
pub fn table(t: &'static str) {
    *TABLE.lock().unwrap() = t;
}
fn add(n: &'static str, k: u8, c: Client) {
    LIST.lock().unwrap().push((n, k, c));
}
pub fn derive<F: Fn(proc_macro::TokenStream) -> proc_macro::TokenStream + Copy>(f: F, n: &'static str) {
    add(n, 0, Client::expand1(f))
}
pub fn attribute<F: Fn(proc_macro::TokenStream, proc_macro::TokenStream) -> proc_macro::TokenStream + Copy>(
    f: F,
    n: &'static str,
) {
    add(n, 1, Client::expand2(f))
}
pub fn bang<F: Fn(proc_macro::TokenStream) -> proc_macro::TokenStream + Copy>(f: F, n: &'static str) {
    add(n, 2, Client::expand1(f))
}
pub fn serve() {
    let l = std::mem::take(&mut *LIST.lock().unwrap());
    ours::run(&l.into_iter().map(|(n, k, c)| (n, call(k, c))).collect::<Vec<_>>())
}
