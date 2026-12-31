// edition: 2021
fn h(mut v: Vec<u8>) { let mut c = async || { v.push(1); }; let f = c(); let g = c(); drop((f, g)); }
