// What every model sees before its own code: the state type for WS_W words (defined by the
// host before this file) and the integer helpers whose semantics MSL leaves undefined
#include <metal_stdlib>
using namespace metal;

typedef array<ulong, WS_W> State;

// two's-complement wrapping arithmetic: signed overflow is undefined in MSL, as in C++, so
// signed operations go through ulong
inline long ws_wadd(long a, long b) { return as_type<long>(as_type<ulong>(a) + as_type<ulong>(b)); }
inline long ws_wsub(long a, long b) { return as_type<long>(as_type<ulong>(a) - as_type<ulong>(b)); }
inline long ws_wmul(long a, long b) { return as_type<long>(as_type<ulong>(a) * as_type<ulong>(b)); }
inline long ws_wneg(long a) { return as_type<long>(0ul - as_type<ulong>(a)); }
inline ulong ws_wadd(ulong a, ulong b) { return a + b; }
inline ulong ws_wsub(ulong a, ulong b) { return a - b; }
inline ulong ws_wmul(ulong a, ulong b) { return a * b; }
inline int ws_wadd(int a, int b) { return as_type<int>(as_type<uint>(a) + as_type<uint>(b)); }
inline int ws_wsub(int a, int b) { return as_type<int>(as_type<uint>(a) - as_type<uint>(b)); }
inline int ws_wmul(int a, int b) { return as_type<int>(as_type<uint>(a) * as_type<uint>(b)); }
inline uint ws_wadd(uint a, uint b) { return a + b; }
inline uint ws_wsub(uint a, uint b) { return a - b; }
inline uint ws_wmul(uint a, uint b) { return a * b; }

// Rust's wrapping_shl masks the shift amount to the type's width
inline ulong ws_wshl(ulong a, uint n) { return a << (n & 63u); }
inline long ws_wshl(long a, uint n) { return as_type<long>(as_type<ulong>(a) << (n & 63u)); }
inline uint ws_wshl(uint a, uint n) { return a << (n & 31u); }
inline int ws_wshl(int a, uint n) { return as_type<int>(as_type<uint>(a) << (n & 31u)); }

// Euclidean division and remainder for a nonzero divisor, as Rust's div_euclid/rem_euclid
inline long ws_rem_euclid(long a, long b) {
    long r = a % b;
    return r < 0 ? (b < 0 ? r - b : r + b) : r;
}
inline long ws_div_euclid(long a, long b) {
    long q = a / b;
    if (a % b < 0) {
        return b > 0 ? q - 1 : q + 1;
    }
    return q;
}
inline ulong ws_rem_euclid(ulong a, ulong b) { return a % b; }
inline ulong ws_div_euclid(ulong a, ulong b) { return a / b; }
inline int ws_rem_euclid(int a, int b) { return int(ws_rem_euclid(long(a), long(b))); }
inline int ws_div_euclid(int a, int b) { return int(ws_div_euclid(long(a), long(b))); }
inline uint ws_rem_euclid(uint a, uint b) { return a % b; }
inline uint ws_div_euclid(uint a, uint b) { return a / b; }

inline uint ws_count_ones(ulong x) { return uint(popcount(x)); }
inline uint ws_count_ones(long x) { return uint(popcount(as_type<ulong>(x))); }
inline uint ws_count_ones(uint x) { return popcount(x); }
inline uint ws_trailing_zeros(ulong x) { return uint(ctz(x)); }
inline uint ws_trailing_zeros(uint x) { return ctz(x); }
inline uint ws_leading_zeros(ulong x) { return uint(clz(x)); }
inline uint ws_leading_zeros(uint x) { return clz(x); }
inline ulong ws_reverse_bits(ulong x) { return reverse_bits(x); }
inline uint ws_reverse_bits(uint x) { return reverse_bits(x); }

inline State ws_load(device const ulong* p) {
    State s;
    for (uint i = 0; i < WS_W; i++) {
        s[i] = p[i];
    }
    return s;
}

inline void ws_store(device ulong* p, thread const State& s) {
    for (uint i = 0; i < WS_W; i++) {
        p[i] = s[i];
    }
}

// shifts by an amount known only at run time mask it to the width, as Rust's release builds do;
// `>>` of a signed value is arithmetic in both languages
inline ulong ws_shl(ulong a, uint n) { return a << (n & 63u); }
inline long ws_shl(long a, uint n) { return as_type<long>(as_type<ulong>(a) << (n & 63u)); }
inline uint ws_shl(uint a, uint n) { return a << (n & 31u); }
inline int ws_shl(int a, uint n) { return as_type<int>(as_type<uint>(a) << (n & 31u)); }
inline ulong ws_shr(ulong a, uint n) { return a >> (n & 63u); }
inline long ws_shr(long a, uint n) { return a >> (n & 63u); }
inline uint ws_shr(uint a, uint n) { return a >> (n & 31u); }
inline int ws_shr(int a, uint n) { return a >> (n & 31u); }

// `[v; N]`
template <typename T, size_t N> inline array<T, N> ws_fill(T v) {
    array<T, N> a;
    for (size_t i = 0; i < N; i++) {
        a[i] = v;
    }
    return a;
}

// arrays compare lexicographically, as Rust's do
template <typename T, size_t N> inline bool ws_eq(thread const array<T, N>& a, thread const array<T, N>& b) {
    for (size_t i = 0; i < N; i++) {
        if (a[i] != b[i]) {
            return false;
        }
    }
    return true;
}
template <typename T, size_t N> inline bool ws_lt(thread const array<T, N>& a, thread const array<T, N>& b) {
    for (size_t i = 0; i < N; i++) {
        if (a[i] != b[i]) {
            return a[i] < b[i];
        }
    }
    return false;
}

// bit counts of a signed value count its two's-complement pattern, as Rust's do
inline uint ws_count_ones(int x) { return popcount(as_type<uint>(x)); }
inline uint ws_trailing_zeros(long x) { return uint(ctz(as_type<ulong>(x))); }
inline uint ws_trailing_zeros(int x) { return ctz(as_type<uint>(x)); }
inline uint ws_leading_zeros(long x) { return uint(clz(as_type<ulong>(x))); }
inline uint ws_leading_zeros(int x) { return clz(as_type<uint>(x)); }
inline long ws_reverse_bits(long x) { return as_type<long>(reverse_bits(as_type<ulong>(x))); }
inline int ws_reverse_bits(int x) { return as_type<int>(reverse_bits(as_type<uint>(x))); }

// Rust's abs wraps at the most negative value in release builds
inline long ws_abs(long a) { return a < 0 ? ws_wneg(a) : a; }
inline int ws_abs(int a) { return a < 0 ? as_type<int>(0u - as_type<uint>(a)) : a; }
