//--- C's text and numbers, for programs on wasm32-wasip1 that call them: `snprintf`, `strtod`, `qsort` and the like. As
// wasi_libc.rs it is a part of the program's runtime (see `wasmlink::library`), and only what is called is linked. The
// behaviour is that of musl, on which wasi-libc stands; no text of it is copied.
#[allow(dead_code)]
mod __derust_text {
    use core::{ffi::CStr, fmt::Write, slice, str};
    extern "C" {
        static mut errno: i32;
        fn malloc(n: usize) -> *mut u8;
        fn realloc(p: *mut u8, n: usize) -> *mut u8;
        fn free(p: *mut u8);
        fn strlen(p: *const u8) -> usize;
        fn putchar(c: i32) -> i32;
    }
    const RANGE: i32 = 68;

    /// Bytes on the heap: this library has no `alloc`.
    struct Text {
        at: *mut u8,
        len: usize,
        room: usize,
    }
    impl Text {
        const fn new() -> Text {
            Text { at: core::ptr::null_mut(), len: 0, room: 0 }
        }
        fn push(&mut self, byte: u8) {
            if self.len == self.room {
                self.room = 2 * self.room + 64;
                self.at = unsafe { realloc(self.at, self.room) };
                assert!(!self.at.is_null(), "out of memory");
            }
            unsafe { *self.at.add(self.len) = byte };
            self.len += 1;
        }
        fn extend(&mut self, bytes: &[u8]) {
            for byte in bytes {
                self.push(*byte);
            }
        }
        fn repeat(&mut self, byte: u8, times: usize) {
            for _ in 0..times {
                self.push(byte);
            }
        }
        fn bytes(&self) -> &[u8] {
            if self.at.is_null() {
                &[]
            } else {
                unsafe { slice::from_raw_parts(self.at, self.len) }
            }
        }
        fn uppercase(&mut self) {
            for i in 0..self.len {
                unsafe { (*self.at.add(i)).make_ascii_uppercase() };
            }
        }
    }
    impl Write for Text {
        fn write_str(&mut self, text: &str) -> core::fmt::Result {
            self.extend(text.as_bytes());
            Ok(())
        }
    }
    impl Drop for Text {
        fn drop(&mut self) {
            unsafe { free(self.at) }
        }
    }

    /// The arguments behind the `...`: they lie one behind the other, each at a multiple of its size.
    struct Arguments(*const u8);
    impl Arguments {
        unsafe fn next<T: Copy>(&mut self) -> T {
            let at = self.0 as usize;
            let at = self.0.add(at.next_multiple_of(size_of::<T>()) - at) as *const T;
            self.0 = at.add(1) as *const u8;
            *at
        }
        /// An integer of so many bytes, as the length in the format says.
        unsafe fn integer(&mut self, size: Size, signed: bool) -> i128 {
            let wide = if size == Size::Long {
                self.next::<i64>()
            } else {
                let n = self.next::<i32>();
                match (size, signed) {
                    (Size::Byte, true) => (n as i8).into(),
                    (Size::Byte, false) => (n as u8).into(),
                    (Size::Short, true) => (n as i16).into(),
                    (Size::Short, false) => (n as u16).into(),
                    (_, true) => n.into(),
                    (_, false) => (n as u32).into(),
                }
            };
            if signed {
                wide.into()
            } else {
                (wide as u64).into()
            }
        }
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Size {
        Byte,
        Short,
        Word,
        Long,
        Quad,
    }
    #[derive(Clone, Copy)]
    struct Spec {
        left: bool,
        plus: bool,
        space: bool,
        other: bool,
        zeros: bool,
        width: usize,
        precision: Option<usize>,
    }
    impl Spec {
        /// Writes `body` with `prefix`, a sign or `0x`, before it, as wide as is asked for.
        fn put(&self, out: &mut Text, prefix: &[u8], body: &[u8], may_have_zeros: bool) {
            let fill = self.width.saturating_sub(prefix.len() + body.len());
            let zeros = self.zeros && !self.left && may_have_zeros;
            if !self.left && !zeros {
                out.repeat(b' ', fill);
            }
            out.extend(prefix);
            if zeros {
                out.repeat(b'0', fill);
            }
            out.extend(body);
            if self.left {
                out.repeat(b' ', fill);
            }
        }
        fn sign(&self, negative: bool) -> &'static [u8] {
            match (negative, self.plus, self.space) {
                (true, ..) => b"-",
                (_, true, _) => b"+",
                (_, _, true) => b" ",
                _ => b"",
            }
        }
        fn integer(&self, out: &mut Text, value: i128, how: u8) {
            let (size, mut digits) = (value.unsigned_abs(), Text::new());
            if size != 0 || self.precision != Some(0) {
                let _ = match how {
                    b'x' => write!(digits, "{size:x}"),
                    b'X' => write!(digits, "{size:X}"),
                    b'o' => write!(digits, "{size:o}"),
                    _ => write!(digits, "{size}"),
                };
            }
            let mut least = self.precision.unwrap_or(0);
            if how == b'o' && self.other && digits.bytes().first() != Some(&b'0') {
                least = least.max(digits.len + 1);
            }
            let mut body = Text::new();
            body.repeat(b'0', least.saturating_sub(digits.len));
            body.extend(digits.bytes());
            let prefix: &[u8] = match how {
                b'x' if self.other && size != 0 => b"0x",
                b'X' if self.other && size != 0 => b"0X",
                b'd' => self.sign(value < 0),
                _ => b"",
            };
            self.put(out, prefix, body.bytes(), self.precision.is_none());
        }
        fn float(&self, out: &mut Text, value: f64, how: u8) {
            let sign = self.sign(value.is_sign_negative());
            let (size, mut body) = (value.abs(), Text::new());
            let lower = how.to_ascii_lowercase();
            if !size.is_finite() {
                body.extend(if size.is_nan() { b"nan" } else { b"inf" });
            } else if lower == b'f' {
                __fixed(&mut body, size, self.precision.unwrap_or(6), self.other);
            } else if lower == b'e' {
                __scientific(&mut body, size, self.precision.unwrap_or(6), self.other);
            } else if lower == b'a' {
                __hexadecimal(&mut body, size, self.precision, self.other);
            } else {
                let digits = self.precision.unwrap_or(6).max(1);
                let exponent = __scientific(&mut Text::new(), size, digits - 1, false);
                if (-4..digits as i32).contains(&exponent) {
                    __fixed(&mut body, size, (digits as i32 - 1 - exponent) as usize, self.other);
                } else {
                    __scientific(&mut body, size, digits - 1, self.other);
                }
                if !self.other {
                    __without_zeros(&mut body);
                }
            }
            if how != lower {
                body.uppercase();
            }
            let mut prefix = Text::new();
            prefix.extend(sign);
            if lower == b'a' && size.is_finite() {
                prefix.extend(if how == b'A' { b"0X" } else { b"0x" });
            }
            self.put(out, prefix.bytes(), body.bytes(), size.is_finite());
        }
    }
    fn __fixed(out: &mut Text, value: f64, precision: usize, point: bool) {
        let _ = write!(out, "{value:.precision$}");
        if point && precision == 0 {
            out.push(b'.');
        }
    }
    /// Gives the exponent.
    fn __scientific(out: &mut Text, value: f64, precision: usize, point: bool) -> i32 {
        let mut text = Text::new();
        let _ = write!(text, "{value:.precision$e}");
        let bytes = text.bytes();
        let at = bytes.iter().position(|c| *c == b'e').unwrap_or(bytes.len());
        out.extend(&bytes[..at]);
        if point && precision == 0 {
            out.push(b'.');
        }
        let exponent = str::from_utf8(&bytes[at + 1..])
            .ok()
            .and_then(|e| e.parse::<i32>().ok())
            .unwrap_or(0);
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(out, "e{sign}{:02}", exponent.unsigned_abs());
        exponent
    }
    /// What `%g` leaves out: zeros at the end of a fraction, and a point with nothing behind it.
    fn __without_zeros(text: &mut Text) {
        let bytes = text.bytes();
        let end = bytes.iter().position(|c| *c == b'e').unwrap_or(bytes.len());
        if !bytes[..end].contains(&b'.') {
            return;
        }
        let kept = bytes[..end]
            .iter()
            .rposition(|c| *c != b'0')
            .map_or(0, |i| if bytes[i] == b'.' { i } else { i + 1 });
        let mut new = Text::new();
        new.extend(&bytes[..kept]);
        new.extend(&bytes[end..]);
        *text = new;
    }
    fn __hexadecimal(out: &mut Text, value: f64, precision: Option<usize>, point: bool) {
        let bits = value.to_bits();
        let (mut digits, mut exponent) = (bits & ((1 << 52) - 1), (bits >> 52) as i32);
        if exponent != 0 {
            digits |= 1 << 52;
        } else if digits != 0 {
            let shift = digits.leading_zeros() - 11;
            (digits, exponent) = (digits << shift, 1 - shift as i32);
        }
        if let Some(n) = precision.filter(|n| *n < 13) {
            // To the nearest, and to an even digit in the middle.
            let unit = 1u64 << (4 * (13 - n));
            let rest = digits & (unit - 1);
            digits -= rest;
            if rest > unit / 2 || rest == unit / 2 && digits & unit != 0 {
                digits += unit;
            }
        }
        let _ = write!(out, "{}", digits >> 52);
        let mut fraction = digits & ((1 << 52) - 1);
        let count = precision.unwrap_or(13 - fraction.trailing_zeros().min(52) as usize / 4);
        if count > 0 || point {
            out.push(b'.');
        }
        for _ in 0..count {
            let _ = write!(out, "{:x}", fraction >> 48);
            fraction = fraction << 4 & ((1 << 52) - 1);
        }
        let _ = write!(out, "p{:+}", if value == 0.0 { 0 } else { exponent - 1023 });
    }

    /// What `format` makes of the arguments.
    unsafe fn formatted(format: *const u8, args: *const u8) -> Text {
        let (mut out, mut args) = (Text::new(), Arguments(args));
        let mut rest = CStr::from_ptr(format as _).to_bytes();
        while let [first, behind @ ..] = rest {
            rest = behind;
            if *first != b'%' {
                out.push(*first);
                continue;
            }
            let mut spec = Spec {
                left: false,
                plus: false,
                space: false,
                other: false,
                zeros: false,
                width: 0,
                precision: None,
            };
            while let [flag, behind @ ..] = rest {
                match flag {
                    b'-' => spec.left = true,
                    b'+' => spec.plus = true,
                    b' ' => spec.space = true,
                    b'#' => spec.other = true,
                    b'0' => spec.zeros = true,
                    _ => break,
                }
                rest = behind;
            }
            // `*`: it is an argument.
            let mut number = |rest: &mut &[u8]| -> i32 {
                if let [b'*', behind @ ..] = *rest {
                    *rest = behind;
                    return args.next();
                }
                let mut n = 0i32;
                while let [digit @ b'0'..=b'9', behind @ ..] = *rest {
                    n = n.saturating_mul(10).saturating_add((digit - b'0').into());
                    *rest = behind;
                }
                n
            };
            let width = number(&mut rest);
            spec.left |= width < 0;
            spec.width = width.unsigned_abs() as usize;
            if let [b'.', behind @ ..] = rest {
                rest = behind;
                // Below 0 it counts as if there were none.
                spec.precision = usize::try_from(number(&mut rest)).ok();
            }
            let size;
            (size, rest) = match rest {
                [b'h', b'h', behind @ ..] => (Size::Byte, behind),
                [b'h', behind @ ..] => (Size::Short, behind),
                [b'l', b'l', behind @ ..] | [b'j', behind @ ..] => (Size::Long, behind),
                [b'l' | b'z' | b't', behind @ ..] => (Size::Word, behind),
                [b'L', behind @ ..] => (Size::Quad, behind),
                _ => (Size::Word, rest),
            };
            let [how, behind @ ..] = rest else { break };
            rest = behind;
            match how {
                b'd' | b'i' => {
                    let value = args.integer(size, true);
                    spec.integer(&mut out, value, b'd');
                }
                b'u' | b'x' | b'X' | b'o' => {
                    let value = args.integer(size, false);
                    spec.integer(&mut out, value, *how);
                }
                b'p' => {
                    let value: u32 = args.next();
                    Spec { other: true, ..spec }.integer(&mut out, value.into(), b'x');
                }
                b'c' => {
                    let value: i32 = args.next();
                    spec.put(&mut out, b"", &[value as u8], false);
                }
                b's' => {
                    let mut at: *const u8 = args.next();
                    if at.is_null() {
                        at = c"(null)".as_ptr() as _;
                    }
                    // With a precision there need not be a 0 at the end.
                    let mut len = 0;
                    while spec.precision.is_none_or(|most| len < most) && *at.add(len) != 0 {
                        len += 1;
                    }
                    spec.put(&mut out, b"", slice::from_raw_parts(at, len), false);
                }
                b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                    let value = if size == Size::Quad {
                        args.next::<f128>() as f64
                    } else {
                        args.next()
                    };
                    spec.float(&mut out, value, *how);
                }
                b'n' => {
                    let to: *mut i32 = args.next();
                    match size {
                        Size::Byte => *(to as *mut i8) = out.len as i8,
                        Size::Short => *(to as *mut i16) = out.len as i16,
                        Size::Long => *(to as *mut i64) = out.len as i64,
                        _ => *to = out.len as i32,
                    }
                }
                other => out.push(*other),
            }
        }
        out
    }
    fn vsnprintf(to: *mut u8, room: usize, format: *const u8, args: *const u8) -> i32 {
        unsafe {
            let text = formatted(format, args);
            if room > 0 {
                let len = text.len.min(room - 1);
                core::ptr::copy_nonoverlapping(text.bytes().as_ptr(), to, len);
                *to.add(len) = 0;
            }
            text.len as i32
        }
    }
    // What is behind a `...` comes as a pointer to it.
    fn snprintf(to: *mut u8, room: usize, format: *const u8, args: *const u8) -> i32 {
        vsnprintf(to, room, format, args)
    }
    fn vsprintf(to: *mut u8, format: *const u8, args: *const u8) -> i32 {
        vsnprintf(to, usize::MAX, format, args)
    }
    fn sprintf(to: *mut u8, format: *const u8, args: *const u8) -> i32 {
        vsnprintf(to, usize::MAX, format, args)
    }
    fn vprintf(format: *const u8, args: *const u8) -> i32 {
        unsafe {
            let text = formatted(format, args);
            for byte in text.bytes() {
                putchar((*byte).into());
            }
            text.len as i32
        }
    }
    fn printf(format: *const u8, args: *const u8) -> i32 {
        vprintf(format, args)
    }

    // Numbers in texts.
    unsafe fn text_at<'a>(at: *const u8) -> &'a [u8] {
        slice::from_raw_parts(at, strlen(at))
    }
    fn __is_space(c: u8) -> bool {
        matches!(c, b' ' | b'\t'..=b'\r')
    }
    /// Is there a sign, and what is behind it and the blanks before it?
    fn __without_sign(text: &[u8]) -> (bool, &[u8]) {
        let from = text.iter().position(|c| !__is_space(*c)).unwrap_or(text.len());
        match &text[from..] {
            [b'-', rest @ ..] => (true, rest),
            [b'+', rest @ ..] => (false, rest),
            rest => (false, rest),
        }
    }
    unsafe fn tell_end(end: *mut *const u8, at: *const u8) {
        if !end.is_null() {
            *end = at;
        }
    }
    /// `None`: it does not fit in 64 bits.
    unsafe fn integer_at(at: *const u8, end: *mut *const u8, base: i32) -> (bool, Option<u64>) {
        let (negative, mut text) = __without_sign(text_at(at));
        let digit = |c: &u8, base: u32| (*c as char).to_digit(base);
        let mut base = base as u32;
        if let [b'0', b'x' | b'X', rest @ ..] = text {
            if (base == 0 || base == 16) && rest.first().is_some_and(|c| digit(c, 16).is_some()) {
                (text, base) = (rest, 16);
            }
        }
        if base == 0 {
            base = if text.first() == Some(&b'0') { 8 } else { 10 };
        }
        if !(2..=36).contains(&base) {
            errno = 28;
            tell_end(end, at);
            return (false, Some(0));
        }
        let count = text.iter().take_while(|c| digit(c, base).is_some()).count();
        tell_end(end, if count == 0 { at } else { text.as_ptr().add(count) });
        let value = text[..count]
            .iter()
            .try_fold(0u64, |n, c| n.checked_mul(base.into())?.checked_add(digit(c, base)?.into()));
        (negative, value)
    }
    unsafe fn signed_at(at: *const u8, end: *mut *const u8, base: i32, least: i64, most: i64) -> i64 {
        let (negative, value) = integer_at(at, end, base);
        let value = value.map(|n| if negative { -i128::from(n) } else { n.into() });
        match value.and_then(|n| i64::try_from(n).ok()).filter(|n| (least..=most).contains(n)) {
            Some(n) => n,
            None => {
                errno = RANGE;
                if negative {
                    least
                } else {
                    most
                }
            }
        }
    }
    unsafe fn unsigned_at(at: *const u8, end: *mut *const u8, base: i32, most: u64) -> u64 {
        let (negative, value) = integer_at(at, end, base);
        match value.filter(|n| *n <= most) {
            Some(n) if negative => n.wrapping_neg() & most,
            Some(n) => n,
            None => {
                errno = RANGE;
                most
            }
        }
    }
    fn strtol(at: *const u8, end: *mut *const u8, base: i32) -> i32 {
        unsafe { signed_at(at, end, base, i32::MIN.into(), i32::MAX.into()) as i32 }
    }
    fn strtoll(at: *const u8, end: *mut *const u8, base: i32) -> i64 {
        unsafe { signed_at(at, end, base, i64::MIN, i64::MAX) }
    }
    fn strtoul(at: *const u8, end: *mut *const u8, base: i32) -> u32 {
        unsafe { unsigned_at(at, end, base, u32::MAX.into()) as u32 }
    }
    fn strtoull(at: *const u8, end: *mut *const u8, base: i32) -> u64 {
        unsafe { unsigned_at(at, end, base, u64::MAX) }
    }
    fn atoi(at: *const u8) -> i32 {
        strtol(at, core::ptr::null_mut(), 10)
    }
    fn atol(at: *const u8) -> i32 {
        strtol(at, core::ptr::null_mut(), 10)
    }
    fn atoll(at: *const u8) -> i64 {
        strtoll(at, core::ptr::null_mut(), 10)
    }
    /// How much of `text` is a decimal number.
    fn __decimal_len(text: &[u8]) -> usize {
        let digits = |from: usize| text[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let whole = digits(0);
        let mut len = whole;
        if text.get(len) == Some(&b'.') {
            let behind = digits(len + 1);
            if whole + behind == 0 {
                return 0;
            }
            len += 1 + behind;
        }
        if len > 0 && matches!(text.get(len), Some(b'e' | b'E')) {
            let sign = matches!(text.get(len + 1), Some(b'+' | b'-')) as usize;
            let power = digits(len + 1 + sign);
            if power > 0 {
                len += 1 + sign + power;
            }
        }
        len
    }
    /// A number in hexadecimal digits, behind the `0x`, and how much of `text` it is.
    fn __hexadecimal_at(text: &[u8]) -> Option<(f64, usize)> {
        let (mut digits, mut power, mut len, mut any, mut behind) = (0u64, 0i32, 0, false, false);
        while let Some(c) = text.get(len) {
            if *c == b'.' && !behind {
                behind = true;
            } else if let Some(d) = (*c as char).to_digit(16) {
                any = true;
                if digits >> 58 == 0 {
                    digits = digits << 4 | u64::from(d);
                    power -= 4 * behind as i32;
                } else {
                    // Only whether something is there counts any more.
                    digits |= (d != 0) as u64;
                    power += 4 * !behind as i32;
                }
            } else {
                break;
            }
            len += 1;
        }
        if !any {
            return None;
        }
        if matches!(text.get(len), Some(b'p' | b'P')) {
            let minus = text.get(len + 1) == Some(&b'-');
            let from = len + 1 + matches!(text.get(len + 1), Some(b'+' | b'-')) as usize;
            let count = text[from..].iter().take_while(|c| c.is_ascii_digit()).count();
            if count > 0 {
                let n = text[from..from + count]
                    .iter()
                    .fold(0i32, |n, c| n.saturating_mul(10).saturating_add((c - b'0').into()).min(1 << 20));
                power += if minus { -n } else { n };
                len = from + count;
            }
        }
        Some((__scaled(digits, power), len))
    }
    /// `digits * 2^power`, rounded once.
    fn __scaled(digits: u64, power: i32) -> f64 {
        if digits == 0 {
            return 0.0;
        }
        let top = 63 - digits.leading_zeros() as i32 + power;
        if top > 1023 {
            return f64::INFINITY;
        }
        // The place of the last bit that there is room for.
        let last = (top - 52).max(-1074);
        let shift = last - power;
        let whole = if shift <= 0 {
            digits << -shift
        } else if shift > 64 {
            0
        } else {
            let wide = u128::from(digits);
            let (kept, rest, half) = (wide >> shift, wide & ((1 << shift) - 1), 1u128 << (shift - 1));
            (kept + (rest > half || rest == half && kept & 1 == 1) as u128) as u64
        };
        // Two steps, both exact.
        let factor = |n: i32| f64::from_bits(((n + 1023) as u64) << 52);
        if last < -1022 {
            whole as f64 * factor(-1000) * factor(last + 1000)
        } else {
            whole as f64 * factor(last)
        }
    }
    unsafe fn float_at<T: str::FromStr + Copy>(
        at: *const u8,
        end: *mut *const u8,
        hex: fn(f64) -> T,
    ) -> (bool, Option<T>) {
        let (negative, text) = __without_sign(text_at(at));
        let begins = |word: &[u8]| text.get(..word.len()).is_some_and(|t| t.eq_ignore_ascii_case(word));
        let parse = |text: &[u8]| str::from_utf8(text).ok().and_then(|t| t.parse::<T>().ok());
        let named = if begins(b"infinity") {
            8
        } else {
            3 * (begins(b"inf") || begins(b"nan")) as usize
        };
        if let [b'0', b'x' | b'X', rest @ ..] = text {
            if let Some((value, len)) = __hexadecimal_at(rest) {
                tell_end(end, rest.as_ptr().add(len));
                return (negative, Some(hex(value)));
            }
        }
        let len = if named > 0 { named } else { __decimal_len(text) };
        tell_end(end, if len == 0 { at } else { text.as_ptr().add(len) });
        (negative, parse(&text[..len]))
    }
    fn strtod(at: *const u8, end: *mut *const u8) -> f64 {
        unsafe {
            let (negative, value) = float_at::<f64>(at, end, |x| x);
            let value = value.unwrap_or(0.0);
            if value.is_infinite() && !matches!(__without_sign(text_at(at)).1, [b'i' | b'I', ..]) {
                errno = RANGE;
            }
            if negative {
                -value
            } else {
                value
            }
        }
    }
    fn strtof(at: *const u8, end: *mut *const u8) -> f32 {
        unsafe {
            let (negative, value) = float_at::<f32>(at, end, |x| x as f32);
            let value = value.unwrap_or(0.0);
            if value.is_infinite() && !matches!(__without_sign(text_at(at)).1, [b'i' | b'I', ..]) {
                errno = RANGE;
            }
            if negative {
                -value
            } else {
                value
            }
        }
    }
    fn atof(at: *const u8) -> f64 {
        strtod(at, core::ptr::null_mut())
    }

    // Lists of anything.
    type By = extern "C" fn(*const u8, *const u8) -> i32;
    fn qsort(base: *mut u8, count: usize, size: usize, by: By) {
        // By a heap: in place, and never slow.
        let at = |n: usize| unsafe { base.add(n * size) };
        let swap = |a: usize, b: usize| unsafe { core::ptr::swap_nonoverlapping(at(a), at(b), size) };
        let sink = |mut top: usize, end: usize| loop {
            let mut child = 2 * top + 1;
            if child >= end {
                return;
            }
            if child + 1 < end && by(at(child), at(child + 1)) < 0 {
                child += 1;
            }
            if by(at(top), at(child)) >= 0 {
                return;
            }
            swap(top, child);
            top = child;
        };
        for top in (0..count / 2).rev() {
            sink(top, count);
        }
        for end in (1..count).rev() {
            swap(0, end);
            sink(0, end);
        }
    }
    fn bsearch(key: *const u8, base: *const u8, count: usize, size: usize, by: By) -> *const u8 {
        let (mut from, mut to) = (0, count);
        while from < to {
            let middle = from + (to - from) / 2;
            let at = unsafe { base.add(middle * size) };
            match by(key, at) {
                0 => return at,
                n if n < 0 => to = middle,
                _ => from = middle + 1,
            }
        }
        core::ptr::null()
    }

    // Texts.
    unsafe fn compared(a: *const u8, b: *const u8, most: usize, fold: fn(&u8) -> u8) -> i32 {
        for i in 0..most {
            let (x, y) = (fold(&*a.add(i)), fold(&*b.add(i)));
            if x != y || x == 0 {
                return i32::from(x) - i32::from(y);
            }
        }
        0
    }
    fn strcmp(a: *const u8, b: *const u8) -> i32 {
        unsafe { compared(a, b, usize::MAX, |c| *c) }
    }
    fn strncmp(a: *const u8, b: *const u8, most: usize) -> i32 {
        unsafe { compared(a, b, most, |c| *c) }
    }
    fn strcasecmp(a: *const u8, b: *const u8) -> i32 {
        unsafe { compared(a, b, usize::MAX, u8::to_ascii_lowercase) }
    }
    fn strncasecmp(a: *const u8, b: *const u8, most: usize) -> i32 {
        unsafe { compared(a, b, most, u8::to_ascii_lowercase) }
    }
    fn strnlen(at: *const u8, most: usize) -> usize {
        (0..most).find(|i| unsafe { *at.add(*i) == 0 }).unwrap_or(most)
    }
    fn strcpy(to: *mut u8, from: *const u8) -> *mut u8 {
        unsafe { core::ptr::copy_nonoverlapping(from, to, strlen(from) + 1) };
        to
    }
    fn strncpy(to: *mut u8, from: *const u8, room: usize) -> *mut u8 {
        let len = strnlen(from, room);
        unsafe {
            core::ptr::copy_nonoverlapping(from, to, len);
            core::ptr::write_bytes(to.add(len), 0, room - len);
        }
        to
    }
    fn strcat(to: *mut u8, from: *const u8) -> *mut u8 {
        strcpy(unsafe { to.add(strlen(to)) }, from);
        to
    }
    fn strncat(to: *mut u8, from: *const u8, most: usize) -> *mut u8 {
        let len = strnlen(from, most);
        unsafe {
            let end = to.add(strlen(to));
            core::ptr::copy_nonoverlapping(from, end, len);
            *end.add(len) = 0;
        }
        to
    }
    fn strdup(from: *const u8) -> *mut u8 {
        strndup(from, usize::MAX)
    }
    fn strndup(from: *const u8, most: usize) -> *mut u8 {
        let len = strnlen(from, most);
        unsafe {
            let to = malloc(len + 1);
            if to.is_null() {
                errno = 48;
                return to;
            }
            core::ptr::copy_nonoverlapping(from, to, len);
            *to.add(len) = 0;
            to
        }
    }
    unsafe fn place(at: *const u8, found: Option<usize>) -> *const u8 {
        found.map_or(core::ptr::null(), |i| at.add(i))
    }
    fn memchr(at: *const u8, byte: i32, len: usize) -> *const u8 {
        unsafe { place(at, (0..len).find(|i| *at.add(*i) == byte as u8)) }
    }
    // The 0 at the end can be looked for, too.
    fn strchr(at: *const u8, byte: i32) -> *const u8 {
        memchr(at, byte, unsafe { strlen(at) } + 1)
    }
    fn strrchr(at: *const u8, byte: i32) -> *const u8 {
        unsafe { place(at, (0..strlen(at) + 1).rfind(|i| *at.add(*i) == byte as u8)) }
    }
    fn strstr(at: *const u8, what: *const u8) -> *const u8 {
        unsafe {
            let (text, what) = (text_at(at), text_at(what));
            place(at, (0..=text.len()).find(|i| text[*i..].starts_with(what)))
        }
    }
    fn strspn(at: *const u8, of: *const u8) -> usize {
        unsafe { text_at(at).iter().take_while(|c| text_at(of).contains(c)).count() }
    }
    fn strcspn(at: *const u8, of: *const u8) -> usize {
        unsafe { text_at(at).iter().take_while(|c| !text_at(of).contains(c)).count() }
    }
    fn strpbrk(at: *const u8, of: *const u8) -> *const u8 {
        let found = strcspn(at, of);
        unsafe { place(at, Some(found).filter(|i| *at.add(*i) != 0)) }
    }

    // Characters.
    fn __is(c: i32, what: fn(&u8) -> bool) -> i32 {
        u8::try_from(c).is_ok_and(|c| what(&c)) as i32
    }
    fn isalnum(c: i32) -> i32 {
        __is(c, u8::is_ascii_alphanumeric)
    }
    fn isalpha(c: i32) -> i32 {
        __is(c, u8::is_ascii_alphabetic)
    }
    fn isdigit(c: i32) -> i32 {
        __is(c, u8::is_ascii_digit)
    }
    fn isxdigit(c: i32) -> i32 {
        __is(c, u8::is_ascii_hexdigit)
    }
    fn isupper(c: i32) -> i32 {
        __is(c, u8::is_ascii_uppercase)
    }
    fn islower(c: i32) -> i32 {
        __is(c, u8::is_ascii_lowercase)
    }
    fn ispunct(c: i32) -> i32 {
        __is(c, u8::is_ascii_punctuation)
    }
    fn isgraph(c: i32) -> i32 {
        __is(c, u8::is_ascii_graphic)
    }
    fn iscntrl(c: i32) -> i32 {
        __is(c, u8::is_ascii_control)
    }
    fn isprint(c: i32) -> i32 {
        __is(c, |c| (b' '..=b'~').contains(c))
    }
    fn isblank(c: i32) -> i32 {
        __is(c, |c| matches!(c, b' ' | b'\t'))
    }
    fn isspace(c: i32) -> i32 {
        __is(c, |c| __is_space(*c))
    }
    fn tolower(c: i32) -> i32 {
        u8::try_from(c).map_or(c, |c| c.to_ascii_lowercase().into())
    }
    fn toupper(c: i32) -> i32 {
        u8::try_from(c).map_or(c, |c| c.to_ascii_uppercase().into())
    }
}
