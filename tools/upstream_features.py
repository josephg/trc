"""Which parts of Rust a test needs, found by reading its tokens; used by upstream.py for "what to do next".

Each line: name, group, pattern, probe. The pattern is searched in the text of the test after `flat`: tokens with one space between them, strings as "s", chars as 'c',
lifetimes as 'a, floats as 1.0, attributes in A{ .. }A. The probe is a small program with only this feature: a feature counts as missing if the compiler rejects its probe,
so the report follows the compiler without anybody editing a list. No probe: always missing (put one in once it can work).
Groups: lang = the compiler; lib = names of core/alloc/std; macro = built-in macros; attr = attributes and crate settings."""
import re

W = r'[A-Za-z_][A-Za-z0-9_]*'
M = 'fn main() {{ {} }}'.format
F = []
def f(name, group, pat, probe=None): F.append((name, group, re.compile(pat) if pat else None, probe))

# --- attributes and crate settings
f('attribute: feature, crate_type, recursion_limit ..', 'attr', r'A\{ (feature|crate_type|crate_name|recursion_limit|type_length_limit|register_tool|rustfmt|clippy|miri|diagnostic|crate_id) ', '#![crate_name = "x"]\n#![recursion_limit = "100"]\n' + M(''))
f('attribute: hints (inline, must_use, cold ..)', 'attr', r'A\{ (inline|must_use|cold|track_caller|non_exhaustive|automatically_derived|deprecated|optimize|coverage|test|bench|ignore|should_panic|debugger_visualizer|collapse_debuginfo|expect|no_implicit_prelude|proc_macro\w*) ', '#[inline] #[must_use] #[cold] #[track_caller] fn f() -> i32 { 1 }\n' + M('let _ = f();'))
f('attribute: repr', 'attr', r'A\{ repr ', '#[repr(C)] struct A { a: u8, b: u32 } #[repr(u8)] enum E { A, B }\n' + M('let _ = (A { a: 1, b: 2 }, E::A, E::B);'))
f('attribute: symbols (no_mangle, export_name, link ..)', 'attr', r'A\{ (unsafe \( )?(no_mangle|export_name|link|link_name|link_section|used|linkage|naked|target_feature|ffi_const|global_allocator|instruction_set) ', '#[no_mangle] pub extern "C" fn f() {}\n' + M('f();'))
f('attribute: no_std, no_core, no_main, lang items', 'attr', r'A\{ (no_std|no_core|no_main|lang|panic_handler|alloc_error_handler|needs_\w+|compiler_builtins|prelude_import|macro_reexport) ')
f('attribute: internal (rustc_*, stable, fundamental ..)', 'attr', r'A\{ (rustc_\w+|stable|unstable|fundamental|marker|allow_internal_unstable|may_dangle|const_trait|thread_local|custom_mir|type_const|pointee|unsafe_no_drop_flag|splat|sanitize|start|no_link|coroutine|custom_test_frameworks|test_runner|reexport_test_harness_main|contracts) ')
f('attributes on expressions, params, generics, fields of literals', 'attr', r'[(,=] A\{', M('let _x = #[allow(unused)] 1;'))
for t in 'Debug PartialEq Eq PartialOrd Ord Hash Default'.split():
    use = {'Debug': '', 'PartialEq': 'assert!(S(1) == S(1));', 'Eq': 'assert!(S(1) == S(1));', 'PartialOrd': 'assert!(S(1) < S(2));', 'Ord': 'assert!(S(1) < S(2));', 'Hash': '', 'Default': 'let S(x) = Default::default(); let _: i32 = x;'}[t]
    with_ = {'Eq': 'PartialEq, ', 'PartialOrd': 'PartialEq, ', 'Ord': 'PartialEq, Eq, PartialOrd, '}.get(t, '')
    f(f'derive({t})', 'lang', r'A\{ (cfg_attr .*?)?derive \( [^}]*?\b' + t + r'\b', f'#[derive({with_}{t})] struct S(i32);\n' + M(use))
f('derive of a proc macro or an unstable one', 'lang', r'A\{ derive \( (?=[^)]*\b(?!Debug\b|PartialEq\b|Eq\b|PartialOrd\b|Ord\b|Hash\b|Default\b|Clone\b|Copy\b|std\b|core\b|crate\b)[A-Za-z_]\w* )')

# --- language
f('dyn', 'lang', r'\bdyn\b', 'trait T { fn f(&self) -> i32; } impl T for i32 { fn f(&self) -> i32 { *self } }\n' + M('let x: &dyn T = &3; assert!(x.f() == 3);'))
f('trait objects without dyn (2015)', 'lang', None)
f('impl Trait', 'lang', r'(-> |: |< |& |mut |\'a |, |\( |= |\+ )impl (?!const )(?!<)', 'fn f(x: impl Copy) -> impl Copy { x }\n' + M('f(1);'))
f('trait bounds with ?Sized', 'lang', r'\? (Sized|std|core|::)', 'fn f<T: ?Sized>(_: &T) {}\n' + M('f("a");'))
f('lifetimes: higher-ranked (for<..>)', 'lang', r"\bfor < (>|'a|const|T)", "fn f<F>(f: F) where F: for<'a> Fn(&'a i32) -> &'a i32 { f(&1); }\n" + M('f(|x| x);'))
f('const generics', 'lang', r'[<,] const ' + W + ' :', 'fn f<const N: usize>(a: [u8; N]) -> usize { N + a.len() }\n' + M('assert!(f([1, 2]) == 4);'))
f('defaults of type parameters', 'lang', None, 'struct S<T = i32>(T);\n' + M('let s: S = S(1); let _ = s.0;'))
f('generic associated types', 'lang', None, "trait T { type A<'a> where Self: 'a; }\n" + "impl T for i32 { type A<'a> = &'a i32; }\n" + M(''))
f('associated type defaults', 'lang', None)
f('bounds on associated types (T: Tr<A: B>)', 'lang', None)
f('const fn', 'lang', r'\bconst (async )?(unsafe )?(extern ("s" )?)?fn\b', 'const fn f(a: i32) -> i32 { a + 1 } const C: i32 = f(1);\n' + M('assert!(C == 2);'))
f('const fn with control flow, calls in constants', 'lang', None, 'const fn f(n: u32) -> u32 { let mut i = 0; let mut s = 0; while i < n { s += i; i += 1; } s } const C: u32 = f(4);\n' + M('assert!(C == 6);'))
f('const blocks', 'lang', r'(?<!\*) const \{', M('let x = const { 1 + 1 }; assert!(x == 2);'))
f('const _', 'lang', r'\bconst _ :', 'const _: () = ();\n' + M(''))
f('extern crate', 'lang', r'\bextern crate (self|std|core|alloc|proc_macro)\b', 'extern crate core;\n' + M(''))
f('other crates (aux-build)', 'lang', None)
f('proc macros', 'lang', None)
f('modules in files', 'lang', None, '')
f('extern fns with a body, other ABIs', 'lang', r'\bextern (?!crate|"C" \{)', 'extern "C" fn f(a: i32) -> i32 { a } extern { fn putchar(a: i32) -> i32; }\n' + M('let g: extern "C" fn(i32) -> i32 = f; assert!(g(1) == 1); unsafe { putchar(65); }'))
f('variadic fns', 'lang', r', \.\.\. \)|: \.\.\.', 'extern "C" { fn printf(f: *const u8, ...) -> i32; }\n' + M('unsafe { printf(b"%d\\n\\0" as *const u8, 1i32); }'))
f('floats', 'lang', r'\b(f32|f64|1\.0)\b', M('let a = 1.5f64; let b = a * 2.0; assert!(b == 3.0); assert!(b as i32 == 3);'))
f('f16, f128', 'lang', r'\b(f16|f128)\b')
f('i128, u128', 'lang', r'\b(i128|u128)\b|\d[ui]128\b', M('let a = 1u128 << 100; assert!(a >> 100 == 1);'))
f('? operator', 'lang', r'[)A-Za-z0-9_\]}>] \? (?!Sized|const|async|std|core|::)', 'fn f(a: Result<i32, i32>) -> Result<i32, i32> { let x = a?; Ok(x + 1) }\n' + M('assert!(matches!(f(Ok(1)), Ok(2)));'))
f('operators on own types (std::ops)', 'lang', r'\b(Add|Sub|Mul|Div|Rem|Neg|Not|BitAnd|BitOr|BitXor|Shl|Shr|AddAssign|SubAssign|MulAssign|DivAssign|RemAssign|BitOrAssign|BitAndAssign|BitXorAssign|ShlAssign|ShrAssign)\b', 'use std::ops::Add; #[derive(Clone, Copy)] struct A(i32); impl Add for A { type Output = A; fn add(self, o: A) -> A { A(self.0 + o.0) } }\n' + M('assert!((A(1) + A(2)).0 == 3);'))
f('Index, IndexMut', 'lang', r'\b(Index|IndexMut)\b', 'use std::ops::Index; struct A(i32); impl Index<usize> for A { type Output = i32; fn index(&self, _: usize) -> &i32 { &self.0 } }\n' + M('assert!(A(1)[2] == 1);'))
f('Deref, DerefMut', 'lang', r'\b(Deref|DerefMut)\b', 'use std::ops::Deref; struct A(i32); impl Deref for A { type Target = i32; fn deref(&self) -> &i32 { &self.0 } }\n' + M('assert!(*A(1) == 1);'))
f('Fn traits by hand, unboxed closures', 'lang', r'\bextern "rust-call"')
f('PartialEq, PartialOrd by hand', 'lang', r'\b(PartialEq|PartialOrd|Eq|Ord)\b(?![^{]*\}A)', 'struct A(i32); impl PartialEq for A { fn eq(&self, o: &A) -> bool { self.0 == o.0 } }\n' + M('assert!(A(1) == A(1));'))
f('comparison of tuples, arrays, slices, unit', 'lang', r'[!=]= (\( [^()]*,|\( \)|\[|& \[)|assert_(eq|ne) ! \( [^;]*(\( [^;,()]*,|\[ [^;\]]*,|, \( \))', M('assert!((1, 2) == (1, 2)); assert!([1, 2] == [1, 2]); assert!(() == ());'))
f('comparison of strings', 'lang', r'(==|!=) ("s"|& "s")|"s" (==|!=)|assert_(eq|ne) ! \( [^;]*, "s" (, )?\) ;', M('let a = "ab"; assert!(a == "ab"); assert_eq!(a, "ab");'))
f('comparison of references, pointers, bools, chars', 'lang', None, M('let (a, b) = (1, 1); assert!(&a == &b); assert!(&a as *const i32 == &a as *const i32); assert_eq!(true, true); assert!(\'a\' < \'b\');'))
f('for over iterators (IntoIterator)', 'lang', None, M('for x in [1, 2] { assert!(x > 0); } for x in &[1, 2] { assert!(*x > 0); }'))
f('ranges as values', 'lang', None, M('let r = 1..3; assert!(r.start == 1); let _ = ..;'))
f('slicing by ranges', 'lang', None, M('let a = [1, 2, 3]; let b = &a[1..]; assert!(b.len() == 2); assert!(a[..1].len() == 1);'))
f('range patterns: half-open, exclusive', 'lang', r"(\d\w*|'c') \.\. (=>|\||\)|,|if\b)|(\d\w*|'c') \.\. (\d\w*|'c'|" + W + r') (=>|\||if\b)|[|({,] \.\.= ', M('match 3u8 { 0..3 => panic!(), 3.. => {} }'))
f('slice patterns', 'lang', r'\[ [^\[\];]*(\.\.|@)[^\[\];]*\] (=>|=[^=]|\))|(let|Some \(|&) \[ [^\];]*\] (=>|=[^=])', M('let a = [1, 2, 3]; let s: &[i32] = &a; if let [x, .., y] = s { assert!(*x + *y == 4); } match s { [f, r @ ..] => assert!(r.len() == 2 && *f == 1), [] => {} }'))
f('let chains', 'lang', r'\b(if|while) (let [^{;]*|[^{;]*) && let\b', M('let a = 1; if let 1 = a && a > 0 {} else { panic!() }'))
f('if let guards', 'lang', r'(\w|\)|\]|\}) if let [^;{}]{0,300}=>', M('match 1 { x if let 1 = x => {} _ => panic!() }'))
f('labelled blocks', 'lang', r"'a : \{", M("let x = 'a: { if true { break 'a 1; } 2 }; assert!(x == 1);"))
f('items in fns: fn', 'lang', None, M('fn g() -> i32 { 1 } assert!(g() == 1);'))
f('items in fns: struct, enum, impl, trait', 'lang', None, M('struct S(i32); impl S { fn f(&self) -> i32 { self.0 } } assert!(S(1).f() == 1);'))
f('items in fns: const, static', 'lang', None, M('const A: i32 = 1; static B: i32 = 2; assert!(A + B == 3);'))
f('items in fns: use, mod, extern, type, macro', 'lang', None, 'mod m { pub fn f() {} }\n' + M('use m::f; type T = i32; let _: T = 1; f();'))
f('union', 'lang', r'\bunion ' + W + r' (<|\{|where)', 'union U { a: u32, b: i32 }\n' + M('let u = U { a: 1 }; assert!(unsafe { u.b } == 1);'))
f('async, await', 'lang', r'\basync\b', 'async fn f() -> i32 { 1 }\n' + M('let _ = f();'))
f('coroutines, gen blocks, yield', 'lang', r'\byield\b|\bgen (\{|fn|move)|\biter !')
f('unsafe: attributes, extern blocks, items (2024)', 'lang', r'A\{ unsafe \(|\bsafe fn|unsafe extern "s" \{', 'unsafe extern "C" { safe fn abs(a: i32) -> i32; }\n' + M('assert!(abs(-1) == 1);'))
f('raw strings, c strings, long escapes', 'lang', r'\bRAWSTR\b', M('assert!(r#"a"b"#.len() == 3); assert!("a\\\n   b".len() == 2);'))
f('raw identifiers', 'lang', r'\br#', M('let r#type = 1; assert!(r#type == 1);'))
f('non-ASCII identifiers', 'lang', r'\bUNI\b', M('let é = 1; assert!(é == 1);'))
f('&raw', 'lang', r'& raw (const|mut)\b', M('let a = 1; let p = &raw const a; assert!(unsafe { *p } == 1);'))
f('asm!', 'lang', r'\b(asm|global_asm|naked_asm|llvm_asm) !')
f('macros: $$, ${..}, unstable parts', 'lang', r'\$ \$|\$ \{')
f('static with interior types, thread_local!', 'lang', r'\bthread_local !')
f('trait aliases, specialization, auto and negative traits', 'lang', r'\btrait ' + W + r' [^{;]*= [^;{]*;|\bdefault (fn|impl|type|const|unsafe)|\bauto trait|impl (< [^{]*> )?! ' + W)
f('const traits', 'lang', r'\bimpl (< [^{;]*> )?const\b|\bconst (unsafe )?(trait|impl)\b|\[ const \]|~ const|: const ' + W)
f('box patterns, box syntax', 'lang', r'\b(box|deref !) [(A-Za-z_&\d]')
f('type ascription, pattern types, unsafe binders, view types', 'lang', r'\b(type_ascribe|pattern_type|unsafe_binder|unwrap_binder|wrap_binder|field_of|builtin) (!|#)')
f('default field values, struct tail expressions', 'lang', None, 'struct S { a: i32, b: i32 }\n' + M('let s = S { a: 1, b: 2 }; let t = S { a: 3, ..s }; assert!(t.b == 2);'))
f('try blocks', 'lang', r'\btry (\{|bikeshed)')
f('become (tail calls)', 'lang', r'\bbecome\b')
f('postfix match, let else ..', 'lang', r'\. match \{|\. use\b|\. yield\b')
f('main that returns a value', 'lang', r'\bfn main \( \) ->', 'fn main() -> Result<(), i32> { Ok(()) }')
f('crates without main (libraries)', 'lang', None, '#![crate_type = "lib"]\npub fn f() {}\n')
f('unwinding (catch_unwind, drops after a panic)', 'lang', r'\b(catch_unwind|resume_unwind|AssertUnwindSafe|UnwindSafe|panicking|set_hook|take_hook)\b', M('std::panic::set_hook(Box::new(|_| {})); let _ = std::panic::catch_unwind(|| {});'))
f('threads', 'lib', r'\b(thread ::|scope \(|spawn \(|JoinHandle)')
f('zero-sized and never types: ! as a type', 'lang', r'(: |< |, |\( |= |as )! ?(,|>|\)|;|=)', 'fn f(x: Result<i32, !>) -> i32 { match x { Ok(a) => a, Err(e) => e } }\n' + M('f(Ok(1));'))
f('type_name, type_id, Any', 'lib', r'\b(type_name|TypeId|Any|type_id)\b')
f('unsized fields and coercions of own types', 'lang', r'\b(Unsize|CoerceUnsized|DispatchFromDyn)\b')

f('statics that refer to statics, &STATIC in constants', 'lang', r'\bstatic (mut )?' + W + r' : [^;]*= [^;]*\b[A-Z][A-Z0-9_]+\b(?! \()', 'static A: i32 = 1; static B: &i32 = &A;\n' + M('assert!(*B == 1);'))
f('array lengths and discriminants with blocks, calls, indexing', 'lang', r'\[ [^;\[\]]*; (\{|[^;\[\]]*\) \]|[^;\[\]]*\[)|\[ [^;\]]*; [^;\]]*\b(as|if|match)\b[^;\]]*\]', 'const A: [usize; 2] = [1, 2];\n' + M('let a = [0; A[1]]; let b = [0; { 1 + 1 }]; assert!(a.len() + b.len() == 4);'))
f('string and byte string patterns', 'lang', r'(\||\{|,|\() "s" (=>|\||\)|,|if)[^;{]*=>|"s" =>', M('match "a" { "a" => {} _ => panic!() } match b"a" { b"a" => {} _ => panic!() }'))
f('constants of other types than scalars as patterns', 'lang', None)
f('parameters without names (2015)', 'lang', None)
f('unsafe fn pointers', 'lang', r'(: |< |\( |as |, |= |-> )unsafe (extern ("\w+" )?)?fn \(', 'unsafe fn f() {}\n' + M('let g: unsafe fn() = f; unsafe { g() }'))
f('comparison of fn pointers', 'lang', None)
f('range patterns: ..= to constants, open at the start', 'lang', r'\.\.\. |\.\.= ' + W + r'( ::| =>| \|)|(=>|,|\(|\{|\|) \.\.= ', 'const A: u8 = 3;\n' + M('match 2u8 { ..=1 => panic!(), 2..=A => {} _ => panic!() }'))
f('global paths (::x) and use {}', 'lang', r'(^|[;{}(=,&<!]|use|return|in) :: ' + W, 'mod m { pub fn f() {} } use {m::f as g};\n' + M('g(); let x = <i32 as ::std::default::Default>::default(); let _ = x;'))
f('statics and types in extern blocks', 'lang', r'extern ("s"|"C" )?\{[^}]*\b(static|type) ', 'extern "C" { static environ: *const u8; }\n' + M('unsafe { let _ = environ; }'))
f('macros that expand to items in a fn', 'lang', None)
f('where after an associated type, empty generics', 'lang', None, 'struct S<>(i32); fn f<>() {}\n' + M('f(); f::<>(); let _ = S(1).0;'))
f('$crate, lifetimes and literals: raw lifetimes', 'lang', r"'r#")
f('Self as a constructor, tuple struct by number of fields', 'lang', None, 'struct S(i32); impl S { fn n() -> Self { Self(1) } }\n' + M('let S { 0: x } = S::n(); assert!(x == 1); let t = S { 0: 2 }; assert!(t.0 == 2);'))
f('shebang line', 'lang', None)

# --- built-in macros
f('println! and the like', 'macro', r'\b(println|print|eprintln|eprint) !', M('println!("{} {:?}", 1, "a"); eprintln!();'))
f('format!, write!, format_args!', 'macro', r'\b(format|write|writeln|format_args|const_format_args) !', M('assert!(format!("{}", 1) == "1");'))
f('vec!', 'macro', r'\bvec !', M('let v = vec![1, 2]; assert!(v.len() == 2);'))
f('include!, env!', 'macro', r'\b(include|include_str|include_bytes|env|option_env) !', M('let _ = option_env!("X");'))
f('dbg!', 'macro', r'\bdbg !', M('let _ = dbg!(1);'))
f('assert!, panic! ..', 'macro', r'\b(assert|assert_eq|assert_ne|panic|unreachable|debug_assert) !', M('assert!(1 == 1, "a {}", 1); assert_eq!(1, 1); if false { panic!("x") }'))

# --- the library. `Name` anywhere in the text, unless the test defines it
def lib(name, words, probe): f(name, 'lib', r'(?<!struct )(?<!enum )(?<!trait )(?<!type )(' + '|'.join(rf'\b{x}\b(?! !)' if re.fullmatch(r'\w+', x) else x for x in words.split(' ')) + ')', probe)
lib('Option', 'Option Some None', M('let a = Some(1); if let Some(x) = a { assert!(x == 1); } assert!(a.is_some() && a.unwrap() == 1);'))
lib('Result', 'Result Ok Err', M('let a: Result<i32, u8> = Ok(1); assert!(a.is_ok() && a.unwrap() == 1);'))
lib('Box', 'Box', M('let b = Box::new(1); assert!(*b == 1);'))
lib('String', 'String ToString to_string to_owned ToOwned Cow from_utf8 to_uppercase', M('let mut s = String::from("a"); s.push_str("b"); assert!(s.len() == 2 && 1.to_string() == "1");'))
lib('Vec', 'Vec with_capacity', M('let mut v = Vec::new(); v.push(1); assert!(v.len() == 1 && v[0] == 1);'))
lib('Rc, Arc', 'Rc Arc Weak', 'use std::rc::Rc;\n' + M('let a = Rc::new(1); assert!(*a.clone() == 1);'))
lib('Cell, RefCell', 'Cell RefCell UnsafeCell OnceCell LazyCell', 'use std::cell::Cell;\n' + M('let a = Cell::new(1); a.set(2); assert!(a.get() == 2);'))
lib('collections', 'HashMap HashSet BTreeMap BTreeSet VecDeque BinaryHeap LinkedList', 'use std::collections::HashMap;\n' + M('let mut m = HashMap::new(); m.insert(1, 2); assert!(m[&1] == 2);'))
lib('std::mem', 'mem size_of size_of_val align_of align_of_val transmute swap replace take forget MaybeUninit ManuallyDrop discriminant zeroed needs_drop offset_of', 'use std::mem;\n' + M('let (mut a, mut b) = (1, 2); mem::swap(&mut a, &mut b); assert!(a == 2 && mem::size_of_val(&a) == 4); mem::forget(a); assert!(unsafe { mem::transmute::<u32, i32>(1) } == 1);'))
lib('drop', 'drop', M('drop(1);'))
lib('std::ptr, NonNull', 'ptr NonNull addr_of addr_of_mut null null_mut read_unaligned write_unaligned read_volatile', 'use std::ptr;\n' + M('let p: *const i32 = ptr::null(); assert!(p.is_null());'))
lib('PhantomData', 'PhantomData', 'use std::marker::PhantomData; struct S<T>(PhantomData<T>);\n' + M('let _: S<i32> = S(PhantomData);'))
lib('marker traits (Send, Sync, Sized, Unpin)', 'Send Sync Unpin Sized', 'fn f<T: Send + Sync + Sized>(_: T) {}\n' + M('f(1);'))
lib('Copy, Clone, Fn.., Drop by path or import', r'(std|core)\s::\s(marker|clone|ops)\s::\s(Copy|Clone|Fn|FnMut|FnOnce|Drop)', 'use std::ops::Drop; struct S; impl Drop for S { fn drop(&mut self) {} }\n' + M('let _s = S;'))
lib('fmt traits (Debug, Display)', 'fmt Formatter Display LowerHex Write', 'use std::fmt; struct S; impl fmt::Display for S { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("a") } }\n' + M(''))
lib('fmt: Debug as a bound or by hand', r'\bDebug(?![^{]*\}A)', 'fn f<T: std::fmt::Debug>(_: T) {}\n' + M('f(1);'))
lib('Default', r'\bDefault(?![^{]*\}A)|\bdefault\s\(', M('let a: i32 = Default::default(); assert!(a == 0);'))
lib('From, Into, AsRef, Borrow', 'From Into AsRef AsMut TryFrom TryInto into from Borrow BorrowMut FromStr parse', M('let a: i64 = 1i32.into(); assert!(a == 1 && u8::try_from(3i32).is_ok());'))
lib('Iterator trait, adaptors', r'Iterator|IntoIterator|DoubleEndedIterator|ExactSizeIterator|FromIterator|Extend|iter|into_iter|iter_mut|collect|repeat|enumerate|zip|chars|bytes|\.\s(map|filter|fold|rev|sum|chain|any|all|next|count|flat_map|step_by|for_each|cloned|copied)\s\(', M('let a = [1, 2, 3]; let s: i32 = a.iter().map(|x| x * 2).sum(); assert!(s == 12);'))
lib('methods of Option and Result', r'\.\s(unwrap|expect|unwrap_or|unwrap_or_else|unwrap_err|is_some|is_none|is_ok|is_err|ok|err|map_err|and_then|ok_or|as_ref|as_mut|get_or_insert_with|unwrap_unchecked|unwrap_or_default)\s\(', M('let a = Some(1); assert!(a.map(|x| x + 1).unwrap_or(0) == 2);'))
lib('Hash, Hasher', r'\bHash(?![^{]*\}A)|Hasher|hash|DefaultHasher', 'use std::hash::Hash; fn f<T: Hash>(_: T) {}\n' + M('f(1);'))
lib('cmp (Ordering, min, max)', 'cmp partial_cmp Ordering Less Greater min max Reverse', M('assert!(1.cmp(&2) == std::cmp::Ordering::Less);'))
lib('atomics', 'atomic AtomicUsize AtomicBool AtomicU32 AtomicI32 AtomicU8 AtomicPtr AtomicU64 AtomicIsize fence SeqCst Relaxed', 'use std::sync::atomic::{AtomicUsize, Ordering};\n' + M('let a = AtomicUsize::new(1); a.fetch_add(1, Ordering::SeqCst); assert!(a.load(Ordering::SeqCst) == 2);'))
lib('Mutex, channels, Once ..', 'Mutex RwLock mpsc channel Once OnceLock LazyLock Condvar Barrier', 'use std::sync::Mutex;\n' + M('let m = Mutex::new(1); *m.lock().unwrap() = 2;'))
lib('process, env, fs, io, net, time', 'process env fs io net time Command stdout stdin stderr Path PathBuf OsString OsStr Instant Duration File Read SystemTime', 'use std::io::Write;\n' + M('std::io::stdout().write_all(b"a").unwrap();'))
lib('ffi (c_int, CString)', 'ffi c_int c_char c_void CString CStr c_long c_uint c_double libc raw_c', 'use std::ffi::c_int;\n' + M('let _: c_int = 1;'))
lib('Future, Pin, task', 'Future Pin Context Poll Waker task Wake pin', 'use std::pin::Pin;\n' + M('let mut a = 1; let _ = Pin::new(&mut a);'))
lib('Error', 'Error', 'use std::error::Error; fn f() -> Result<(), Box<dyn Error>> { Ok(()) }\n' + M('let _ = f();'))
lib('alloc, Layout', 'alloc dealloc Layout GlobalAlloc Global Allocator realloc handle_alloc_error', 'use std::alloc::Layout;\n' + M('let _ = Layout::new::<i32>();'))
lib('RangeBounds and range types by name', 'Range RangeInclusive RangeFrom RangeTo RangeFull RangeBounds Bound', 'use std::ops::Range;\n' + M('let r: Range<i32> = 0..2; assert!(r.end == 2);'))
lib('ControlFlow, Try', 'ControlFlow Try FromResidual', 'use std::ops::ControlFlow;\n' + M('let _: ControlFlow<i32, i32> = ControlFlow::Break(1);'))
lib('num (NonZero, Wrapping)', 'num NonZero NonZeroU32 NonZeroU8 NonZeroUsize Wrapping NonZeroI32 NonZeroU64', 'use std::num::Wrapping;\n' + M('let _ = Wrapping(1);'))
lib('Location, panic info', 'Location PanicInfo PanicHookInfo caller', 'use std::panic::Location;\n' + M('let _ = Location::caller().line();'))
lib('intrinsics, simd, arch', 'intrinsics simd arch stdarch is_x86_feature_detected __m128i', None)
lib('hint', 'hint black_box unreachable_unchecked spin_loop', M('assert!(std::hint::black_box(1) == 1);'))
f('integer and char methods beyond the builtin ones', 'lib', r'\. (pow|checked_\w+|saturating_\w+|overflowing_\w+|leading_zeros|trailing_zeros|count_ones|rotate_left|rotate_right|abs|signum|swap_bytes|to_be|to_le|is_power_of_two|rem_euclid|div_euclid|to_ne_bytes|to_le_bytes|is_alphabetic|is_whitespace|to_digit|len_utf8|is_ascii|to_ascii_uppercase|abs_diff|ilog2|isqrt) \(', M('assert!(2i32.pow(3) == 8 && 8u32.trailing_zeros() == 3 && 1i32.checked_add(1).is_some() && (-1i32).abs() == 1);'))
f('slice and str methods', 'lib', r'\. (sort\w*|contains|starts_with|ends_with|split\w*|first|last|get|get_mut|get_unchecked|concat|join|trim\w*|find|windows|chunks\w*|copy_from_slice|clone_from_slice|as_ptr|as_mut_ptr|to_vec|reverse|fill|is_empty|as_bytes|lines|char_indices|position|binary_search\w*) \(', M('let a = [3, 1]; assert!(a.first().is_some() && a.contains(&1) && !a.is_empty() && "ab".starts_with("a")); a.as_ptr();'))
f('pointer methods', 'lib', r'\. (offset|add|sub|offset_from|wrapping_\w+|cast|is_null|read|write|as_uninit\w*|addr|with_addr|expose_provenance|cast_mut|cast_const|drop_in_place|copy_to\w*|copy_from\w*|byte_add|to_raw_parts) \(', M('let a = [1, 2]; let p = &a[0] as *const i32; assert!(unsafe { *p.offset(1) + p.add(1).read() } == 4 && !p.is_null() && p.cast::<u8>() as usize == p as usize);'))
f('other paths into std', 'lib', None)
f('unstable library', 'lib', None)

TOK = re.compile(r'''
  (?P<ws>\s+) | (?P<lc>//[^\n]*) | (?P<bc>/\*) |
  (?P<raw>(?:b|c)?r(?P<h>\#*)"(?s:.*?)"(?P=h)) | (?P<cs>c"(?:[^"\\]|\\(?s:.))*") | (?P<str>b?"(?:[^"\\]|\\(?s:.))*") |
  (?P<chr>b?'(?:[^'\\\n]|\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]*\}|.))') | (?P<lt>'(?:r\#)?[^\W\d]\w*) |
  (?P<flt>\d[\d_]*(?:\.\d[\d_]*(?:[eE][+-]?[\d_]+)?|[eE][+-]?[\d_]+|\.(?![.\w]))(?:f16|f32|f64|f128)?|\d[\d_]*(?:f16|f32|f64|f128)\b) |
  (?P<num>\d\w*) | (?P<id>(?:r\#)?[^\W\d]\w*) | (?P<p><<=|>>=|\.\.\.|\.\.=|::|->|=>|==|!=|<=|>=|&&|\|\||\+=|-=|\*=|/=|%=|\^=|&=|\|=|<<|>>|\.\.|.)''', re.X)

def tokens(src):
    """(kind, text, offset) without comments and spaces."""
    i, n = 0, len(src)
    if src.startswith('#!') and not re.match(r'#!\s*\[', src): i = src.find('\n') % (n + 1)
    while i < n:
        m = TOK.match(src, i)
        k = m.lastgroup if m.lastgroup != 'h' else 'raw'
        if k == 'bc':
            d, i = 1, i + 2
            while d and i < n:
                a, b = src.find('/*', i), src.find('*/', i)
                if b < 0: i = n
                elif 0 <= a < b: d, i = d + 1, a + 2
                else: d, i = d - 1, b + 2
            continue
        if k not in ('ws', 'lc'): yield k, m.group(), i
        i = m.end()

def attributes(toks):
    """Pairs (index of `#`, index after `]`)."""
    i, n = 0, len(toks)
    while i < n:
        if toks[i][1] == '#':
            j = i + 1 + (i + 1 < n and toks[i + 1][1] == '!')
            if j < n and toks[j][1] == '[':
                d = 0
                while j < n:
                    d += (toks[j][1] in '([{') - (toks[j][1] in ')]}'); j += 1
                    if d == 0: break
                yield i, j
                i = j; continue
        i += 1

def flat(toks):
    ends = {}; starts = {}
    for a, b in attributes(toks): starts[a] = b; ends[b] = a
    out, i = [], 0
    while i < len(toks):
        if i in starts:
            b = starts[i]; a = i + 2 + (toks[i + 1][1] == '!')
            out += ['A{'] + [word(t) for t in toks[a:b - 1]] + ['}A']; i = b; continue
        out.append(word(toks[i])); i += 1
    return ' '.join(out)

def word(t):
    k, s, _ = t
    if k == 'str': return s if s in ('"rust-call"', '"C"') else '"s" RAWSTR' if '\\\n' in s else '"s"'
    if k in ('raw', 'cs'): return '"s" RAWSTR'
    if k == 'chr': return "'c'"
    if k == 'lt': return "'a"
    if k == 'flt': return '1.0'
    if k == 'id' and not s.isascii(): return 'UNI'
    return s

ITEM = {'fn': 'fn', 'struct': 'struct, enum, impl, trait', 'enum': 'struct, enum, impl, trait', 'impl': 'struct, enum, impl, trait', 'trait': 'struct, enum, impl, trait', 'const': 'const, static', 'static': 'const, static',
        'use': 'use, mod, extern, type, macro', 'mod': 'use, mod, extern, type, macro', 'type': 'use, mod, extern, type, macro', 'extern': 'use, mod, extern, type, macro', 'macro_rules': 'use, mod, extern, type, macro'}
def shapes(toks):
    """What needs more than a pattern: items in fns, ranges, loops, parameters with defaults, traits without dyn."""
    r = set(); w = [t[1] if t[0] not in ('str', 'raw', 'cs', 'chr') else '"s"' for t in toks]; n = len(w)
    if n > 20000: return r # generated: thousands of nested brackets
    skip = [False] * (n + 1)
    for a, b in attributes(toks):
        for i in range(a, b): skip[i] = True
    traits = {w[i + 1] for i in range(n - 1) if w[i] == 'trait' and toks[i + 1][0] == 'id'}
    stack, pend = [], None   # what each open bracket is: 'fn' body, 'mod' or 'impl' body, macro text, block, other
    prev = ''
    for i, x in enumerate(w):
        if skip[i]: continue
        nx = w[i + 1] if i + 1 < n else ''
        infn = False
        for s in reversed(stack):
            if s in ('fn', 'block'): infn = True; break
            if s in ('item', 'mod', 'macro'): break
        if 'macro' not in stack:
            if x in ITEM and prev in ('', ';', '{', '}', 'pub', 'unsafe', ')') and infn and (x != 'const' or nx not in ('{', '||', '|', 'move', 'async')) and (x != 'fn' or nx != '(') and not (x == 'impl' and prev == ')'): r.add('items in fns: ' + ITEM[x])
            if x == 'fn' and nx != '(': pend = 'fn'
            elif x in ('struct', 'enum', 'union', 'trait', 'impl') and prev in ('', ';', '{', '}', 'pub', 'unsafe', ')', ']', 'auto', 'const', 'default'): pend = 'item'
            elif x == 'mod' or x == 'extern' and w[i + 2:i + 3] == ['{']: pend = 'mod'
            elif x == ';' and pend and not (stack and stack[-1] in '(['): pend = None
            if x == 'type' and stack and stack[-1] == 'item' and w[i + 2:i + 3] == ['<']: r.add('generic associated types')
            if x in ('..', '..='):
                inpat = False
                if stack and stack[-1] == '[' and prev not in ('=', 'in') :
                    # a[1..] is slicing, [a, ..] a pattern
                    j = i
                    d = 0
                    while j >= 0:
                        d += (w[j] in ')]}') - (w[j] in '([{')
                        if d < 0: break
                        j -= 1
                    if j > 0 and (toks[j - 1][0] == 'id' and w[j - 1] not in ('in', 'return', 'let', 'mut', 'match', 'if', 'ref') or w[j - 1] in (')', ']')): r.add('slicing by ranges')
                    inpat = True
                if not inpat and prev in ('=', '(', 'return') and nx not in (')', ','): r.add('ranges as values')
                if not inpat and toks[i - 1][0] in ('num', 'id') and (nx in (';', ')') or w[i + 2:i + 3] == [';']): r.add('ranges as values')
            if x == 'for' and nx != '<' and infn:
                j, d = i + 1, 0
                while j < n and not (w[j] == 'in' and d == 0): d += (w[j] in '([{') - (w[j] in ')]}'); j += 1
                k, d, rng = j + 1, 0, False
                while k < n and not (w[k] == '{' and d == 0):
                    d += (w[k] in '([') - (w[k] in ')]'); rng |= d == 0 and w[k] in ('..', '..='); k += 1
                if not rng: r.add('for over iterators (IntoIterator)')
            if x in traits and prev in ('<', '&', 'mut', 'as', '->', '(', '*', 'const') and prev != '(' and nx in ('>', ')', ',', ';', '=', '{', '+', '<') and not (prev == 'as' and nx in ('>', '<')) and not (prev == '<' and nx in ('<', '{')) and not (stack and stack[-1] == 'usetree'):
                if prev in ('&', 'mut') or prev == '<' and w[i - 2] in ('Box', 'Rc', 'Arc') or prev == 'as' and nx != '>' and False: r.add('trait objects without dyn (2015)')
        if x in '([{':
            if pend and x == '{': stack.append(pend); pend = None
            elif prev == '!' or i > 1 and w[i - 2] == '!' and w[i - 3] == 'macro_rules': stack.append('macro' if x == '{' or w[i - 2] not in ('assert', 'assert_eq', 'println') else x)
            elif x == '{' and prev in ('=>', ')', '{', '}', ';', 'else', 'loop', 'unsafe', '=', '|', '||', 'move') : stack.append('block')
            elif x == '{': stack.append('block' if infn else 'other')
            else: stack.append(x)
        elif x in ')]}' and stack: stack.pop()
        prev = x
    # defaults of type parameters: `struct S<T = X>`, `trait T<A = Self>`
    s = ' '.join(w)
    if re.search(r'\b(struct|enum|trait|type|union) ' + W + r' < [^;{(>]*?' + W + r'( : [^,=;{>]*)? = ', s): r.add('defaults of type parameters')
    if re.search(r'\btrait [^;{]*\{[^}]*\btype ' + W + r'( : [^;=]*)? = ', s): r.add('associated type defaults')
    if any(m.group(1) not in ('fn', 'struct', 'enum', 'trait', 'type', 'union', 'macro') and m.group(2) not in ('impl', 'for') for m in re.finditer(r'(\S+) (' + W + r') < (?:' + W + ' = ' + W + ' , )?(?!const)' + W + r' : [^;{}<>()=]+>', s)): r.add('bounds on associated types (T: Tr<A: B>)')
    return r

KNOWN = {x[0] for x in F}
STD_OK = {'mem', 'ptr', 'marker', 'ops', 'fmt', 'cmp', 'clone', 'default', 'convert', 'iter', 'option', 'result', 'boxed', 'string', 'vec', 'rc', 'sync', 'cell', 'collections', 'hash', 'thread', 'process', 'env', 'fs', 'io', 'net', 'time', 'path', 'ffi', 'os', 'future', 'pin', 'task', 'error', 'alloc', 'num', 'panic', 'intrinsics', 'simd', 'arch', 'hint', 'any', 'borrow', 'prelude', 'println', 'assert', 'assert_eq', 'panic', 'macros'}
def needs(src):
    toks = list(tokens(src)); s = flat(toks); r = set()
    # Names of the library that the test defines itself mean its own.
    own = set(re.findall(r'\b(?:struct|enum|trait|type|union|fn|mod|macro_rules !) (' + W + ')', s)) - {'fmt', 'drop', 'eq', 'main'}
    mine = re.sub(r'\b(' + '|'.join(own) + r')\b', 'OWN', s) if own and len(own) < 500 else s
    for n, g, p, _ in F:
        if p and p.search(mine if g in ('lib', 'macro') or 'std::ops' in n or n[:5] in ('Index', 'Deref', 'Parti') else s): r.add(n)
    r |= shapes(toks)
    if any(m.group(1) not in STD_OK for m in re.finditer(r'\b(?:std|core|alloc) :: (\w+)', s)): r.add('other paths into std')
    if not re.search(r'\bmain\b', s): r.add('crates without main (libraries)')
    if re.match(r'#![^\[]*\n|#!\s+\S|\ufeff', src): r.add('shebang line')
    if re.search(r'\btrait [^;{]*\{[^}]*\bfn ' + W + r' (< [^>]*> )?\( ([^()]*, )?(& )?(mut )?(' + "'a )?" + W + r'(?! :)( :: ' + W + r')* (,|\))(?<!self ,)(?<!self \))', s): r.add('parameters without names (2015)')
    if 'drop' in r and not re.search(r'(?<!fn )(?<!\. )(?<!:: )\bdrop \(|mem :: drop', s): r.discard('drop')
    return r
