// Marks of several lines, behind tabs and wide characters, and in a line that is too long to be shown.
fn main() {
    let _tall = 255u8
        // between
        + 1;
	let _tab =	255u8 + 1;
    let _wide = ("ｗｉｄｅ", "é", 255u8 + 1);
    let _long = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 255u8 + 1, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56);
}
