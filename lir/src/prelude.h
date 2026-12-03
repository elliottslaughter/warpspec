/* The C dialect's prelude (warpspec-lir lir/src/c99.rs): the integer types, the sink and the
   ws_* helpers the emitted model calls, each with Rust's release semantics. Portable C99 that
   gcc, clang, zig cc, MinGW and MSVC's C11 mode take; only the 128-bit types need a compiler
   extension */
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>

typedef int8_t ws_i8;
typedef int16_t ws_i16;
typedef int32_t ws_i32;
typedef int64_t ws_i64;
typedef uint8_t ws_u8;
typedef uint16_t ws_u16;
typedef uint32_t ws_u32;
typedef uint64_t ws_u64;
#if defined(__SIZEOF_INT128__)
#define WS_HAVE_INT128 1
__extension__ typedef __int128 ws_i128;
__extension__ typedef unsigned __int128 ws_u128;
#endif

#if defined(__GNUC__) || defined(__clang__)
/* a TLA+ `x = x`, which liveness atoms compare often, is a self-comparison in C too */
#pragma GCC diagnostic ignored "-Wtautological-compare"
#define WS_UNUSED __attribute__((unused))
#define WS_UNREACHABLE() __builtin_unreachable()
#elif defined(_MSC_VER)
#define WS_UNUSED
#define WS_UNREACHABLE() __assume(0)
#else
#define WS_UNUSED
#define WS_UNREACHABLE() ((void)0)
#endif
/* every function is static inline and may go unused, which clang warns of in a main file */
#define WS_FN static inline WS_UNUSED

/* the index of an element of an empty array, which Rust panics at: the process stops, as
   Cranelift's bounds trap stops it */
WS_FN size_t ws_empty_index(void) {
    abort();
    return 0;
}

/* Where successors puts what it produces; the host fills in emit and user */
typedef struct ws_sink {
    void (*emit)(void *user, const uint64_t *t); /* a kept successor, WS_WORDS words */
    void *user;
    uint64_t generated;  /* successors Next generated */
    uint64_t kept;       /* emit calls */
    uint32_t overflow;   /* successors whose value left its encoding */
} ws_sink;
WS_FN void ws_sink_generated(ws_sink *k) { k->generated++; }
WS_FN void ws_sink_emit(ws_sink *k, const uint64_t *t) { k->kept++; k->emit(k->user, t); }
WS_FN void ws_sink_overflow(ws_sink *k) { k->overflow++; }

/* bit counts of a 64-bit word; a zero has all its bits trailing and leading */
#if (defined(__GNUC__) || defined(__clang__)) && !(defined(_MSC_VER) && !defined(__clang__))
WS_FN uint32_t ws_popcount64(uint64_t x) { return (uint32_t)__builtin_popcountll(x); }
WS_FN uint32_t ws_ctz64(uint64_t x) { return x ? (uint32_t)__builtin_ctzll(x) : 64u; }
WS_FN uint32_t ws_clz64(uint64_t x) { return x ? (uint32_t)__builtin_clzll(x) : 64u; }
#else
/* portable fallbacks for compilers without the GNU builtins, MSVC among them */
WS_FN uint32_t ws_popcount64(uint64_t x) {
    x = x - ((x >> 1) & 0x5555555555555555ull);
    x = (x & 0x3333333333333333ull) + ((x >> 2) & 0x3333333333333333ull);
    x = (x + (x >> 4)) & 0x0f0f0f0f0f0f0f0full;
    return (uint32_t)((x * 0x0101010101010101ull) >> 56);
}
WS_FN uint32_t ws_ctz64(uint64_t x) {
    uint32_t n = 0;
    if (x == 0) {
        return 64u;
    }
    while ((x & 1u) == 0) {
        x >>= 1;
        n++;
    }
    return n;
}
WS_FN uint32_t ws_clz64(uint64_t x) {
    uint32_t n = 0;
    if (x == 0) {
        return 64u;
    }
    while ((x & 0x8000000000000000ull) == 0) {
        x <<= 1;
        n++;
    }
    return n;
}
#endif

/* Integer helpers, one set per type T. W is the unsigned type the arithmetic runs in: an 8- or
   16-bit operand would promote to int, whose overflow is undefined (0xffff * 0xffff), so the
   narrow types compute in uint32_t and convert back. Signed values wrap through their
   unsigned twin; shifts mask their amount to the width, as Rust's release builds do */
#define WS_COMMON(T, U, W, BITS)                                                              \
    WS_FN ws_##T ws_wadd_##T(ws_##T a, ws_##T b) {                                    \
        return (ws_##T)(ws_##U)((W)(ws_##U)a + (W)(ws_##U)b);                                 \
    }                                                                                         \
    WS_FN ws_##T ws_wsub_##T(ws_##T a, ws_##T b) {                                    \
        return (ws_##T)(ws_##U)((W)(ws_##U)a - (W)(ws_##U)b);                                 \
    }                                                                                         \
    WS_FN ws_##T ws_wmul_##T(ws_##T a, ws_##T b) {                                    \
        return (ws_##T)(ws_##U)((W)(ws_##U)a * (W)(ws_##U)b);                                 \
    }                                                                                         \
    WS_FN ws_##T ws_wneg_##T(ws_##T a) { return (ws_##T)(ws_##U)((W)0 - (W)(ws_##U)a); } \
    WS_FN ws_##T ws_shl_##T(ws_##T a, uint32_t n) {                                   \
        return (ws_##T)(ws_##U)((W)(ws_##U)a << (n & (BITS - 1)));                            \
    }                                                                                         \
    WS_FN ws_##T ws_shr_##T(ws_##T a, uint32_t n) { return (ws_##T)(a >> (n & (BITS - 1))); } \
    WS_FN ws_##T ws_min_##T(ws_##T a, ws_##T b) { return b < a ? b : a; }             \
    WS_FN ws_##T ws_max_##T(ws_##T a, ws_##T b) { return a < b ? b : a; }

/* a signed remainder is negative only with a negative dividend, and r - b, r + b stay in range
   since |r| < |b| */
#define WS_SIGNED(T, U, W, BITS)                                                              \
    WS_COMMON(T, U, W, BITS)                                                                  \
    WS_FN ws_##T ws_abs_##T(ws_##T a) { return a < 0 ? ws_wneg_##T(a) : a; }          \
    WS_FN ws_##T ws_rem_euclid_##T(ws_##T a, ws_##T b) {                              \
        ws_##T r = (ws_##T)(a % b);                                                           \
        return r < 0 ? (ws_##T)(b < 0 ? r - b : r + b) : r;                                   \
    }                                                                                         \
    WS_FN ws_##T ws_div_euclid_##T(ws_##T a, ws_##T b) {                              \
        ws_##T q = (ws_##T)(a / b);                                                           \
        if ((ws_##T)(a % b) < 0) {                                                            \
            return (ws_##T)(b > 0 ? q - 1 : q + 1);                                           \
        }                                                                                     \
        return q;                                                                             \
    }

#define WS_UNSIGNED(T, W, BITS)                                                               \
    WS_COMMON(T, T, W, BITS)                                                                  \
    WS_FN ws_##T ws_rem_euclid_##T(ws_##T a, ws_##T b) { return (ws_##T)(a % b); }    \
    WS_FN ws_##T ws_div_euclid_##T(ws_##T a, ws_##T b) { return (ws_##T)(a / b); }

/* bit counts of a value up to 64 bits count its own bits, a signed one's two's-complement
   pattern, as Rust's do */
#define WS_COUNTS(T, U, BITS)                                                                 \
    WS_FN uint32_t ws_count_ones_##T(ws_##T a) {                                      \
        return ws_popcount64((uint64_t)(ws_##U)a);                                            \
    }                                                                                         \
    WS_FN uint32_t ws_trailing_zeros_##T(ws_##T a) {                                  \
        uint64_t x = (uint64_t)(ws_##U)a;                                                     \
        return x ? ws_ctz64(x) : (uint32_t)(BITS);                                            \
    }                                                                                         \
    WS_FN uint32_t ws_leading_zeros_##T(ws_##T a) {                                   \
        return ws_clz64((uint64_t)(ws_##U)a) - (uint32_t)(64 - (BITS));                       \
    }

WS_SIGNED(i8, u8, uint32_t, 8)
WS_SIGNED(i16, u16, uint32_t, 16)
WS_SIGNED(i32, u32, uint32_t, 32)
WS_SIGNED(i64, u64, uint64_t, 64)
WS_UNSIGNED(u8, uint32_t, 8)
WS_UNSIGNED(u16, uint32_t, 16)
WS_UNSIGNED(u32, uint32_t, 32)
WS_UNSIGNED(u64, uint64_t, 64)
WS_COUNTS(i8, u8, 8)
WS_COUNTS(i16, u16, 16)
WS_COUNTS(i32, u32, 32)
WS_COUNTS(i64, u64, 64)
WS_COUNTS(u8, u8, 8)
WS_COUNTS(u16, u16, 16)
WS_COUNTS(u32, u32, 32)
WS_COUNTS(u64, u64, 64)

/* a value's bits in reverse order, a signed one's two's-complement pattern, as Rust's
   reverse_bits */
WS_FN uint64_t ws_rev64(uint64_t x) {
    x = ((x >> 1) & 0x5555555555555555ull) | ((x & 0x5555555555555555ull) << 1);
    x = ((x >> 2) & 0x3333333333333333ull) | ((x & 0x3333333333333333ull) << 2);
    x = ((x >> 4) & 0x0f0f0f0f0f0f0f0full) | ((x & 0x0f0f0f0f0f0f0f0full) << 4);
    x = ((x >> 8) & 0x00ff00ff00ff00ffull) | ((x & 0x00ff00ff00ff00ffull) << 8);
    x = ((x >> 16) & 0x0000ffff0000ffffull) | ((x & 0x0000ffff0000ffffull) << 16);
    return (x >> 32) | (x << 32);
}
#define WS_REVERSE(T, U, BITS)                                                                \
    WS_FN ws_##T ws_reverse_bits_##T(ws_##T a) {                                              \
        return (ws_##T)(ws_##U)(ws_rev64((uint64_t)(ws_##U)a) >> (64 - (BITS)));              \
    }
WS_REVERSE(i8, u8, 8)
WS_REVERSE(i16, u16, 16)
WS_REVERSE(i32, u32, 32)
WS_REVERSE(i64, u64, 64)
WS_REVERSE(u8, u8, 8)
WS_REVERSE(u16, u16, 16)
WS_REVERSE(u32, u32, 32)
WS_REVERSE(u64, u64, 64)
#undef WS_REVERSE

#if defined(WS_HAVE_INT128)
WS_SIGNED(i128, u128, ws_u128, 128)
WS_UNSIGNED(u128, ws_u128, 128)
WS_FN uint32_t ws_count_ones_u128(ws_u128 a) {
    return ws_popcount64((uint64_t)a) + ws_popcount64((uint64_t)(a >> 64));
}
WS_FN uint32_t ws_trailing_zeros_u128(ws_u128 a) {
    return (uint64_t)a ? ws_ctz64((uint64_t)a) : 64u + ws_ctz64((uint64_t)(a >> 64));
}
WS_FN uint32_t ws_leading_zeros_u128(ws_u128 a) {
    return (uint64_t)(a >> 64) ? ws_clz64((uint64_t)(a >> 64)) : 64u + ws_clz64((uint64_t)a);
}
WS_FN uint32_t ws_count_ones_i128(ws_i128 a) { return ws_count_ones_u128((ws_u128)a); }
WS_FN uint32_t ws_trailing_zeros_i128(ws_i128 a) { return ws_trailing_zeros_u128((ws_u128)a); }
WS_FN uint32_t ws_leading_zeros_i128(ws_i128 a) { return ws_leading_zeros_u128((ws_u128)a); }
WS_FN ws_u128 ws_reverse_bits_u128(ws_u128 a) {
    return ((ws_u128)ws_rev64((uint64_t)a) << 64) | ws_rev64((uint64_t)(a >> 64));
}
WS_FN ws_i128 ws_reverse_bits_i128(ws_i128 a) { return (ws_i128)ws_reverse_bits_u128((ws_u128)a); }
#endif

#undef WS_COMMON
#undef WS_SIGNED
#undef WS_UNSIGNED
#undef WS_COUNTS
