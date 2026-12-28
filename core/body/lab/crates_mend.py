#!/usr/bin/env python3
"""Mends what `-Zunpretty=expanded` loses: names that macros keep apart by hygiene, a path to `alloc`, one keyword."""
import re, sys
p = sys.argv[1]; t = open(p).read()
t = t.replace("#[default]", "").replace("k#offset_of(", "::core::mem::offset_of!(")
# paths to `alloc` that macros write need its name
if "::alloc::" in t and "\nextern crate alloc" not in t:
    at = t.find("\nextern crate") + 1; t = t[:at] + "extern crate alloc;\n" + t[at:]
# itertools: the index `i` beside the element `i`
t = re.sub(r"let mut i = 0;(\s+let mut s = buf\.as_mut\(\);)", r"let mut at_ = 0;\1", t)
t = re.sub(r"if i < s\.len\(\) \{ s\[i\] = (\w+); i \+= 1; \}", r"if at_ < s.len() { s[at_] = \1; at_ += 1; }", t)
# time: a fn beside a variable of the same name
t = re.sub(r"if !\(ordinal <= days_in_year\(", "if !(ordinal <= crate::util::days_in_year(", t)
open(p, "w").write(t)
