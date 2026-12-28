fn main() {
    let l = ["", "a", "kitten", "sitting", "Friedrich Nietzsche", "Jean-Paul Sartre", "öঙ香", "cheeseburger", "cheese fries", "damerau", "aderua", "ab", "ba"];
    for a in l { for b in l {
        println!("{a:?} {b:?} {} {} {} {:?} {:.6} {:.6} {:.6} {:.6} {:.6}", strsim::levenshtein(a, b), strsim::damerau_levenshtein(a, b), strsim::osa_distance(a, b), strsim::hamming(a, b), strsim::jaro(a, b), strsim::jaro_winkler(a, b), strsim::normalized_levenshtein(a, b), strsim::normalized_damerau_levenshtein(a, b), strsim::sorensen_dice(a, b));
    } }
    println!("{:?} {}", strsim::generic_hamming(&[1, 2, 4], &[1, 2, 3]), strsim::generic_levenshtein(&[1, 2, 3], &[0, 5]));
    println!("{}", strsim::hamming("ham", "hamming").unwrap_err());
}
