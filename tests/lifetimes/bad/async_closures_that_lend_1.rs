// edition: 2021
fn f(v: Vec<u8>) { let c = async move || { println!("{}", v.len()); }; let f = c(); drop(c); drop(f); }
