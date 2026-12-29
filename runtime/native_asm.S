// native_asm.S — crossing between converted code and system libraries (arm64 calling rules)
.text
.p2align 2
// void hostcall(C *c, void *fn): registers from the context, 512 bytes of the game's stack for further arguments
.globl _hostcall
_hostcall:
    .cfi_startproc
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    .cfi_def_cfa w29, 32
    .cfi_offset w30, -24
    .cfi_offset w29, -32
    str x19, [sp, #16]
    .cfi_offset w19, -16
    mov x19, x0
    mov x16, x1
    ldr x9, [x19, #248]
    sub sp, sp, #512
    mov x10, sp
    mov x11, #16
1:  ldp q0, q1, [x9], #32
    stp q0, q1, [x10], #32
    subs x11, x11, #1
    b.ne 1b
    ldp q0, q1, [x19, #256]
    ldp q2, q3, [x19, #288]
    ldp q4, q5, [x19, #320]
    ldp q6, q7, [x19, #352]
    ldp x0, x1, [x19]
    ldp x2, x3, [x19, #16]
    ldp x4, x5, [x19, #32]
    ldp x6, x7, [x19, #48]
    ldr x8, [x19, #64]
    blr x16
    stp x0, x1, [x19]
    stp q0, q1, [x19, #256]
    stp q2, q3, [x19, #288]
    mov sp, x29
    ldr x19, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
    .cfi_endproc

// A system library called a function of the game; w16 = its number. Frame: x0-x9, q0-q7, saved registers.
.globl _hostenter
_hostenter:
    .cfi_startproc
    sub sp, sp, #384
    .cfi_def_cfa_offset 384
    stp x0, x1, [sp]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp q0, q1, [sp, #80]
    stp q2, q3, [sp, #112]
    stp q4, q5, [sp, #144]
    stp q6, q7, [sp, #176]
    stp x29, x30, [sp, #208]
    .cfi_offset w30, -168
    .cfi_offset w29, -176
    mov w0, w16
    mov x1, sp
    add x29, sp, #208
    bl _host_enter
    ldp x0, x1, [sp]
    ldp q0, q1, [sp, #80]
    ldp q2, q3, [sp, #112]
    ldp x29, x30, [sp, #208]
    add sp, sp, #384
    ret
    .cfi_endproc

// Thread-local variables for the original code: only x0 may change.
.globl _tlv_native
_tlv_native:
    stp x29, x30, [sp, #-288]!
    mov x29, sp
    stp x1, x2, [sp, #16]
    stp x3, x4, [sp, #32]
    stp x5, x6, [sp, #48]
    stp x7, x8, [sp, #64]
    stp x9, x10, [sp, #80]
    stp x11, x12, [sp, #96]
    stp x13, x14, [sp, #112]
    stp x15, x16, [sp, #128]
    str x17, [sp, #144]
    stp q0, q1, [sp, #160]
    stp q2, q3, [sp, #192]
    stp q4, q5, [sp, #224]
    stp q6, q7, [sp, #256]
    bl _tlv_address
    ldp x1, x2, [sp, #16]
    ldp x3, x4, [sp, #32]
    ldp x5, x6, [sp, #48]
    ldp x7, x8, [sp, #64]
    ldp x9, x10, [sp, #80]
    ldp x11, x12, [sp, #96]
    ldp x13, x14, [sp, #112]
    ldp x15, x16, [sp, #128]
    ldr x17, [sp, #144]
    ldp q0, q1, [sp, #160]
    ldp q2, q3, [sp, #192]
    ldp q4, q5, [sp, #224]
    ldp q6, q7, [sp, #256]
    ldp x29, x30, [sp], #288
    ret
.subsections_via_symbols
