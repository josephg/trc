struct S;
#[derive(Clone)]
struct T { a: u8 }
fn f(v: Vec<u8>, i: u8, s: &str, st: String, o: Option<u8>, x: &u8, m: &[u8]) {
    let _ = s + s;
    let _ = st.clone() + 2;
    let _ = st.clone() + st.clone();
    let _ = !"a";
    let _ = !s;
    let _ = -s;
    let _ = -1u8;
    let _ = S == S;
    let _ = S < S;
    let _ = 1u8 == 1u16;
    let _ = s == st;
    let _ = m[-1];
    let _ = S[0];
    let _ = "a"();
    let _ = 5();
    let _ = S();
    let _ = s();
    let _ = i();
    let _ = *1;
    let _ = *S;
    let _ = 5.a;
    let _ = s.a;
    let _ = o.a;
    let _ = T { a: 1 }.b;
    let mut k = 1;
    let mut z = S;
    let mut q = 1u8;
    let mut w = String::new();
    w += 1;
    w += w.clone();
    let _ = v == m;
    let _ = 'a' + 'b';
    let _ = 'a' + 1;
    let _ = true + 1;
}
fn main() {}
