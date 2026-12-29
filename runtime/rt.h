// rt.h — what the converted code is written in: registers, memory, arithmetic with exact ARM64 results.
#pragma once
#include <stdint.h>
#include <string.h>
#include <math.h>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32; typedef uint64_t u64;
typedef int8_t i8; typedef int16_t i16; typedef int32_t i32; typedef int64_t i64;
#define VT(T, n) __attribute__((vector_size(n))) T
typedef VT(u8, 16) vu8; typedef VT(i8, 16) vi8; typedef VT(u16, 16) vu16; typedef VT(i16, 16) vi16;
typedef VT(u32, 16) vu32; typedef VT(i32, 16) vi32; typedef VT(u64, 16) vu64; typedef VT(i64, 16) vi64;
typedef VT(float, 16) vf32; typedef VT(double, 16) vf64;
typedef union V {
    vu8 ub; vi8 ib; vu16 uh; vi16 ih; vu32 uw; vi32 iw; vu64 ul; vi64 il; vf32 fw; vf64 fl;
    u8 b; u16 h; u32 w; u64 l; float s; double d;
} V;
typedef struct C { u64 x[31]; u64 sp; V v[32]; u32 n, z, c, o; void *host; } C;

#ifdef __cplusplus
extern "C" {
#endif
#ifdef __wasm__
#define IMG 0x10000ull                // the image lies at a fixed place in the page's memory
#else
extern u64 IMG;                       // where the game's image lies (its address 0x100000000)
#endif
#ifndef __wasm__
void call_indirect(C *c, u64 target); // a function pointer: game code or a system function
void call_import(C *c, u32 index);
#endif
void rt_trap(C *c, u64 at, const char *why) __attribute__((noreturn));
#ifdef __cplusplus
}
#endif

#define FI static inline __attribute__((always_inline))
#ifdef __wasm__
// Where a function of the game began, the loader has written the number of the converted function; system functions are 2^33 + number.
#ifdef __cplusplus
extern "C"
#else
extern
#endif
void (*rt_sys[])(C *);
FI void call_import(C *c, u32 i) { rt_sys[i](c); }
FI void call_indirect(C *c, u64 t) { ((void (*)(C *))(uintptr_t)((u32)(t >> 32) ? (u32)t : *(const u32 *)(uintptr_t)t))(c); }
#endif
// memory: any alignment. AT(base, offset) lets a browser use its built-in "address + constant"
typedef char *adr;
FI adr ADR_u(u64 a) { return (adr)(uintptr_t)a; } FI adr ADR_p(adr a) { return a; }
#ifdef __cplusplus
FI adr ADR(u64 a) { return ADR_u(a); } FI adr ADR(adr a) { return a; }
#else
#define ADR(a) _Generic((a), adr: ADR_p, default: ADR_u)(a)
#endif
#define AT(b, o) (ADR_u(b) + (o))
#define MEM(T) typedef struct { T v; } __attribute__((packed, may_alias)) m_##T; \
    FI T ld_##T##_(adr a) { return ((const m_##T *)a)->v; } FI void st_##T##_(adr a, T v) { ((m_##T *)a)->v = v; }
MEM(u8) MEM(u16) MEM(u32) MEM(u64) MEM(i8) MEM(i16) MEM(i32) MEM(float) MEM(double) MEM(vu8)

#define ld_u8(a) ld_u8_(ADR(a))
#define ld_u16(a) ld_u16_(ADR(a))
#define ld_u32(a) ld_u32_(ADR(a))
#define ld_u64(a) W64(ld_u64_(ADR(a)))
#define ld_i8(a) ld_i8_(ADR(a))
#define ld_i16(a) ld_i16_(ADR(a))
#define ld_i32(a) ld_i32_(ADR(a))
#define st_u8(a, v) st_u8_(ADR(a), v)
#define st_u16(a, v) st_u16_(ADR(a), v)
#define st_u32(a, v) st_u32_(ADR(a), v)
#define st_u64(a, v) st_u64_(ADR(a), v)
#define st_vu8(a, v) st_vu8_(ADR(a), v)
#define VQ(a) VQ_(ADR(a))
FI V VQ_(adr a) { V r; r.ub = ld_vu8_(a); return r; }
FI V VL(u64 a) { V r; r.ul = (vu64){ a, 0 }; return r; }
// Reading a register or 8 bytes of memory always reads all 8. The compiler likes to read only the lower 4 when an address is wanted, and
// Safari's optimiser (OMG, seen in Safari 27) then uses a wrong value when the 8 were written just before and it has built the reading
// function into the writing one: random memory errors, crashes in every big level. Found 2026-12-27 with tools/web-safari.
#ifdef __wasm__
FI u64 W64(u64 v) { __asm__("" : "+r"(v)); return v; }
#else
#define W64(v) (v)
#endif
#define RX(i) W64(c->x[i])
#define RV(i) VL(W64(c->v[i].l))
FI V VL2(u64 a, u64 b) { V r; r.ul = (vu64){ a, b }; return r; }
FI V VW(u32 a) { V r; r.uw = (vu32){ a, 0, 0, 0 }; return r; }
FI V VS(float a) { V r; r.fw = (vf32){ a, 0, 0, 0 }; return r; }
FI V VD(double a) { V r; r.fl = (vf64){ a, 0 }; return r; }
FI V LO(V a) { a.ul[1] = 0; return a; }
FI u32 f2w(float f) { u32 r; memcpy(&r, &f, 4); return r; }
FI u64 d2l(double f) { u64 r; memcpy(&r, &f, 8); return r; }
FI float w2f(u32 f) { float r; memcpy(&r, &f, 4); return r; }
FI double l2d(u64 f) { double r; memcpy(&r, &f, 8); return r; }

// integers
FI u32 ror32(u32 a, u32 n) { n &= 31; return n ? a >> n | a << (32 - n) : a; }
FI u64 ror64(u64 a, u32 n) { n &= 63; return n ? a >> n | a << (64 - n) : a; }
FI u32 sdiv32(i32 a, i32 b) { return b == 0 ? 0 : b == -1 ? 0u - (u32)a : (u32)(a / b); }
FI u64 sdiv64(i64 a, i64 b) { return b == 0 ? 0 : b == -1 ? 0ull - (u64)a : (u64)(a / b); }
FI u32 udiv32(u32 a, u32 b) { return b ? a / b : 0; }
FI u64 udiv64(u64 a, u64 b) { return b ? a / b : 0; }
FI u32 clz32(u32 a) { return a ? (u32)__builtin_clz(a) : 32; }
FI u64 clz64(u64 a) { return a ? (u64)__builtin_clzll(a) : 64; }
FI u64 rbit64(u64 a) { return __builtin_bitreverse64(a); }
FI u64 umulh64(u64 a, u64 b) { return (u64)(((unsigned __int128)a * b) >> 64); }
FI u64 smulh64(u64 a, u64 b) { return (u64)(((__int128)(i64)a * (i64)b) >> 64); }

static inline u32 crc32n(u32 c, u64 v, int n) { while (n--) { c ^= (u8)v; v >>= 8; for (int k = 0; k < 8; k++) c = c >> 1 ^ (0xedb88320u & -(c & 1)); } return c; }

// floating point
#define SAT(name, T, F, lo, hi) FI T name(F a) { return a != a ? 0 : a <= (F)(lo) ? (T)(lo) : a >= (F)(hi) ? (T)(hi) : (T)a; }
#if defined(__aarch64__)
#include <arm_neon.h>
FI i32 f2i32(float a) { return vcvts_s32_f32(a); } FI i32 d2i32(double a) { i32 r; __asm__("fcvtzs %w0, %d1" : "=r"(r) : "w"(a)); return r; }
FI u32 f2u32(float a) { return vcvts_u32_f32(a); } FI u32 d2u32(double a) { u32 r; __asm__("fcvtzu %w0, %d1" : "=r"(r) : "w"(a)); return r; }
FI i64 f2i64(float a) { i64 r; __asm__("fcvtzs %0, %s1" : "=r"(r) : "w"(a)); return r; } FI i64 d2i64(double a) { return vcvtd_s64_f64(a); }
FI u64 f2u64(float a) { u64 r; __asm__("fcvtzu %0, %s1" : "=r"(r) : "w"(a)); return r; } FI u64 d2u64(double a) { return vcvtd_u64_f64(a); }
FI float maxnmf(float a, float b) { return vget_lane_f32(vmaxnm_f32(vdup_n_f32(a), vdup_n_f32(b)), 0); }
FI float minnmf(float a, float b) { return vget_lane_f32(vminnm_f32(vdup_n_f32(a), vdup_n_f32(b)), 0); }
FI double maxnm(double a, double b) { return vget_lane_f64(vmaxnm_f64(vdup_n_f64(a), vdup_n_f64(b)), 0); }
FI double minnm(double a, double b) { return vget_lane_f64(vminnm_f64(vdup_n_f64(a), vdup_n_f64(b)), 0); }
FI float fmaxnf(float a, float b) { return vget_lane_f32(vmax_f32(vdup_n_f32(a), vdup_n_f32(b)), 0); } FI float fminnf(float a, float b) { return vget_lane_f32(vmin_f32(vdup_n_f32(a), vdup_n_f32(b)), 0); }
FI double fmaxn(double a, double b) { return vget_lane_f64(vmax_f64(vdup_n_f64(a), vdup_n_f64(b)), 0); } FI double fminn(double a, double b) { return vget_lane_f64(vmin_f64(vdup_n_f64(a), vdup_n_f64(b)), 0); }
#define FMA32 __builtin_fmaf
#define FMA64 __builtin_fma
#elif defined(__wasm__)
FI i32 f2i32(float a) { return __builtin_wasm_trunc_saturate_s_i32_f32(a); } FI i32 d2i32(double a) { return __builtin_wasm_trunc_saturate_s_i32_f64(a); }
FI u32 f2u32(float a) { return (u32)__builtin_wasm_trunc_saturate_u_i32_f32(a); } FI u32 d2u32(double a) { return (u32)__builtin_wasm_trunc_saturate_u_i32_f64(a); }
FI i64 f2i64(float a) { return __builtin_wasm_trunc_saturate_s_i64_f32(a); } FI i64 d2i64(double a) { return __builtin_wasm_trunc_saturate_s_i64_f64(a); }
FI u64 f2u64(float a) { return (u64)__builtin_wasm_trunc_saturate_u_i64_f32(a); } FI u64 d2u64(double a) { return (u64)__builtin_wasm_trunc_saturate_u_i64_f64(a); }
FI float maxnmf(float a, float b) { return a != a ? b : b != b ? a : __builtin_wasm_max_f32(a, b); }
FI float minnmf(float a, float b) { return a != a ? b : b != b ? a : __builtin_wasm_min_f32(a, b); }
FI double maxnm(double a, double b) { return a != a ? b : b != b ? a : __builtin_wasm_max_f64(a, b); }
FI double minnm(double a, double b) { return a != a ? b : b != b ? a : __builtin_wasm_min_f64(a, b); }
#define fmaxnf __builtin_wasm_max_f32
#define fminnf __builtin_wasm_min_f32
#define fmaxn __builtin_wasm_max_f64
#define fminn __builtin_wasm_min_f64
// a*b is exact in double; the sum is rounded to odd first, so rounding to float once more gives the fused result.
FI float FMA32(float a, float b, float c) {
    double p = (double)a * b, z = c, s = p + z, t = s - p, e = (p - (s - t)) + (z - t);
    if (e != 0 && e == e) { u64 u = d2l(s); if (!(u & 1)) { u += ((e > 0) == (s > 0)) ? 1 : -1; s = l2d(u); } }
    return (float)s;
}
#define FMA64 fma
#endif
FI float rndaf(float a) { return __builtin_roundf(a); }
FI double rnda(double a) { return __builtin_round(a); }

// vectors: element-wise with C operators on the right view; compares give all ones or zero
#define V1(M, e) ({ V r_; r_.M = (e); r_; })
#define SHUF(M, a, b, ...) V1(M, __builtin_shufflevector((a).M, (b).M, __VA_ARGS__))
#define MAPV(M, N, e) ({ V r_; for (int i = 0; i < N; i++) r_.M[i] = (e); r_; })
FI V vbsl(V m, V a, V b) { V r; r.ul = (a.ul & m.ul) | (b.ul & ~m.ul); return r; }
FI u32 popcnt8(u32 a) { return (u32)__builtin_popcount(a & 255); }
FI V vushl32(V a, V b) { return MAPV(uw, 4, ({ int s = (i8)b.uw[i]; s >= 32 || s <= -32 ? 0 : s >= 0 ? a.uw[i] << s : a.uw[i] >> -s; })); }
FI V vushl64(V a, V b) { return MAPV(ul, 2, ({ int s = (i8)b.ul[i]; s >= 64 || s <= -64 ? 0 : s >= 0 ? a.ul[i] << s : a.ul[i] >> -s; })); }
FI V vtbl(const V *t, int n, V ix) { V r; const u8 *p = (const u8 *)t; for (int i = 0; i < 16; i++) r.ub[i] = ix.ub[i] < n * 16 ? p[ix.ub[i]] : 0; return r; }
FI V vext(V a, V b, int k, int n) { V r; for (int i = 0; i < 16; i++) r.ub[i] = i >= n ? 0 : i + k < n ? a.ub[i + k] : b.ub[i + k - n]; return r; }

// flags of a - b and a + b
#define FSUB32(a_, b_) do { u32 p_ = (a_), q_ = (b_), r_ = p_ - q_; N = r_ >> 31; Z = r_ == 0; CF = p_ >= q_; O = ((p_ ^ q_) & (p_ ^ r_)) >> 31; } while (0)
#define FSUB64(a_, b_) do { u64 p_ = (a_), q_ = (b_), r_ = p_ - q_; N = (u32)(r_ >> 63); Z = r_ == 0; CF = p_ >= q_; O = (u32)(((p_ ^ q_) & (p_ ^ r_)) >> 63); } while (0)
#define FADD32(a_, b_) do { u32 p_ = (a_), q_ = (b_), r_ = p_ + q_; N = r_ >> 31; Z = r_ == 0; CF = r_ < p_; O = (~(p_ ^ q_) & (p_ ^ r_)) >> 31; } while (0)
#define FADD64(a_, b_) do { u64 p_ = (a_), q_ = (b_), r_ = p_ + q_; N = (u32)(r_ >> 63); Z = r_ == 0; CF = r_ < p_; O = (u32)((~(p_ ^ q_) & (p_ ^ r_)) >> 63); } while (0)
#define FAND32(a_) do { u32 r_ = (a_); N = r_ >> 31; Z = r_ == 0; CF = 0; O = 0; } while (0)
#define FAND64(a_) do { u64 r_ = (a_); N = (u32)(r_ >> 63); Z = r_ == 0; CF = 0; O = 0; } while (0)
#define FFCMP(a_, b_) do { double p_ = (a_), q_ = (b_); N = p_ < q_; Z = p_ == q_; CF = !(p_ < q_); O = p_ != p_ || q_ != q_; } while (0)
#define FIMM(k) do { N = (k) >> 3 & 1; Z = (k) >> 2 & 1; CF = (k) >> 1 & 1; O = (k) & 1; } while (0)
