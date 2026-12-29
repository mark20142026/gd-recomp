// Runs each instruction for real (from a page of memory made executable) and converted, with the same registers.
#include <sys/mman.h>
#include <pthread.h>
#include <libkern/OSCacheControl.h>
static u8 bufA[8192] __attribute__((aligned(64))), bufB[8192] __attribute__((aligned(64))), init[8192];
static u64 seed = 88172645463325252ull;
static u64 rnd(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
static u64 value(void) {
    static const u64 s[] = { 0, 1, ~0ull, 0x7fffffff, 0x80000000, 0x8000000000000000, 0x7fffffffffffffff, 0xffffffff, 2, 31, 32, 63, 64, 255 };
    return rnd() % 3 ? rnd() >> (rnd() % 64) : s[rnd() % 14];
}
static float fval(void) {
    static const float s[] = { 0, -0.0f, 1, -1, 0.5f, -0.5f, 1.5f, 2.5f, INFINITY, -INFINITY, NAN, 1e30f, 2147483648.f, -2147483904.f, 1e-40f, 4294967296.f };
    return rnd() % 3 ? (float)((double)(i64)rnd() * 0x1p-50) : s[rnd() % 16];
}
static V vec(void) {
    V v; switch (rnd() % 3) { case 0: v.ul[0] = value(); v.ul[1] = value(); break; case 1: for (int i = 0; i < 4; i++) v.fw[i] = fval(); break; default: v.fl[0] = fval(); v.fl[1] = fval() * 1.000000001; } return v;
}
typedef void (*hw)(C *);
static u32 *code;
static hw make(u32 raw) {   // x28 = C*, saves what the system expects kept
    u32 *p = code; pthread_jit_write_protect_np(0);
    *p++ = 0xa9ba7bfd; *p++ = 0x910003fd;                                              // stp x29,x30,[sp,#-96]!; mov x29,sp
    *p++ = 0xa90153f3; *p++ = 0xa9025bf5; *p++ = 0xa90363f7; *p++ = 0xa9046bf9; *p++ = 0xa90573fb;   // x19-x28
    *p++ = 0xd10103ff; *p++ = 0x6d0027e8; *p++ = 0x6d012fea; *p++ = 0x6d0237ec; *p++ = 0x6d033fee;   // sub sp,#64; d8-d15
    *p++ = 0xaa0003fc;                                                                 // mov x28,x0
    *p++ = 0xf9400000 | (offsetof(C, host) / 8) << 10 | 28 << 5 | 0; *p++ = 0xd51b4200; // ldr x0,[x28,host]; msr nzcv,x0
    for (int i = 0; i < 32; i++) *p++ = 0x3dc00000 | (u32)((offsetof(C, v) + 16 * i) / 16) << 10 | 28 << 5 | i;
    for (int i = 0; i < 28; i++) if (i != 18) *p++ = 0xf9400000 | (u32)i << 10 | 28 << 5 | i;
    *p++ = raw;
    for (int i = 0; i < 28; i++) if (i != 18) *p++ = 0xf9000000 | (u32)i << 10 | 28 << 5 | i;
    for (int i = 0; i < 32; i++) *p++ = 0x3d800000 | (u32)((offsetof(C, v) + 16 * i) / 16) << 10 | 28 << 5 | i;
    *p++ = 0xd53b4200; *p++ = 0xf9000000 | (offsetof(C, host) / 8) << 10 | 28 << 5 | 0; // mrs x0,nzcv; str
    *p++ = 0x6d4027e8; *p++ = 0x6d412fea; *p++ = 0x6d4237ec; *p++ = 0x6d433fee; *p++ = 0x910103ff;
    *p++ = 0xa94153f3; *p++ = 0xa9425bf5; *p++ = 0xa94363f7; *p++ = 0xa9446bf9; *p++ = 0xa94573fb; *p++ = 0xa8c67bfd; *p++ = 0xd65f03c0;
    pthread_jit_write_protect_np(1); sys_icache_invalidate(code, (size_t)((u8 *)p - (u8 *)code)); return (hw)code;
}
static int isnan32(u32 a) { return (a & 0x7fffffff) > 0x7f800000; }
static int isnan64(u64 a) { return (a & 0x7fffffffffffffffull) > 0x7ff0000000000000ull; }
static int samev(V a, V b) {   // any NaN equals any NaN: their bits are not specified the same in browsers
    if (a.ul[0] == b.ul[0] && a.ul[1] == b.ul[1]) return 1;
    int w = 1, l = 1; for (int i = 0; i < 4; i++) w &= a.uw[i] == b.uw[i] || (isnan32(a.uw[i]) && isnan32(b.uw[i])); for (int i = 0; i < 2; i++) l &= a.ul[i] == b.ul[i] || (isnan64(a.ul[i]) && isnan64(b.ul[i])); return w || l;
}
int main(void) {
    code = mmap(0, 16384, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0);
    if (code == MAP_FAILED) { perror("mmap"); return 2; }
    int wrong = 0, total = (int)(sizeof T / sizeof *T);
    for (int k = 0; k < total; k++) {
        hw h = make(T[k].raw); int fails = 0;
        for (int r = 0; r < 400; r++) {
            C a, b; memset(&a, 0, sizeof a);
            for (int i = 0; i < 28; i++) a.x[i] = value(); for (int i = 0; i < 32; i++) a.v[i] = vec();
            if (T[k].idx >= 0 && T[k].idx < 31) a.x[T[k].idx] = rnd() % 64;
            u32 f = (u32)rnd() & 15; a.n = f >> 3; a.z = f >> 2 & 1; a.c = f >> 1 & 1; a.o = f & 1;
            for (int i = 0; i < 8192; i += 8) { u64 q = value(); memcpy(init + i, &q, 8); } memcpy(bufA, init, 8192); memcpy(bufB, init, 8192);
            b = a; a.host = (void *)(u64)(f << 28);
            // addresses up to 32 KB away are possible: only accept ones that stay inside the buffer
            i64 off = 0; if (T[k].mem >= 0) { const char *q = strchr(T[k].t, '#'); const char *m = strchr(T[k].t, '['); if (q && m && q > m && q < strchr(m, ']')) off = atoll(q + 1); a.x[T[k].mem] = (u64)bufA + 4096 - (u64)off; b.x[T[k].mem] = (u64)bufB + 4096 - (u64)off; }
            C in = b; h(&a); T[k].f(&b); int bad = -1;
            for (int i = 0; i < 28; i++) if (i != 18 && a.x[i] != b.x[i] && !(i == T[k].mem && a.x[i] - (u64)bufA == b.x[i] - (u64)bufB)) bad = i;
            for (int i = 0; i < 32; i++) if (!samev(a.v[i], b.v[i])) bad = 32 + i;
            u32 g = (u32)((u64)a.host >> 28) & 15; if (g != (b.n << 3 | b.z << 2 | b.c << 1 | b.o)) bad = 100;
            if (memcmp(bufA, bufB, 8192)) bad = 101;
            if (bad >= 0) { if (!fails++) { printf("WRONG %s: ", T[k].t); if (bad < 32) printf("x%d real %llx ours %llx (before %llx)\n", bad, a.x[bad], b.x[bad], in.x[bad]); else if (bad < 64) printf("v%d real %016llx%016llx ours %016llx%016llx\n", bad - 32, a.v[bad - 32].ul[1], a.v[bad - 32].ul[0], b.v[bad - 32].ul[1], b.v[bad - 32].ul[0]); else puts(bad == 100 ? "flags" : "memory"); } }
        }
        wrong += fails > 0;
    }
    printf("%d of %d instructions behave exactly like the processor\n", total - wrong, total); return wrong > 0;
}
