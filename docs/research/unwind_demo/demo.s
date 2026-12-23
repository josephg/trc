.text
.macro FN name, lsda
.globl _\name
.p2align 2
_\name:
.endm
.macro END name, enc, lsda
Le_\name:
.section __LD,__compact_unwind,regular,debug
.quad _\name
.long Le_\name-_\name, \enc
.quad _pers, \lsda
.text
.endm
// frame shape for compact unwind: callee-saved pairs right below x29, x30; same number of instructions as ours
FN outer, _lo
 stp x20, x19, [sp, #-32]!
 stp x29, x30, [sp, #16]
 add x29, sp, #16
 sub sp, sp, #48
 mov w8, #1
 str w8, [sp, #8]
 mov w8, #2
 str w8, [sp, #16]
 strb w8, [sp, #24]
 mov x19, #111
 mov x20, #222
 bl _mid
Louter_r:
 brk #1
END outer, 0x44000001, _lo
FN mid, _lm
 stp x20, x19, [sp, #-32]!
 stp x29, x30, [sp, #16]
 add x29, sp, #16
 sub sp, sp, #64
 mov w8, #3
 str w8, [sp, #40]
 add x20, sp, #40
 str wzr, [sp, #28]
 bl _leafcheck
Lmid_r:
 brk #1
END mid, 0x44000001, _lm
// a leaf without a frame: the stub of its check makes one
.globl _leafcheck
.p2align 2
_leafcheck:
 cbz xzr, 1f
 ret
1: stp x29, x30, [sp, #-16]!
 mov x29, sp
 bl _leafpanic
Le_leafcheck:
.section __LD,__compact_unwind,regular,debug
.quad _leafcheck
.long Le_leafcheck-_leafcheck, 0x04000000
.quad 0, 0
.text
FN cabi, _lx
 stp x29, x30, [sp, #-16]!
 mov x29, sp
 bl _outer
 brk #1
END cabi, 0x44000000, _lx
FN rt_drop, _ld
 stp x29, x30, [sp, #-16]!
 mov x29, sp
 mov x8, x0
 mov x0, x1
 blr x8
 ldp x29, x30, [sp], #16
 ret
END rt_drop, 0x44000000, _ld
FN rt_try, _lt
 stp x20, x19, [sp, #-32]!
 stp x29, x30, [sp, #16]
 add x29, sp, #16
 mov x19, x2
 mov x8, x0
 mov x0, x1
 blr x8
 mov w0, #0
 b 2f
Lrt_try_pad:
 str x0, [x19]
 mov w0, #1
2: ldp x29, x30, [sp, #16]
 ldp x20, x19, [sp], #32
 ret
END rt_try, 0x44000001, _lt
.section __TEXT,__const
.p2align 2
.globl _offs
_offs: .long Louter_r-_outer, Lmid_r-_mid, Lrt_try_pad-_rt_try
