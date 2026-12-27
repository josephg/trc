#!/usr/bin/env python3
"""tests/slow_constants.py COMPILER [ARGS..]: constants, items in macros and bounds that once took far too long to compile.

Each is compared with a similar one and with the same compiler: by the instructions that it takes, which do not depend on what else the machine does, or without `perf` by processor time."""
import os
import resource
import shutil
import subprocess
import sys
import tempfile

SIZE = 32 << 20
FILE = 'static DATA: {kind} = {macro}!("{macro}.dat"); fn main() {{ println!("{{}}", DATA.len()); }}'
LOOP = """const fn f(t: &[u8]) -> usize {{ let (mut n, mut i) = (0, 0); while i < 300000 {{ if i > {limit} {{ n += 1; }} i += 1; }} n + t.len() }}
static X: usize = f(b"abc"); fn main() {{ println!("{{}}", X); }}"""


def has_perf():
    if not shutil.which("perf"):
        return False
    return subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode == 0


COUNTS = has_perf()
# Instructions are shown as the time that they take at this rate, as in tools/growth.py.
PER_SECOND = 8e9


def measured(folder, command):
    """What `command` gave, and what it took: the instructions of all its threads, or where there is no `perf` their processor time, which a busy machine makes longer."""
    if COUNTS:
        counted = os.path.join(folder, "counted")
        result = subprocess.run(["perf", "stat", "-x", ",", "-o", counted, "-e", "instructions:u", *command], capture_output=True, text=True, timeout=120)
        with open(counted) as file:
            return result, next(int(line.split(",")[0]) for line in file if "instructions" in line) / PER_SECOND
    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime
    result = subprocess.run(command, capture_output=True, text=True, timeout=120)
    return result, resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime - before


def seconds(folder, compiler, name, text, error=None):
    """The least that a compilation of `text` took, of three where time is measured. `error`: what the compiler must say."""
    source = os.path.join(folder, name + ".rs")
    with open(source, "w") as file:
        file.write(text)
    times = []
    for _ in range(2 if COUNTS else 4):  # the first one may make images, too
        result, time = measured(folder, [*compiler, source, "-o", os.path.join(folder, "program")])
        if (error not in result.stderr) if error else result.returncode != 0:
            sys.exit("FAIL: " + result.stderr[-1000:])
        times.append(time)
    return min(times[1:])


def compare(what, slow, other, most):
    """Has the one been at most `most` times as slow as the other, but for a little?"""
    good = slow <= most * other + 0.05
    print(f"{'ok' if good else 'FAIL'}: {what}: {slow:.2f} s, the other {other:.2f} s")
    return good


def included_files(folder, compiler):
    """`include_bytes!` made a formatted text of each byte."""
    times = {}
    for macro, data, kind in ("include_str", b"abcdefg\n", "&str"), ("include_bytes", bytes(range(248, 256)), "&[u8]"):
        with open(os.path.join(folder, macro + ".dat"), "wb") as file:
            file.write(data * (SIZE // len(data)))
        times[macro] = seconds(folder, compiler, macro, FILE.format(macro=macro, kind=kind))
    return compare("32 MB as bytes, and as text", times["include_bytes"], times["include_str"], 4)


def loops(folder, compiler):
    """`len` of a slice took as long as 80 other steps of a constant fn."""
    slow = seconds(folder, compiler, "len", LOOP.format(limit="t.len()"))
    other = seconds(folder, compiler, "number", LOOP.format(limit="3"))
    return compare("a loop with `len`, and without", slow, other, 5)


def calls_in_an_expansion(folder, compiler):
    """Each call of a macro that makes items, in the body of a fn that another macro made, read all of that to its end, for a `use` that brings the name: a first build of tokio took 6 s."""
    items = "\n".join(f"pub fn f{i}(x: u32) -> u32 {{ item! {{ const C: u32 = {i}; }} x + C }}" for i in range(6000))
    item = "macro_rules! item { ($i:item) => { $i } }\n"
    made = seconds(folder, compiler, "made", f"{item}macro_rules! items {{ ($($t:tt)*) => {{ $($t)* }} }}\nitems! {{ {items} }}\nfn main() {{}}")
    plain = seconds(folder, compiler, "plain", f"{item}{items}\nfn main() {{}}")
    return compare("20000 calls of a macro in an expansion, and outside", made, plain, 5)


def file_in_an_expansion(folder, compiler):
    """The same for a call in a file that an expansion asks for: all between the text of the file and that of the expansion was read, 139 million empty places."""
    with open(os.path.join(folder, "other.rs"), "w") as file:
        file.write("pub fn f() -> u32 { item! { const C: u32 = 3; } C }")
    item = "macro_rules! item { ($i:item) => { $i } }\n"
    made = seconds(folder, compiler, "asks", f"{item}macro_rules! file {{ ($n:ident) => {{ mod $n; }} }}\nfile!(other);\nfn main() {{ other::f(); }}")
    plain = seconds(folder, compiler, "names", f"{item}mod other;\nfn main() {{ other::f(); }}")
    return compare("a file that a macro asks for, and one of `mod`", made, plain, 2)


# As `Dimension` of ndarray 0.17: the bounds of each associated type name five more, whose bounds name five more each.
DIMENSIONS = """
trait DimMax<O> { type Output: Dimension; }
trait DimAdd<O> { type Output: Dimension; }
trait IntoDimension { type Dim: Dimension; }
trait Dimension: Clone + Default + PartialEq + std::fmt::Debug + std::ops::Add<Self, Output = Self> + std::ops::Sub<Self, Output = Self>
    + DimMax<Self, Output = Self> + DimMax<<Self as Dimension>::Smaller, Output = Self>
    + DimMax<<Self as Dimension>::Larger, Output = <Self as Dimension>::Larger>
    + DimAdd<Self> + DimAdd<<Self as Dimension>::Smaller> + DimAdd<<Self as Dimension>::Larger> {
    type Pattern: IntoDimension<Dim = Self> + Clone + Default;
    type Smaller: Dimension;
    type Larger: Dimension;
    fn n(&self) -> usize;
}
"""
ONE_DIMENSION = """
trait Dimension: Clone + Default + PartialEq + std::fmt::Debug + std::ops::Add<Self, Output = Self> + std::ops::Sub<Self, Output = Self> {
    type Pattern; type Smaller; type Larger;
    fn n(&self) -> usize;
}
"""


def bounds_that_name_bounds(folder, compiler):
    """All bounds of what a bound names came into scope, for each fn again: 2100 of them in ndarray, which took minutes."""
    function = "pub fn f{0}<D: Dimension>(a: &D, b: D) -> usize {{ let c = a.clone() + b; if c == *a {{ c.n() }} else {{ a.n() }} }}"
    functions = "\n".join(function.format(i) for i in range(400)) + "\nfn main() {}"
    many = seconds(folder, compiler, "many", DIMENSIONS + functions)
    few = seconds(folder, compiler, "few", ONE_DIMENSION + functions)
    return compare("400 fns with a bound that brings others without end, and with a plain one", many, few, 5)


def endless_recursion(folder, compiler):
    """With -O each fn took in twelve more, of which each did the same: 5 s and four million types until the error came."""
    optimised = [*compiler, "-O"]
    endless = "fn f<T>() { f::<Option<T>>(); } fn main() { f::<i32>(); }"
    slow = seconds(folder, optimised, "endless", endless, "reached the recursion limit while instantiating")
    other = seconds(folder, optimised, "once", "fn f<T>() {} fn main() { f::<i32>(); }")
    return compare("a fn that calls itself with other types without end, and one that does not", slow, other, 5)


def circle_of_calls(folder, compiler):
    """With -O each fn of a circle of calls went around the whole circle again: a parser of 75000 fns took 3 s."""
    optimised = [*compiler, "-O"]
    count = 3000
    ends = 'fn main() { let n = std::env::args().count() as u32; assert!(f0(n) < 10000); }'
    text = "fn f{0}(d: u32) -> u32 {{ if d == 0 {{ {0} }} else {{ f{1}(d - 1) ^ f{2}(d - 1) }} }}\n"
    circle = "".join(text.format(i, (i * 7 + 1) % count, (i * 5 + 3) % count) for i in range(count))
    line = "".join(text.format(i, i + 1, i + 2) for i in range(count)) + f"fn f{count}(d: u32) -> u32 {{ d }} fn f{count + 1}(d: u32) -> u32 {{ d }}\n"
    slow = seconds(folder, optimised, "circle", circle + ends)
    return compare("3000 fns that call each other in a circle, and in a line", slow, seconds(folder, optimised, "line", line + ends), 3)


def calls_of_c(folder, compiler):
    """For each use of a fn in an `extern` block the block was read from there to its start, for the name behind `extern`: 10 % of a test that stands on libc."""
    names = [f"some_function_{i}" for i in range(20000)]
    calls = "fn main() { if std::env::args().count() > 100 { unsafe { " + " ".join(f"{name}();" for name in names) + " } } }"
    linked = "#[no_mangle] pub extern \"C\" fn {}() {{}}"
    made = "mod made { " + " ".join(linked.format(name) for name in names) + " }\n"
    declared = [f"fn {name}();" for name in names]
    one = made + 'extern "C" { ' + " ".join(declared) + " }\n" + calls
    many = made + "\n".join(f'extern "C" {{ {text} }}' for text in declared) + "\n" + calls
    return compare("20000 calls of fns of one `extern` block, and of one each", seconds(folder, compiler, "one", one), seconds(folder, compiler, "many", many), 2)


def borrows_in_a_let(folder, compiler):
    """For each `&` in the initialiser of a `let` all of that was read from its start; and for one that a macro makes all that lies between the text of files and that of macros, 130 million empty places."""
    head = "fn f(x: &[&u32]) -> usize { x.len() }\n"
    head += "fn seven() -> u32 { 7 }\n"
    long = head + "fn main() { let a = [" + "&seven(), " * 20000 + "]; f(&a); }"
    short = head + "fn main() {" + " let a = [&seven()]; f(&a);" * 5000 + " }"
    made = head + "macro_rules! lend { ($x:expr) => { &$x } }\n"
    made += "fn main() {" + " let a = lend!(seven()); assert!(*a == 7);" * 10 + " }"
    block = head + "fn main() { let a = {" + " let b = f(&[&seven()]); assert!(b == 1);" * 5000 + " 7 }; assert!(a == 7); }"
    other = seconds(folder, compiler, "short", short)
    good = compare("a `let` with 20000 `&`, and 5000 with one", seconds(folder, compiler, "long", long), other, 3)
    good &= compare("a `let` with 5000 in it, and 5000 alone", seconds(folder, compiler, "block", block), other, 3)
    return compare("10 `&` that a macro makes, and 5000 others", seconds(folder, compiler, "made", made), other, 3) and good


def macros_in_a_let(folder, compiler):
    """For each macro in what a macro makes of a statement, all text from the initialiser around it to there was read, that of all crates: tokio took four times as long."""
    head = "macro_rules! number { () => { 7 } }\nmacro_rules! count { ($n:ident) => { $n += number!(); } }\n"
    body = "let mut n = 0;" + " count!(n);" * 200 + " assert!(n == 1400);"
    inside = seconds(folder, compiler, "inside", head + "fn main() { let _a = { " + body + " n }; }")
    alone = seconds(folder, compiler, "alone", head + "fn main() { " + body + " }")
    return compare("200 macros of statements in a `let`, and alone", inside, alone, 3)


def clone_of_pairs(folder, compiler):
    """If `clone` only copies was asked again for each field of each field: twice the work for each level."""
    levels = 26
    text = "#[derive(Clone)] struct S0(u32);\n"
    text += "".join(f"#[derive(Clone)] struct S{i}(S{i - 1}, S{i - 1});\n" for i in range(1, levels))
    text += f"type Last = S{levels - 1};\nfn main() {{ let f: fn(&Last) -> Last = Clone::clone; assert!(f as usize != 0); }}"
    other = "fn main() { let a = Some(String::new()); let _b = a.clone(); }"
    return compare("clone of 26 levels of pairs, and of a string", seconds(folder, compiler, "pairs", text), seconds(folder, compiler, "string", other), 3)


def captured_variables(folder, compiler):
    """Each use of a captured variable was looked for among all those before it, and what was noted of each was looked through
    after each statement."""
    count = 16000
    made = "".join(f"let v{i} = Box::new({i}u64);\n" for i in range(count)) + "let mut sum = 0u64;\n"
    used = "".join(f"sum += *v{i};\n" for i in range(count))
    closure = seconds(folder, compiler, "closure", f"fn main() {{ {made} let mut f = || {{ {used} }}; f(); assert!(sum > 0); }}")
    plain = seconds(folder, compiler, "body", f"fn main() {{ {made} {used} assert!(sum > 0); }}")
    return compare("a closure that uses 16000 variables, and the same without one", closure, plain, 3)


def read_once(folder, compiler):
    """A program with an `env!` or `include_str!` that a macro makes was compiled twice, with all that it needs of other crates."""
    source = os.path.join(folder, "once.rs")
    with open(source, "w") as file:
        file.write("macro_rules! of { ($m:ident, $x:expr) => { $m!($x) } }\n")
        file.write('fn main() { print!("{}{}", of!(env, "PATH").len(), of!(include_str, "once.rs").len()); }')
    command = [*compiler, source, "-o", os.path.join(folder, "once")]
    said = subprocess.run(command, capture_output=True, text=True, timeout=120, env={**os.environ, "SUBT": "1"}).stderr
    times = sum(line.strip().startswith("batches ") for line in said.splitlines())
    print(f"{'ok' if times == 1 else 'FAIL'}: bodies of a program whose macros name a file and a variable are read {times} times")
    return times == 1


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        tests = [included_files, loops, calls_in_an_expansion, file_in_an_expansion, bounds_that_name_bounds, endless_recursion, circle_of_calls, calls_of_c, borrows_in_a_let, macros_in_a_let, clone_of_pairs, captured_variables, read_once]
        results = [test(folder, compiler) for test in tests]
    sys.exit(not all(results))


main()
