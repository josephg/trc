# x86-64 ELF: frames as ours, without rbp: pushes, then room; the CFA counted from rsp. As in demo.s otherwise.
.macro FN name, lsda
.globl \name
.type \name, @function
\name:
.cfi_startproc
.ifnb \lsda
.cfi_personality 0x1b, pers
.cfi_lsda 0x1b, \lsda
.endif
.endm
.macro END name
.cfi_endproc
.size \name, .-\name
.endm
.macro SAVE room
 push %rbx
.cfi_def_cfa_offset 16
.cfi_offset %rbx, -16
 sub $\room, %rsp
.cfi_def_cfa_offset 16+\room
.endm
.text
FN outer, lo
 SAVE 48
 movl $1, 8(%rsp)
 movl $2, 16(%rsp)
 movb $1, 24(%rsp)
 mov $222, %ebx
 call mid
Louter_r:
 ud2
END outer
FN mid, lm
 SAVE 64
 movl $3, 40(%rsp)
 lea 40(%rsp), %rbx
 movl $0, 28(%rsp)
 call leafcheck
Lmid_r:
 ud2
END mid
# A leaf that keeps rsp where it was: the stub of its check aligns it.
FN leafcheck
 xor %eax, %eax
 test %eax, %eax
 je 1f
 ret
1: push %rax
.cfi_def_cfa_offset 16
 call leafpanic
 ud2
END leafcheck
FN cabi, lx
 push %rax
.cfi_def_cfa_offset 16
 call outer
 ud2
END cabi
FN rt_drop, ld
 push %rax
.cfi_def_cfa_offset 16
 mov %rdi, %rax
 mov %rsi, %rdi
 call *%rax
 pop %rax
.cfi_def_cfa_offset 8
 ret
END rt_drop
FN rt_try, lt
 SAVE 0
 mov %rdx, %rbx
 mov %rdi, %rax
 mov %rsi, %rdi
 call *%rax
 xor %eax, %eax
2: pop %rbx
.cfi_remember_state
.cfi_def_cfa_offset 8
 ret
.cfi_restore_state
Lrt_try_pad:
 mov %rax, (%rbx)
 mov $1, %eax
 jmp 2b
END rt_try
.section .rodata
.p2align 2
.globl offs
offs: .long Louter_r-outer, Lmid_r-mid, Lrt_try_pad-rt_try
.section .note.GNU-stack,"",@progbits
