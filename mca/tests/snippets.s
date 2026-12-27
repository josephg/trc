# Loops to compare with llvm-mca and with measurements: see tools/compare.py and tools/measure.py. Without a jump back, for
# which the tools add `dec %r15` and `jne`; so r15 is not used here. Jumps within a loop are not taken. Each integer register points at memory of its own.
# Those whose number in the file divides by 3 are held back: tools/measure.py counts them apart, and nothing was fitted to them.

## halves
movups %xmm0, (%rsp)
movups %xmm0, 16(%rsp)
vmovups (%rsp), %ymm1
vpcmpeqb %ymm1, %ymm2, %ymm0
## whole
vinserti128 $1, %xmm0, %ymm0, %ymm0
vmovups %ymm0, (%rsp)
vmovups (%rsp), %ymm1
vpcmpeqb %ymm1, %ymm2, %ymm0
## mixed
vpaddb (%rsi), %ymm2, %ymm3
movups (%rsi), %xmm0
movups 16(%rsi), %xmm1
psrldq $13, %xmm0
pslldq $3, %xmm1
por %xmm1, %xmm0
movaps %xmm0, %xmm6
## vex
vpaddb (%rsi), %ymm2, %ymm3
vmovups (%rsi), %xmm0
vmovups 16(%rsi), %xmm1
vpsrldq $13, %xmm0, %xmm0
vpslldq $3, %xmm1, %xmm1
vpor %xmm1, %xmm0, %xmm0
vmovaps %xmm0, %xmm6
## mixed-own-dirty
vpcmpeqb %ymm0, %ymm0, %ymm0
movups (%rsi), %xmm0
pslldq $3, %xmm0
por %xmm0, %xmm1
## mixed-cleaned
vpaddb (%rsi), %ymm2, %ymm3
vzeroupper
movups (%rsi), %xmm0
psrldq $13, %xmm0
por %xmm1, %xmm0
movaps %xmm0, %xmm6
## mixed-independent
vpaddb (%rsi), %ymm2, %ymm3
movups (%rsi), %xmm0
movups 16(%rsi), %xmm1
paddb %xmm0, %xmm1
movups %xmm1, (%rdi)
## chain-add
add %rax, %rbx
add %rbx, %rax
## chain-imul
imul %rax, %rax
## chain-lea3
lea 8(%rax,%rbx,4), %rax
## chain-lea2
lea (%rax,%rbx), %rax
## chain-shift-cl
shl %cl, %rax
shr %cl, %rax
## chain-shlx
shlx %rcx, %rax, %rax
shrx %rcx, %rax, %rax
## chain-rol
rol $7, %rax
xor %rbx, %rax
## chain-popcnt
popcnt %rax, %rax
or %rbx, %rax
## chain-tzcnt
tzcnt %rax, %rax
or %rbx, %rax
## chain-lzcnt
lzcnt %rax, %rax
or %rbx, %rax
## chain-bsf
or %rbx, %rax
bsf %rax, %rax
## chain-adc
adc %rbx, %rax
adc %rdx, %rsi
## chain-sbb
sbb %rax, %rax
add %rax, %rbx
## chain-cmov
cmp %rax, %rbx
cmovb %rdx, %rax
## chain-cmova
cmp %rax, %rbx
cmova %rdx, %rax
## chain-setcc
cmp %rax, %rbx
sete %al
## chain-setcc-movzx
cmp %rax, %rbx
sete %cl
movzbl %cl, %eax
## chain-bswap
bswap %rax
add %rbx, %rax
## chain-bswap32
bswap %eax
add %ebx, %eax
## chain-mul-wide
mul %rbx
xor %rdx, %rax
## chain-mulx
mulx %rax, %rax, %rcx
xor %rcx, %rax
## chain-crc32
crc32q %rbx, %rax
## chain-div32
mov $1000003, %eax
xor %edx, %edx
div %ebx
## chain-div64
mov $1000003, %eax
xor %edx, %edx
mov $97, %ebx
div %rbx
## chain-pdep
pdep %rbx, %rax, %rax
or %rcx, %rax
## chain-bextr
bextr %rbx, %rax, %rax
or %rcx, %rax
## chain-andn
andn %rbx, %rax, %rax
blsr %rax, %rax
## movs-between
mov %rax, %rcx
mov %rcx, %rdx
mov %rdx, %rax
add $1, %rax
## movs-between-32
mov %eax, %ecx
mov %ecx, %edx
mov %edx, %eax
add $1, %eax
## movs-vector
vmovaps %ymm0, %ymm1
vmovaps %ymm1, %ymm2
vmovaps %ymm2, %ymm0
vpaddb %ymm3, %ymm0, %ymm0
## movs-sse
movaps %xmm0, %xmm1
movaps %xmm1, %xmm2
movaps %xmm2, %xmm0
paddb %xmm3, %xmm0
## movzx-chain
movzbl %al, %ecx
movzbl %cl, %eax
## movzx-self
movzbl %al, %eax
add $1, %eax
## zero-idiom
xor %eax, %eax
add %rbx, %rax
imul %rax, %rcx
## zero-idiom-vector
vpxor %xmm0, %xmm0, %xmm0
vpaddb %ymm0, %ymm1, %ymm1
## ones-idiom
vpcmpeqb %ymm0, %ymm0, %ymm0
vpaddb %ymm0, %ymm1, %ymm1
## partial-byte
mov (%rsi), %al
add $1, %rax
## partial-word
mov (%rsi), %ax
add $1, %rax
## partial-high
mov %ah, %bl
add %ebx, %eax
## wide-alu
add $1, %rax
add $1, %rbx
add $1, %rcx
add $1, %rdx
add $1, %rsi
add $1, %rdi
add $1, %r8
add $1, %r9
## wide-alu-logic
xor %r8, %rax
and %r8, %rbx
or %r8, %rcx
xor %r8, %rdx
and %r8, %rsi
or %r8, %rdi
lea 1(%r9), %r10
lea 1(%r11), %r12
## wide-nops
nop
nop
nop
nop
nop
nop
nop
nop
nop
nop
## wide-shifts
shl $1, %rax
shl $1, %rbx
shl $1, %rcx
shl $1, %rdx
shl $1, %rsi
shl $1, %rdi
## wide-imul
imul %r8, %rax
imul %r8, %rbx
imul %r8, %rcx
## wide-vector-logic
vpxor %ymm8, %ymm0, %ymm0
vpxor %ymm8, %ymm1, %ymm1
vpxor %ymm8, %ymm2, %ymm2
vpxor %ymm8, %ymm3, %ymm3
vpxor %ymm8, %ymm4, %ymm4
vpxor %ymm8, %ymm5, %ymm5
## wide-vector-shuffle
vpshufb %ymm8, %ymm0, %ymm0
vpshufb %ymm8, %ymm1, %ymm1
vpshufb %ymm8, %ymm2, %ymm2
vpshufb %ymm8, %ymm3, %ymm3
## wide-fp
vaddps %ymm8, %ymm0, %ymm0
vmulps %ymm8, %ymm1, %ymm1
vaddps %ymm8, %ymm2, %ymm2
vmulps %ymm8, %ymm3, %ymm3
vfmadd231ps %ymm8, %ymm9, %ymm4
vfmadd231ps %ymm8, %ymm9, %ymm5
## load-chase
mov (%rax), %rax
## load-chase-offset
mov 64(%rax), %rax
## load-chase-complex
xor %ecx, %ecx
mov 8(%rax,%rcx,8), %rax
## load-chase-index
xor %ecx, %ecx
mov (%rax,%rcx), %rax
## load-wide
mov (%rsi), %rax
mov 8(%rsi), %rbx
mov 16(%rsi), %rcx
mov 24(%rsi), %rdx
mov 32(%rsi), %r8
mov 40(%rsi), %r9
## load-vector-wide
vmovups (%rsi), %ymm0
vmovups 32(%rsi), %ymm1
vmovups 64(%rsi), %ymm2
vmovups 96(%rsi), %ymm3
## load-op
add (%rsi), %rax
add 8(%rsi), %rax
add 16(%rsi), %rax
## load-op-vector
vpaddd (%rsi), %ymm0, %ymm0
vpaddd 32(%rsi), %ymm0, %ymm0
## load-op-chain
vpaddd (%rsi), %ymm0, %ymm0
vpshufb %ymm1, %ymm0, %ymm0
## store-wide
mov %rax, (%rdi)
mov %rax, 8(%rdi)
mov %rax, 16(%rdi)
mov %rax, 24(%rdi)
## store-vector
vmovups %ymm0, (%rdi)
vmovups %ymm0, 32(%rdi)
## store-mixed
mov %rax, (%rdi)
vmovups %ymm0, 32(%rdi)
mov %rax, 8(%rdi)
## forward-int
mov %rax, 8(%rsi)
mov 8(%rsi), %rax
add $1, %rax
## forward-int32
mov %eax, 8(%rsi)
mov 8(%rsi), %eax
add $1, %eax
## forward-int-stack
mov %rax, 24(%rsp)
imul %rbx, %rcx
mov 24(%rsp), %rax
add %rcx, %rax
## forward-int-narrow
mov %rax, 8(%rsi)
mov 8(%rsi), %eax
add $1, %rax
## forward-int-inner
mov %rax, 8(%rsi)
mov 12(%rsi), %eax
add $1, %rax
## forward-byte
mov %al, 8(%rsi)
movzbl 8(%rsi), %eax
add $1, %eax
## forward-other-base
lea 8(%rsi), %rdi
mov %rax, (%rdi)
mov 8(%rsi), %rax
add $1, %rax
## forward-index
xor %ecx, %ecx
mov %rax, 8(%rsi,%rcx,8)
mov 8(%rsi,%rcx,8), %rax
add $1, %rax
## forward-xmm
vmovups %xmm0, (%rsi)
vmovups (%rsi), %xmm0
vpaddb %xmm1, %xmm0, %xmm0
## forward-ymm
vmovups %ymm0, (%rsi)
vmovups (%rsi), %ymm0
vpaddb %ymm1, %ymm0, %ymm0
## forward-ymm-low
vmovups %ymm0, (%rsi)
vmovups (%rsi), %xmm0
vpaddb %ymm1, %ymm0, %ymm0
## forward-ymm-high
vmovups %ymm0, (%rsi)
vmovups 16(%rsi), %xmm0
vpaddb %ymm1, %ymm0, %ymm0
## forward-ymm-to-int
vmovups %ymm0, (%rsi)
mov 8(%rsi), %rax
vmovq %rax, %xmm0
## forward-int-to-vector
mov %rax, (%rsi)
vmovq (%rsi), %xmm0
vmovq %xmm0, %rax
## blocked-ints
mov %eax, (%rsi)
mov %eax, 4(%rsi)
mov (%rsi), %rax
add $1, %rax
## blocked-bytes
mov %al, (%rsi)
movb $0, 1(%rsi)
movzwl (%rsi), %eax
add $1, %eax
## blocked-partly
mov %eax, (%rsi)
mov (%rsi), %rax
add $1, %rax
## blocked-ints-to-xmm
mov %rax, (%rsi)
mov %rax, 8(%rsi)
vmovups (%rsi), %xmm0
vmovq %xmm0, %rax
## rmw-chain
addq $1, 8(%rsi)
## rmw-chain-two
addq $1, 8(%rsi)
addq $1, 8(%rsi)
## rmw-separate
addq $1, 8(%rsi)
addq $1, 16(%rsi)
addq $1, 24(%rsi)
## rmw-vector-histogram
movzbl (%rsi), %eax
addl $1, (%rdi,%rax,4)
movzbl 1(%rsi), %eax
addl $1, (%rdi,%rax,4)
## push-pop
push %rax
pop %rax
add $1, %rax
## push-pop-frame
push %rbx
push %rbp
mov %rsp, %rbp
sub $32, %rsp
mov %rax, -8(%rbp)
mov -8(%rbp), %rax
add $32, %rsp
pop %rbp
pop %rbx
## gpr-to-vector
vmovd %eax, %xmm0
vmovd %xmm0, %eax
## movemask
vpmovmskb %ymm0, %eax
vmovd %eax, %xmm0
## broadcast
vpbroadcastb %xmm0, %ymm0
vpaddb %ymm1, %ymm0, %ymm0
## vextract
vextracti128 $1, %ymm0, %xmm1
vpaddb %ymm1, %ymm0, %ymm0
## vperm
vpermq $78, %ymm0, %ymm0
vpermd %ymm0, %ymm1, %ymm0
## vptest
vptest %ymm0, %ymm0
sete %al
movzbl %al, %eax
vmovd %eax, %xmm0
## fp-add-chain
vaddsd %xmm1, %xmm0, %xmm0
## fp-mul-chain
vmulsd %xmm1, %xmm0, %xmm0
## fp-fma-chain
vfmadd213sd %xmm2, %xmm1, %xmm0
## fp-div
vdivsd %xmm1, %xmm0, %xmm0
vaddsd %xmm2, %xmm0, %xmm0
## fp-sqrt
vsqrtsd %xmm0, %xmm0, %xmm0
vaddsd %xmm2, %xmm0, %xmm0
## fp-sse-add-mul
movaps %xmm0, %xmm3
mulsd %xmm1, %xmm3
addsd %xmm2, %xmm3
movaps %xmm3, %xmm0
## fp-cvt
vcvtsi2sd %rax, %xmm0, %xmm0
vcvttsd2si %xmm0, %rax
## fp-cmp-branchless
vucomisd %xmm1, %xmm0
seta %al
movzbl %al, %eax
add %rax, %rbx
## vector-imul
vpmulld %ymm1, %ymm0, %ymm0
## vector-imul-madd
vpmaddwd %ymm1, %ymm0, %ymm0
vpmaddubsw %ymm1, %ymm2, %ymm2
## vector-shift-variable
vpsllvd %ymm1, %ymm0, %ymm0
vpsrlvq %ymm1, %ymm0, %ymm0
## vector-sad
vpsadbw %ymm1, %ymm0, %ymm0
## vector-blend
vpblendvb %ymm2, %ymm1, %ymm0, %ymm0
vpminub %ymm1, %ymm0, %ymm0
## vector-hadd
vphaddd %ymm1, %ymm0, %ymm0
## fuse-cmp-jne
cmp %rax, %rbx
je .+2
test %rcx, %rcx
je .+2
add $1, %rdx
## fuse-cmp-memory
cmp %rax, (%rsi)
je .+2
cmpb $7, 8(%rsi)
je .+2
## memchr
vmovdqu (%rsi), %ymm1
vpcmpeqb %ymm0, %ymm1, %ymm1
vpmovmskb %ymm1, %eax
add $32, %rsi
test %eax, %eax
## memchr-four
vpcmpeqb (%rsi), %ymm0, %ymm1
vpcmpeqb 32(%rsi), %ymm0, %ymm2
vpcmpeqb 64(%rsi), %ymm0, %ymm3
vpcmpeqb 96(%rsi), %ymm0, %ymm4
vpor %ymm1, %ymm2, %ymm5
vpor %ymm3, %ymm4, %ymm6
vpor %ymm5, %ymm6, %ymm5
vpmovmskb %ymm5, %eax
add $128, %rsi
test %eax, %eax
## memcpy-32
vmovups (%rsi,%rcx), %ymm0
vmovups %ymm0, (%rdi,%rcx)
add $32, %rcx
## memcpy-8
mov (%rsi,%rcx,8), %rax
mov %rax, (%rdi,%rcx,8)
add $1, %rcx
## memcpy-bytes
movzbl (%rsi), %eax
mov %al, (%rdi)
add $1, %rsi
add $1, %rdi
## sum-bytes
movzbl (%rsi), %eax
add %rax, %rbx
add $1, %rsi
## sum-ints-vector
vpaddd (%rsi), %ymm0, %ymm0
vpaddd 32(%rsi), %ymm1, %ymm1
add $64, %rsi
## dot-product
vmovups (%rsi), %ymm1
vfmadd231ps (%rdi), %ymm1, %ymm0
add $32, %rsi
add $32, %rdi
## saxpy
vmovups (%rsi), %ymm1
vfmadd213ps (%rdi), %ymm2, %ymm1
vmovups %ymm1, (%rdi)
add $32, %rsi
add $32, %rdi
## fnv
movzbl (%rsi), %eax
xor %rax, %rbx
imul %r8, %rbx
add $1, %rsi
## djb
movzbl (%rsi), %eax
mov %ebx, %ecx
shl $5, %ecx
add %ecx, %ebx
add %eax, %ebx
add $1, %rsi
## xorshift
mov %rax, %rcx
shl $13, %rcx
xor %rcx, %rax
mov %rax, %rcx
shr $7, %rcx
xor %rcx, %rax
mov %rax, %rcx
shl $17, %rcx
xor %rcx, %rax
add %rax, %rbx
## siphash-round
add %rbx, %rax
rol $13, %rbx
xor %rax, %rbx
rol $32, %rax
add %rdx, %rcx
rol $16, %rdx
xor %rcx, %rdx
add %rdx, %rax
rol $21, %rdx
xor %rax, %rdx
add %rbx, %rcx
rol $17, %rbx
xor %rcx, %rbx
rol $32, %rcx
## chacha-quarter
vpaddd %xmm1, %xmm0, %xmm0
vpxor %xmm0, %xmm3, %xmm3
vpshufb %xmm4, %xmm3, %xmm3
vpaddd %xmm3, %xmm2, %xmm2
vpxor %xmm2, %xmm1, %xmm1
vpslld $12, %xmm1, %xmm5
vpsrld $20, %xmm1, %xmm1
vpor %xmm5, %xmm1, %xmm1
## parse-digits
movzbl (%rsi), %ecx
sub $48, %ecx
cmp $9, %ecx
lea (%rax,%rax,4), %rax
lea (%rcx,%rax,2), %rax
add $1, %rsi
## utf8-class
vmovdqu (%rsi), %ymm0
vpsrlw $4, %ymm0, %ymm1
vpand %ymm8, %ymm1, %ymm1
vpand %ymm8, %ymm0, %ymm0
vpshufb %ymm1, %ymm9, %ymm1
vpshufb %ymm0, %ymm10, %ymm0
vpand %ymm1, %ymm0, %ymm0
vptest %ymm0, %ymm0
add $32, %rsi
## binary-search
mov %rcx, %rdx
shr $1, %rdx
lea (%rsi,%rdx,8), %rdi
cmp %rax, (%rdi)
cmovb %rdi, %rsi
sub %rdx, %rcx
## bounds-check-sum
cmp %rcx, %rdx
jb .+2
mov (%rsi,%rdx,8), %rax
add %rax, %rbx
add $1, %rdx
## spilled-loop
mov 40(%rsp), %rax
add (%rsi), %rax
mov %rax, 40(%rsp)
mov 48(%rsp), %rdx
add $8, %rdx
mov %rdx, 48(%rsp)
add $8, %rsi
## struct-copy
vmovups (%rsi), %xmm0
vmovups %xmm0, 32(%rsp)
mov 16(%rsi), %rax
mov %rax, 48(%rsp)
vmovups 32(%rsp), %xmm1
vmovups %xmm1, (%rdi)
mov 48(%rsp), %rcx
mov %rcx, 16(%rdi)
## struct-by-halves
mov %rax, 32(%rsp)
mov %rbx, 40(%rsp)
vmovups 32(%rsp), %xmm0
vmovups %xmm0, (%rdi)
mov (%rdi), %rax
mov 8(%rdi), %rbx
## matrix-row
vbroadcastsd (%rsi), %ymm0
vmulpd (%rdi), %ymm0, %ymm1
vbroadcastsd 8(%rsi), %ymm0
vfmadd231pd 32(%rdi), %ymm0, %ymm1
vbroadcastsd 16(%rsi), %ymm0
vfmadd231pd 64(%rdi), %ymm0, %ymm1
vmovupd %ymm1, (%rdx)
## nbody-part
vmovsd (%rsi), %xmm0
vsubsd (%rdi), %xmm0, %xmm0
vmulsd %xmm0, %xmm0, %xmm1
vaddsd %xmm1, %xmm2, %xmm3
vsqrtsd %xmm3, %xmm3, %xmm4
vdivsd %xmm4, %xmm5, %xmm6
vmovsd %xmm6, (%rdx)
## mandel
vmulsd %xmm0, %xmm0, %xmm2
vmulsd %xmm1, %xmm1, %xmm3
vaddsd %xmm0, %xmm0, %xmm4
vmulsd %xmm1, %xmm4, %xmm1
vsubsd %xmm3, %xmm2, %xmm0
vaddsd %xmm5, %xmm0, %xmm0
vaddsd %xmm6, %xmm1, %xmm1
## hash-lookup
mov %rax, %rcx
imul %r8, %rcx
shr $57, %rcx
vmovd %ecx, %xmm0
vpbroadcastb %xmm0, %xmm0
vpcmpeqb (%rsi), %xmm0, %xmm1
vpmovmskb %xmm1, %edx
tzcnt %edx, %edx
add %rdx, %rax
## base64-part
vpshufb %ymm1, %ymm0, %ymm2
vpand %ymm3, %ymm2, %ymm4
vpmulhuw %ymm5, %ymm4, %ymm4
vpand %ymm6, %ymm2, %ymm2
vpmullw %ymm7, %ymm2, %ymm2
vpor %ymm2, %ymm4, %ymm0
## carry-chain
mov (%rsi), %rax
adc %rax, (%rdi)
mov 8(%rsi), %rax
adc %rax, 8(%rdi)
## gcd-step
mov %rax, %rcx
sub %rbx, %rcx
mov %rbx, %rdx
sub %rax, %rdx
cmovb %rcx, %rdx
cmovb %rbx, %rax
mov %rdx, %rbx
## store-xmm-side-by-side
movups %xmm0, (%rdi)
movups %xmm0, 16(%rdi)
movups %xmm1, 32(%rdi)
movups %xmm1, 48(%rdi)
## store-xmm-apart
movups %xmm0, (%rdi)
movups %xmm0, 64(%rdi)
movups %xmm1, 128(%rdi)
## store-int-apart
mov %rax, (%rdi)
mov %rax, 64(%rdi)
mov %rax, 128(%rdi)
## store-int-same-line
mov %rax, (%rdi)
mov %rax, 40(%rdi)
mov %rax, 16(%rdi)
mov %rax, 56(%rdi)
## copy-xmm-two
movups (%rsi), %xmm0
movups 16(%rsi), %xmm1
movups %xmm0, (%rdi)
movups %xmm1, 16(%rdi)
## copy-ymm-two
vmovups (%rsi), %ymm0
vmovups 32(%rsi), %ymm1
vmovups %ymm0, (%rdi)
vmovups %ymm1, 32(%rdi)
## movemask-test
vpmovmskb %ymm0, %eax
test %eax, %eax
## movemask-xmm-two
pmovmskb %xmm0, %eax
pmovmskb %xmm1, %ebx
xor $-1, %eax
## find-byte-16
movdqu (%rsi), %xmm1
pcmpeqb %xmm0, %xmm1
pmovmskb %xmm1, %eax
add $16, %rsi
test %eax, %eax
## load-add-store
mov (%rsi), %rax
add $1, %rax
mov %rax, (%rsi)
## load-add-store-moving
mov (%rsi), %rax
add $1, %rax
mov %rax, (%rsi)
add $8, %rsi
## load-backwards
mov (%rsi), %rax
add %rax, %rbx
sub $8, %rsi
## reversed-copy
mov (%rsi), %eax
mov %eax, (%rdi)
add $4, %rdi
sub $4, %rsi
## spilled-pointer
mov 8(%rsp), %rax
movsd (%rax), %xmm0
addsd %xmm1, %xmm0
movsd %xmm0, (%rax)
## spilled-through-other
mov %rax, 8(%rsp)
mov 8(%rsp), %rcx
mov %rcx, 16(%rsp)
mov 16(%rsp), %rax
add $1, %rax
## blocked-once
mov %eax, (%rsi)
mov %eax, 4(%rsi)
mov (%rsi), %rcx
## blocked-by-old
mov %eax, (%rsi)
add $3, %rbx
imul %rbx, %rdx
imul %rdx, %rdx
mov (%rsi), %rcx
## blocked-vector-then-forward
movups %xmm0, (%rsp)
movups %xmm0, 16(%rsp)
vmovups (%rsp), %ymm1
vmovups %ymm1, 64(%rsp)
vmovups 64(%rsp), %ymm2
vpaddb %ymm2, %ymm1, %ymm3
## nops-with-adds
nop
add $1, %rax
nop
add $1, %rbx
nop
add $1, %rcx
nop
add $1, %rdx
## fuse-add-jump
add $1, %rax
jb .+2
sub $1, %rbx
jo .+2
and %rcx, %rdx
js .+2
## unfused-test
test %rcx, %rcx
lea 1(%rax), %rax
je .+2
## inc-dec-carry
add %rcx, %rax
inc %rbx
adc $0, %rdx
## matmul-inner
movsd (%rsi,%rcx,8), %xmm1
mulsd %xmm0, %xmm1
addsd (%rdi,%rcx,8), %xmm1
movsd %xmm1, (%rdi,%rcx,8)
add $1, %rcx
## insertion-shift
mov -8(%rdi,%rcx,8), %rax
mov %rax, (%rdi,%rcx,8)
sub $1, %rcx
cmp %rdx, %rax
## swap-bytes-16
movdqu (%rsi), %xmm0
pshufb %xmm7, %xmm0
movdqu %xmm0, (%rsi)
add $16, %rsi
## imul-memory
imul (%rsi), %rax
add $8, %rsi
## mul-32
mov (%rsi), %eax
mul %ebx
add %rdx, %rcx
add $4, %rsi
## cmov-memory
cmp %rax, %rbx
cmovb (%rsi), %rcx
add $8, %rsi
## sliding-window
mov 48(%rsp,%rcx,4), %eax
rol $15, %eax
xor %ebx, %eax
mov %eax, 56(%rsp,%rcx,4)
add $1, %rcx
## sliding-window-pointer
mov (%rsi), %eax
rol $15, %eax
mov %eax, 4(%rsi)
add $4, %rsi
## forward-two-stores-back
mov (%rsi), %rax
add $1, %rax
mov %rbx, 8(%rsi)
mov %rbx, 16(%rsi)
mov %rbx, 24(%rsi)
mov %rax, (%rsi)
## movsxd-loads
movslq (%rsi), %rax
movslq 4(%rsi), %rbx
movslq 8(%rsi), %rcx
movslq 12(%rsi), %rdx
## movsxd-imul
movslq (%rsi,%rcx,4), %rax
movslq (%rdi,%rcx,4), %rbx
imul %rax, %rbx
add %rbx, %rdx
inc %rcx
## comisd-sbb
ucomisd (%rsi), %xmm0
sbb $-1, %rdi
