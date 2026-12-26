#![allow(warnings)]
fn ok1(v: Vec<String>) { let c = || || v.len(); c()(); }
fn ok2(v: Vec<String>) { let c = || v.iter(); c(); }
fn ok3(v: &Vec<String>) { let c = move || move || v.len(); c()(); }
fn ok4(mut v: Vec<u8>) { let c = move || move || v.push(1); c()(); }
fn ok5(v: Vec<String>) { let c = move || { let n = v.len(); let d = || v.len() + n; d() }; c(); }
fn ok6(v: Vec<String>) { let c = async move || v.len(); let d = c(); }
fn ok7(mut v: Vec<u8>) { let mut c = async move || { v.push(1); v.len() }; let d = c(); }
fn ok8(v: Vec<String>) { let c = || async { v.len() }; let d = c(); }
fn ok9(v: Vec<String>) { let c = move || async move { v.len() }; let d = c(); }
fn oka(v: Vec<String>) { let c = move || { let w = v.clone(); async move { w.len() } }; let d = (c(), c()); }
fn okb(v: Vec<String>) { let c = move || { let w = v.clone(); move || w.len() }; let d = (c(), c()); }
fn okc(v: Vec<Vec<u8>>) -> usize { let k = 2; v.iter().flat_map(|a| a.iter().map(|x| *x + k as u8)).count() }
fn okd(v: Vec<Vec<u8>>) -> usize { let k = String::new(); v.iter().flat_map(|a| { let k = &k; a.iter().map(move |x| *x as usize + k.len()) }).count() }
fn oke(v: Vec<String>) { std::thread::spawn(move || { let f = || v.len(); f() }); }
fn okf(v: Vec<String>) { let c = move |f: fn(&str)| v.iter().for_each(|s| f(s)); c(|_| ()); }
fn g2(mut v: Vec<u8>, w: Vec<u8>) { let c = || { let n = w.len(); || v.len() }; let d = c(); drop(w); d(); }
fn g4(mut v: Vec<u8>) { let n = { let c = || || v.len(); c()() }; v.push(1); let c = || { let k = || v.len(); k() }; let m = c(); v.push(1); }
fn main() {}
