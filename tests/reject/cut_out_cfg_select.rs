// Also what `cfg_select` does not take.
cfg_select! {
    any() => { fn f() -> u8 { 1 ++ 2 } }
    _ => {}
}
fn main() {}
