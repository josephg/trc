//! `options(att_syntax)`: turns instructions as AT&T writes them, `movl $5, 8(%rax,%rcx,4)`, into the syntax of Intel,
//! `mov dword ptr [rax + rcx * 4 + 8], 5`, that `asm_x86` reads.
use crate::asm::num;

const SIZES: [(char, &str); 4] = [('b', "byte"), ('w', "word"), ('l', "dword"), ('q', "qword")];
/// Those that may have the size of their operands as a letter behind them. After `j`, `cmov` and `set` there are
/// conditions, of which some look like that.
const SIZED: &str = " mov movabs add sub and or xor cmp test adc sbb lea inc dec neg not mul imul div \
    idiv shl shr sar sal rol ror rcl rcr shld shrd push pop call jmp ret xchg xadd cmpxchg bt bts btr btc \
    bsf bsr popcnt lzcnt tzcnt bswap movnti \
 cvtsi2sd cvtsi2ss vcvtsi2sd vcvtsi2ss adcx adox crc32 rdrand rdseed andn shlx shrx sarx rorx bzhi bextr \
 blsr blsi blsmsk pdep pext mulx in out ";
/// Without operands these have other names.
const NAMES: [(&str, &str); 24] = [
    ("cltq", "cdqe"),
    ("cqto", "cqo"),
    ("cltd", "cdq"),
    ("cwtl", "cwde"),
    ("cwtd", "cwd"),
    ("cbtw", "cbw"),
    ("movsl", "movsd"),
    ("stosl", "stosd"),
    ("lodsl", "lodsd"),
    ("scasl", "scasd"),
    ("cmpsl", "cmpsd"),
    ("insl", "insd"),
    ("outsl", "outsd"),
    ("retq", "ret"),
    ("leaveq", "leave"),
    ("lretq", "retfq"),
    ("pushfq", "pushfq"),
    ("popfq", "popfq"),
    ("iretq", "iretq"),
    ("sysretq", "sysretq"),
    ("ret", "ret"),
    ("movsq", "movsq"),
    ("movsb", "movsb"),
    ("movsw", "movsw"),
];

/// A register, a number or a place; with `size`, how much there is at the place.
fn operand(s: &str, size: Option<&str>) -> Result<String, crate::asm::Refused> {
    if let Some(r) = s.strip_prefix('%') {
        if r.contains(':') {
            return Err(crate::asm::Refused::by_us(format!("unsupported: a segment in `{s}` with `att_syntax`")));
        }
        return Ok(r.trim().into());
    }
    if let Some(n) = s.strip_prefix('$') {
        return Ok(n.trim().into());
    }
    let size = size.map_or(String::new(), |z| format!("{z} ptr "));
    let Some((off, inner)) = s
        .strip_suffix(')')
        .and_then(|t| Some((s[..t.rfind('(')?].trim(), &t[t.rfind('(')? + 1..])))
        .filter(|x| x.1.contains('%'))
    else {
        return Ok(format!("{size}[{s}]"));
    };
    let l: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
    let mut o = vec![];
    if !l[0].is_empty() {
        o.push(l[0].trim_start_matches('%').to_string());
    }
    if let Some(i) = l.get(1).filter(|i| !i.is_empty()) {
        o.push(format!("{} * {}", i.trim_start_matches('%'), l.get(2).filter(|n| !n.is_empty()).unwrap_or(&"1")));
    }
    // Relative to the code a name is a place there.
    if !off.is_empty() {
        o.push(if num(off).is_some() {
            format!("({off})")
        } else {
            off.into()
        });
    }
    if l.len() > 3 {
        return Err(format!("invalid operand `{s}`").into());
    }
    Ok(format!("{size}[{}]", o.join(" + ")))
}
/// The name in the syntax of Intel, the size that places in memory have, and of a source that is smaller than its
/// target.
fn name(op: &str, args: &[String]) -> (String, Option<&'static str>) {
    let vector = args.iter().any(|a| a.starts_with("%xmm") || a.starts_with("%ymm"));
    if args.is_empty() {
        return (NAMES.iter().find(|n| n.0 == op).map_or(op, |n| n.1).into(), None);
    }
    // `movzbl`: from 8 bits to 32.
    if let Some((k, t)) = ["movz", "movs"].iter().find_map(|k| Some((*k, op.strip_prefix(k)?))) {
        if t.len() == 2 && !vector {
            if let (Some(from), Some(_)) = (size(&t[..1]), size(&t[1..])) {
                return (
                    if from == "dword" {
                        "movsxd".into()
                    } else {
                        format!("{k}x")
                    },
                    Some(from),
                );
            }
        }
    }
    if let Some(s) = op.strip_prefix("cmov") {
        if let Some(c) = s.strip_suffix(['w', 'l', 'q']).filter(|c| !matches!(*c, "" | "n")) {
            return (format!("cmov{c}"), None);
        }
    }
    if let Some((n, z)) = op
        .len()
        .checked_sub(1)
        .map(|i| (&op[..i], &op[i..]))
        .and_then(|(n, z)| Some((n, size(z)?)))
    {
        if SIZED.contains(&format!(" {n} ")) && !(vector && n == "mov") {
            return (n.into(), Some(z));
        }
    }
    (op.into(), None)
}
fn size(s: &str) -> Option<&'static str> {
    SIZES.iter().find(|z| s.len() == 1 && s.starts_with(z.0)).map(|z| z.1)
}
/// The instruction `op` with `args`.
pub fn intel(op: &str, args: &[String]) -> Result<(String, Vec<String>), crate::asm::Refused> {
    if matches!(op, "lock" | "rep" | "repe" | "repz" | "repne" | "repnz") {
        let Some(first) = args.first() else {
            return Ok((op.into(), vec![]));
        };
        let (n, a) = first.split_once(char::is_whitespace).unwrap_or((first, ""));
        let l: Vec<String> = (!a.is_empty())
            .then(|| a.trim().to_string())
            .into_iter()
            .chain(args[1..].iter().cloned())
            .collect();
        let (n, mut l) = intel(&n.to_ascii_lowercase(), &l)?;
        if l.is_empty() {
            l.push(n);
        } else {
            l[0] = format!("{n} {}", l[0]);
        }
        return Ok((op.into(), l));
    }
    let (n, z) = name(op, args);
    // `jmp 1f`, but `jmp *%rax` and `jmp *8(%rax)`.
    if let ([a], true) = (args, n == "call" || n.starts_with('j')) {
        return Ok(match a.strip_prefix('*') {
            Some(a) => (n, vec![operand(a.trim(), Some("qword"))?]),
            None => (n, vec![a.clone()]),
        });
    }
    // A count of 1 may be left out, and what is shifted then stands alone.
    let l = args
        .iter()
        .rev()
        .map(|a| operand(a, z.filter(|_| n != "lea")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((n, l))
}
