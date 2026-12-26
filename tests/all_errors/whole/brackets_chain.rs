// A condition that goes on behind its block, and an empty block.
fn first(x: &[u8]) {
    if x.len() > 1 {
        && x[0] == 1 {
        drop({});
    }
