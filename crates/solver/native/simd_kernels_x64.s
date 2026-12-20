/*
 * OpenMBS Native x86-64 SIMD Micro-Kernels (SSE2, Dual-ABI: Win64 & SysV AMD64)
 * Compiled via clang -x assembler-with-cpp for zero-dependency COFF/ELF linking.
 *
 * Exports:
 *   void openmbs_axpy_f64_x64(double* y, const double* x, double alpha, size_t n);
 *   double openmbs_dot_f64_x64(const double* a, const double* b, size_t n);
 */

.text
.p2align 4

/* ============================================================================
 * void openmbs_axpy_f64_x64(double* y, const double* x, double alpha, size_t n)
 *   Win64 ABI: rcx = y, rdx = x, xmm2 = alpha, r9 = n
 *   SysV  ABI: rdi = y, rsi = x, xmm0 = alpha, rdx = n
 * ============================================================================ */
#ifdef _WIN32
.globl openmbs_axpy_f64_x64
.def openmbs_axpy_f64_x64; .scl 2; .type 32; .endef
openmbs_axpy_f64_x64:
    testq   %r9, %r9
    jz      .Laxpy_done
    movddup %xmm2, %xmm2        /* xmm2 = [alpha, alpha] */
    cmpq    $4, %r9
    jb      .Laxpy_tail_check

.p2align 4
.Laxpy_vec4:
    movupd  (%rcx), %xmm0
    movupd  16(%rcx), %xmm1
    movupd  (%rdx), %xmm3
    movupd  16(%rdx), %xmm4
    mulpd   %xmm2, %xmm3
    mulpd   %xmm2, %xmm4
    addpd   %xmm3, %xmm0
    addpd   %xmm4, %xmm1
    movupd  %xmm0, (%rcx)
    movupd  %xmm1, 16(%rcx)
    addq    $32, %rcx
    addq    $32, %rdx
    subq    $4, %r9
    cmpq    $4, %r9
    jae     .Laxpy_vec4

.Laxpy_tail_check:
    testq   %r9, %r9
    jz      .Laxpy_done

.Laxpy_scalar:
    movsd   (%rdx), %xmm0
    mulsd   %xmm2, %xmm0
    addsd   (%rcx), %xmm0
    movsd   %xmm0, (%rcx)
    addq    $8, %rcx
    addq    $8, %rdx
    decq    %r9
    jnz     .Laxpy_scalar

.Laxpy_done:
    ret
#else
.globl openmbs_axpy_f64_x64
.type openmbs_axpy_f64_x64, @function
openmbs_axpy_f64_x64:
    testq   %rdx, %rdx
    jz      .Laxpy_done
    movddup %xmm0, %xmm0        /* xmm0 = [alpha, alpha] */
    cmpq    $4, %rdx
    jb      .Laxpy_tail_check

.p2align 4
.Laxpy_vec4:
    movupd  (%rdi), %xmm1
    movupd  16(%rdi), %xmm2
    movupd  (%rsi), %xmm3
    movupd  16(%rsi), %xmm4
    mulpd   %xmm0, %xmm3
    mulpd   %xmm0, %xmm4
    addpd   %xmm3, %xmm1
    addpd   %xmm4, %xmm2
    movupd  %xmm1, (%rdi)
    movupd  %xmm2, 16(%rdi)
    addq    $32, %rdi
    addq    $32, %rsi
    subq    $4, %rdx
    cmpq    $4, %rdx
    jae     .Laxpy_vec4

.Laxpy_tail_check:
    testq   %rdx, %rdx
    jz      .Laxpy_done

.Laxpy_scalar:
    movsd   (%rsi), %xmm1
    mulsd   %xmm0, %xmm1
    addsd   (%rdi), %xmm1
    movsd   %xmm1, (%rdi)
    addq    $8, %rdi
    addq    $8, %rsi
    decq    %rdx
    jnz     .Laxpy_scalar

.Laxpy_done:
    ret
#endif

/* ============================================================================
 * double openmbs_dot_f64_x64(const double* a, const double* b, size_t n)
 *   Win64 ABI: rcx = a, rdx = b, r8 = n -> returns in xmm0
 *   SysV  ABI: rdi = a, rsi = b, rdx = n -> returns in xmm0
 * ============================================================================ */
#ifdef _WIN32
.globl openmbs_dot_f64_x64
.def openmbs_dot_f64_x64; .scl 2; .type 32; .endef
openmbs_dot_f64_x64:
    xorpd   %xmm0, %xmm0
    xorpd   %xmm1, %xmm1
    testq   %r8, %r8
    jz      .Ldot_done
    cmpq    $4, %r8
    jb      .Ldot_reduce

.p2align 4
.Ldot_vec4:
    movupd  (%rcx), %xmm2
    movupd  16(%rcx), %xmm3
    movupd  (%rdx), %xmm4
    movupd  16(%rdx), %xmm5
    mulpd   %xmm4, %xmm2
    mulpd   %xmm5, %xmm3
    addpd   %xmm2, %xmm0
    addpd   %xmm3, %xmm1
    addq    $32, %rcx
    addq    $32, %rdx
    subq    $4, %r8
    cmpq    $4, %r8
    jae     .Ldot_vec4

.Ldot_reduce:
    addpd   %xmm1, %xmm0
    movhlps %xmm0, %xmm1
    addsd   %xmm1, %xmm0
    testq   %r8, %r8
    jz      .Ldot_done

.Ldot_scalar:
    movsd   (%rcx), %xmm2
    mulsd   (%rdx), %xmm2
    addsd   %xmm2, %xmm0
    addq    $8, %rcx
    addq    $8, %rdx
    decq    %r8
    jnz     .Ldot_scalar

.Ldot_done:
    ret
#else
.globl openmbs_dot_f64_x64
.type openmbs_dot_f64_x64, @function
openmbs_dot_f64_x64:
    xorpd   %xmm0, %xmm0
    xorpd   %xmm1, %xmm1
    testq   %rdx, %rdx
    jz      .Ldot_done
    cmpq    $4, %rdx
    jb      .Ldot_reduce

.p2align 4
.Ldot_vec4:
    movupd  (%rdi), %xmm2
    movupd  16(%rdi), %xmm3
    movupd  (%rsi), %xmm4
    movupd  16(%rsi), %xmm5
    mulpd   %xmm4, %xmm2
    mulpd   %xmm5, %xmm3
    addpd   %xmm2, %xmm0
    addpd   %xmm3, %xmm1
    addq    $32, %rdi
    addq    $32, %rsi
    subq    $4, %rdx
    cmpq    $4, %rdx
    jae     .Ldot_vec4

.Ldot_reduce:
    addpd   %xmm1, %xmm0
    movhlps %xmm0, %xmm1
    addsd   %xmm1, %xmm0
    testq   %rdx, %rdx
    jz      .Ldot_done

.Ldot_scalar:
    movsd   (%rdi), %xmm2
    mulsd   (%rsi), %xmm2
    addsd   %xmm2, %xmm0
    addq    $8, %rdi
    addq    $8, %rsi
    decq    %rdx
    jnz     .Ldot_scalar

.Ldot_done:
    ret
#endif

#if defined(__linux__) && defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
