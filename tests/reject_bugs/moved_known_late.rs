// The type that says that the binding moves is known only later.
fn set(b: &mut Vec<u8>, n: String) { b.resize(n.len(), 1); }
fn main() {
    let r: Result<&str, String> = Ok("a");
    let res = r.map(|v| v.into());
    let mut b = vec![];
    if let Ok(n) = res { set(&mut b, n); }
    let _x: (Result<String, String>, Vec<u8>) = (res, b); //~ ERROR
}
