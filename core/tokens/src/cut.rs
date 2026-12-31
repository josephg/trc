//! Cuts a short text into tokens: what the compiler itself writes in Rust, and the tests of its parts. Files have the
//! lexer of the compiler, which is quick and says what is wrong.
use crate::{k, odd, tok, NKW, PRE};

/// Who numbers what the text names.
pub trait Names {
    /// The number of a name, or of a lifetime without its `'`.
    fn name(&mut self, text: &str) -> u32;
    /// The token of a number or a text as it is spelled: `k::INT`, `k::FLOAT`, `k::STR` or `k::BSTR`.
    fn literal(&mut self, kind: u32, text: &str) -> u32;
}

/// Longest first.
#[rustfmt::skip]
const SIGNS: [(&str, u32); 51] = [
    ("..=", k::DOT2EQ), ("...", odd::DOT3), ("<<=", k::SHLEQ), (">>=", k::SHREQ),
    ("..", k::DOT2), ("::", k::PATH), ("->", k::ARROW), ("=>", k::FATARROW), ("&&", k::ANDAND), ("||", k::OROR),
    ("==", k::EQEQ), ("!=", k::NE), ("<=", k::LE), (">=", k::GE), ("+=", k::ADDEQ), ("-=", k::SUBEQ), ("*=", k::MULEQ),
    ("/=", k::DIVEQ), ("%=", k::REMEQ), ("^=", k::XOREQ), ("&=", k::ANDEQ), ("|=", k::OREQ), ("<<", k::SHL),
    (">>", k::SHR),
    ("(", k::LP), (")", k::RP), ("[", k::LB), ("]", k::RB), ("{", k::LC), ("}", k::RC),
    ("+", k::PLUS), ("-", k::MINUS), ("*", k::STAR), ("/", k::SLASH), ("%", k::PCT), ("^", k::XOR), ("!", k::BANG),
    ("&", k::AND), ("|", k::OR), ("=", k::EQ), ("<", k::LT), (">", k::GT),
    ("@", k::AT), (".", k::DOT), (",", k::COMMA), (";", k::SEMI), (":", k::COLON), ("#", k::HASH),
    ("?", odd::QUEST), ("$", odd::DOLLAR), ("~", odd::TILDE),
];

/// The tokens of `text` with the offset of each. Brackets have no distance to their partner yet. `Err` has the offset
/// and what is wrong there.
pub fn cut(text: &str, names: &mut impl Names) -> Result<Vec<(u32, u32)>, (u32, &'static str)> {
    let bytes = text.as_bytes();
    let word = |b: u8| b == b'_' || b.is_ascii_alphanumeric() || !b.is_ascii();
    let behind_word = |mut i: usize| {
        while i < bytes.len() && word(bytes[i]) {
            i += 1
        }
        i
    };
    let mut out: Vec<(u32, u32)> = vec![];
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let err = |what| Err((start as u32, what));
        let token = match bytes[i] {
            b if b.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += text[i..].find('\n').unwrap_or(text.len() - i);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let mut depth = 0;
                loop {
                    match bytes.get(i..i + 2) {
                        Some(b"/*") => (depth, i) = (depth + 1, i + 2),
                        Some(b"*/") => (depth, i) = (depth - 1, i + 2),
                        Some(_) => i += 1,
                        None => return err("comment without end"),
                    }
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }
            b'r' if text[i..].starts_with("r#") && bytes.get(i + 2).is_some_and(|b| word(*b)) => {
                // A name that is a word of the language elsewhere.
                i = behind_word(i + 2);
                tok(k::IDENT, names.name(&text[start + 2..i]))
            }
            b'r' | b'b' | b'c' if string(&text[i..]).is_some() => {
                let (kind, _, len) = string(&text[i..]).expect("as just now");
                i += len;
                names.literal(kind, &text[start..i])
            }
            b'"' => {
                let Some((_, len)) = quoted(&text[i..], '"') else { return err("bad string") };
                i += len;
                names.literal(k::STR, &text[start..i])
            }
            b'b' if bytes.get(i + 1) == Some(&b'\'') => {
                let read = quoted(&text[i + 1..], '\'').and_then(|(value, len)| Some((value.chars().next()?, len)));
                let Some((byte, len)) = read.filter(|(byte, _)| (*byte as u32) < 256) else { return err("bad byte") };
                i += len + 1;
                tok(k::BYTE, byte as u32)
            }
            b'\'' => match quoted(&text[i..], '\'').filter(|(value, _)| value.chars().count() == 1) {
                Some((value, len)) => {
                    i += len;
                    tok(k::CHAR, value.chars().next().map_or(0, u32::from))
                }
                None => {
                    let name = if text[i..].starts_with("'r#") { i + 3 } else { i + 1 };
                    i = behind_word(name);
                    tok(k::LIFE, names.name(&text[name..i]))
                }
            },
            b'0'..=b'9' => {
                let decimal = !["0x", "0b", "0o"].iter().any(|radix| text[i..].starts_with(radix));
                // `t.0.1` is no float.
                let after_dot = out.last().is_some_and(|(before, _)| *before == k::DOT);
                i = behind_word(i);
                let mut float = false;
                if decimal && !after_dot {
                    let goes_on = |b: &u8| *b == b'.' || *b == b'_' || b.is_ascii_alphabetic();
                    if bytes.get(i) == Some(&b'.') && !bytes.get(i + 1).is_some_and(goes_on) {
                        float = true;
                        i = behind_word(i + 1);
                    }
                    let exponent = text[start..i].contains(['e', 'E']);
                    if exponent && matches!(bytes[i - 1], b'e' | b'E') && matches!(bytes.get(i), Some(b'-' | b'+')) {
                        i = behind_word(i + 1)
                    }
                    float |= exponent && !text[start..i].contains("size") || text[start..i].contains('f');
                }
                names.literal(if float { k::FLOAT } else { k::INT }, &text[start..i])
            }
            b if word(b) => {
                i = behind_word(i);
                let name = &text[start..i];
                match PRE[..NKW as usize].iter().position(|word| *word == name) {
                    Some(word) => tok(k::KW, word as u32),
                    None => tok(k::IDENT, names.name(name)),
                }
            }
            _ => match SIGNS.iter().find(|(sign, _)| text[i..].starts_with(sign)) {
                Some((sign, token)) => {
                    i += sign.len();
                    *token
                }
                None => return err("unknown character"),
            },
        };
        out.push((token, start as u32));
    }
    Ok(out)
}

/// Kind, value and length of a raw string, or one of bytes or for C.
pub fn string(text: &str) -> Option<(u32, String, usize)> {
    let kind = if text.starts_with('r') { k::STR } else { k::BSTR };
    let rest = if kind == k::STR { text } else { &text[1..] };
    if let Some(raw) = rest.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let inner = raw[hashes..].strip_prefix('"')?;
        let end = inner.find(&format!("\"{}", "#".repeat(hashes)))?;
        return Some((kind, inner[..end].into(), text.len() - inner.len() + end + 1 + hashes));
    }
    if kind == k::STR || !rest.starts_with('"') {
        return None;
    }
    let (value, len) = quoted(rest, '"')?;
    Some((kind, value, len + 1))
}

/// Value and length of a quoted text at the start of `text`.
pub fn quoted(text: &str, quote: char) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            _ if c == quote => return Some((value, at + 1)),
            '\\' => match chars.next()?.1 {
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                '0' => value.push('\0'),
                'x' => {
                    let digits: String = [chars.next()?.1, chars.next()?.1].iter().collect();
                    value.push(char::from(u8::from_str_radix(&digits, 16).ok()?));
                }
                'u' => {
                    let digits: String = chars
                        .by_ref()
                        .map(|(_, c)| c)
                        .take_while(|c| *c != '}')
                        .filter(|c| *c != '{')
                        .collect();
                    value.push(char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?);
                }
                '\n' => while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                c => value.push(c),
            },
            _ => value.push(c),
        }
        if quote == '\'' && value.chars().count() > 1 {
            return None;
        }
    }
    None
}
