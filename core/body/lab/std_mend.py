#!/usr/bin/env python3
"""Mends what `-Zunpretty=expanded` loses in core, alloc and std, so that rustc can read its own output again."""
import re, sys
path = sys.argv[1]
text = open(path).read()
text = text.replace("#[default]", "")
if "/core@" in path:
    text = re.sub(r"k#offset_of\((?!\$)", "crate::mem::offset_of!(", text)
    # What macros of core reach by the names of the place where they are written.
    text = re.sub(r"(?<![\w:])asm!\(", "crate::arch::asm!(", text)
    text = re.sub(r"(?<![\w:])const_eval_select\(\(", "crate::intrinsics::const_eval_select((", text)
else:
    text = text.replace("k#offset_of(", "::core::mem::offset_of!(")
# A type with a range of values prints as rustc keeps it, which is no Rust.
end = r"(?:'[^']*'|[\w:-]+)"
one = rf"(?:!null|(?:const )?{end}?\.\.(?:=?(?:const )?{end})?)"
text = re.sub(rf"((?:\*(?:const|mut) )?\b\w+) is (\(?{one}(?: \| {one})*\)?)(?=\s*[>),;]|\s+for\b|\s*{{|\s+where\b)",
              lambda m: f"crate::pattern_type!({m[1]} is {m[2].replace('const ', '')})", text)
# `macro`s see what is private beside them, their expanded text does not.
for module, name in [("weak_linkage", "ExternWeak"), ("dlsym", "DlsymWeak")]:
    text = text.replace(f"\n                mod {module} {{", f"\n                pub(crate) mod {module} {{")
    text = re.sub(rf"(?<![\w:$] )(?<![\w:]){name}(<unsafe|::new\()", rf"crate::sys::pal::weak::{module}::{name}\1", text)
open(path, "w").write(text)
