//! Names in the case that is usual for them, as rustc proposes them. Only for messages.

/// `helloWorld`, `HELLO_WORLD`: `hello_world`
#[cold]
pub fn snake(name: &str) -> String {
    let rest = name.trim_start_matches('_');
    let mut words = vec![String::new(); name.len() - rest.len()];
    for part in rest.split('_').filter(|part| !part.is_empty()) {
        let mut word = String::new();
        let mut last_is_upper = false;
        for c in part.chars() {
            if c.is_uppercase() && !last_is_upper && !word.is_empty() && word != "'" {
                // Only as a whole, for the last sigma.
                words.push(word.to_lowercase());
                word.clear();
            }
            last_is_upper = c.is_uppercase();
            word.push(c);
        }
        words.push(word.to_lowercase());
    }
    words.join("_")
}

/// `hello_world`, `HELLO_WORLD`: `HelloWorld`
#[cold]
pub fn upper_camel(name: &str) -> String {
    let has_case = |c: char| !c.to_lowercase().eq(c.to_uppercase());
    let mut out = String::new();
    for part in name.split('_').filter(|part| !part.is_empty()) {
        // Between two digits the end of the word would not show.
        let last = out.chars().last();
        if last.is_some_and(|c| !has_case(c)) && part.chars().next().is_some_and(|c| !has_case(c)) {
            out.push('_');
        }
        let (mut is_new_word, mut last_is_lower) = (true, true);
        for c in part.chars() {
            if is_new_word || last_is_lower && c.is_uppercase() {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            last_is_lower = c.is_lowercase();
            is_new_word = false;
        }
    }
    out
}

/// What is said behind a proposal that looks nearly like what is there.
#[cold]
pub fn confusion(found: &str, proposed: &str) -> &'static str {
    const LOOK_ALIKE: &str = "cfikosuvwxyz";
    const DIGITS: [(char, char); 5] = [('0', 'O'), ('1', 'l'), ('5', 'S'), ('8', 'B'), ('9', 'g')];
    if found.len() != proposed.len() {
        return "";
    }
    let (mut case, mut digit) = (false, false);
    for (a, b) in found.chars().zip(proposed.chars()).filter(|(a, b)| a != b) {
        let is_case = a.eq_ignore_ascii_case(&b) && (LOOK_ALIKE.contains(a) || LOOK_ALIKE.contains(b));
        let is_digit = DIGITS.contains(&(a, b)) || DIGITS.contains(&(b, a));
        case |= is_case;
        digit |= is_digit;
        if !is_case && !is_digit {
            return "";
        }
    }
    match (case, digit) {
        (true, true) => " (notice the capitalization and digit/letter confusion)",
        (true, false) => " (notice the capitalization)",
        (false, true) => " (notice the digit/letter confusion)",
        (false, false) => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases() {
        assert_eq!(snake("helloWORLDTwo"), "hello_worldtwo");
        assert_eq!(snake("__A__b"), "__a_b");
        assert_eq!(snake("'FooBar"), "'foo_bar");
        assert_eq!(upper_camel("__hello_WORLD"), "HelloWorld");
        assert_eq!(upper_camel("camelCase"), "CamelCase");
        assert_eq!(upper_camel("x86_64"), "X86_64");
    }

    #[test]
    fn confusions() {
        assert_eq!(confusion("X", "x"), " (notice the capitalization)");
        assert_eq!(confusion("A", "a"), "");
        assert_eq!(confusion("0", "O"), " (notice the digit/letter confusion)");
    }
}
