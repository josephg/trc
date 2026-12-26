// The pair that may be the wrong one, brackets in comments and texts, and the end of the file.
fn text() -> (&'static str, char, &'static str) {
    /* { /* ( */ */
    ("{", '{', r#"{ " ["#)
}
fn outer() {
    if true {
        drop([1, 2]);
}
