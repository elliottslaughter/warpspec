/* A BFS over a model lowered to C (warpspec-lir's Dialect::C) through its entry points, with
   TLC's counts: distinct states (by the model's fingerprint), states generated (Init's plus
   every successor Next generates) and depth. Stops at the first invariant violation, encoding
   error or deadlock, in bfs.h's order, and prints the same JSON line.

   With WS_CHECK_TRACE defined, every expanded state's ws_traced_successors must give its kept
   successors in order, one call per slot that built any: each kept successor is either the
   next traced state or a further copy of the last one. The includer defines WS_NINIT,
   WS_INIT_GENERATED and ws_init_words after the model */
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    uint64_t *w;
    size_t len;
    size_t cap;
} bfs_vec;

static void bfs_push(bfs_vec *v, const uint64_t *t) {
    if (v->len == v->cap) {
        v->cap = v->cap ? v->cap * 2 : 1024;
        v->w = (uint64_t *)realloc(v->w, v->cap * WS_WORDS * sizeof(uint64_t));
        if (!v->w) {
            abort();
        }
    }
    memcpy(v->w + v->len * WS_WORDS, t, WS_WORDS * sizeof(uint64_t));
    v->len++;
}

static const uint64_t *bfs_at(const bfs_vec *v, size_t i) { return v->w + i * WS_WORDS; }

static void bfs_emit(void *user, const uint64_t *t) { bfs_push((bfs_vec *)user, t); }

/* fingerprints seen: open addressing over nonzero keys, with 0 kept aside */
typedef struct {
    uint64_t *slot;
    size_t mask;
    size_t len;
    bool zero;
} bfs_set;

static size_t bfs_mix(uint64_t x) {
    x ^= x >> 31;
    x *= 0x7fb5d329728ea185ull;
    x ^= x >> 27;
    x *= 0x81dadef4bc2dd44dull;
    x ^= x >> 33;
    return (size_t)x;
}

static void bfs_put(bfs_set *s, uint64_t fp) {
    size_t i = bfs_mix(fp) & s->mask;
    while (s->slot[i] != 0) {
        i = (i + 1) & s->mask;
    }
    s->slot[i] = fp;
}

static bool bfs_insert(bfs_set *s, uint64_t fp) {
    size_t i;
    if (fp == 0) {
        if (s->zero) {
            return false;
        }
        s->zero = true;
        s->len++;
        return true;
    }
    if ((s->len + 1) * 2 > s->mask + 1) {
        uint64_t *old = s->slot;
        size_t n = s->mask + 1, k;
        s->mask = n * 2 - 1;
        s->slot = (uint64_t *)calloc(n * 2, sizeof(uint64_t));
        if (!s->slot) {
            abort();
        }
        for (k = 0; k < n; k++) {
            if (old[k] != 0) {
                bfs_put(s, old[k]);
            }
        }
        free(old);
    }
    i = bfs_mix(fp) & s->mask;
    while (s->slot[i] != 0) {
        if (s->slot[i] == fp) {
            return false;
        }
        i = (i + 1) & s->mask;
    }
    s->slot[i] = fp;
    s->len++;
    return true;
}

static int bfs_finish(size_t distinct, uint64_t gen, uint64_t depth, const char *stop, uint64_t code) {
    printf("{\"distinct\":%llu,\"generated\":%llu,\"depth\":%llu,\"stop\":\"%s\",\"code\":%llu}\n",
           (unsigned long long)distinct, (unsigned long long)gen, (unsigned long long)depth, stop,
           (unsigned long long)code);
    return 0;
}

#ifdef WS_CHECK_TRACE
static bool bfs_same(const uint64_t *a, const uint64_t *b) { return memcmp(a, b, WS_WORDS * sizeof(uint64_t)) == 0; }

static void bfs_traced(void *user, uint32_t slot, const uint64_t *t) {
    (void)slot;
    bfs_push((bfs_vec *)user, t);
}

static void bfs_check_trace(const uint64_t *s, const bfs_vec *kept, bfs_vec *traced) {
    size_t j, ti = 0;
    traced->len = 0;
    ws_traced_successors(s, bfs_traced, traced);
    for (j = 0; j < kept->len; j++) {
        const uint64_t *k = bfs_at(kept, j);
        if (ti < traced->len && bfs_same(k, bfs_at(traced, ti))) {
            ti++;
        } else if (ti == 0 || !bfs_same(k, bfs_at(traced, ti - 1))) {
            fprintf(stderr, "traced successors differ from the kept ones at kept %zu\n", j);
            exit(2);
        }
    }
    if (ti != traced->len) {
        fprintf(stderr, "%zu traced successors, %zu matched\n", traced->len, ti);
        exit(2);
    }
}
#endif

int main(void) {
    bfs_set seen;
    bfs_vec cur, next, succ, traced;
    uint64_t gen = WS_INIT_GENERATED, depth = 0;
    size_t i;
    seen.mask = 1023;
    seen.len = 0;
    seen.zero = false;
    seen.slot = (uint64_t *)calloc(seen.mask + 1, sizeof(uint64_t));
    cur.w = next.w = succ.w = traced.w = NULL;
    cur.len = next.len = succ.len = traced.len = 0;
    cur.cap = next.cap = succ.cap = traced.cap = 0;
    (void)traced;
    for (i = 0; i < WS_NINIT; i++) {
        const uint64_t *s = ws_init_words + i * WS_WORDS;
        uint32_t c;
        if (!bfs_insert(&seen, ws_fingerprint(s))) {
            continue;
        }
        c = ws_invariants_hold(s);
        if (c != 0) {
            return bfs_finish(seen.len, gen, 1, "invariant", c);
        }
        bfs_push(&cur, s);
    }
    if (cur.len != 0) {
        depth = 1;
    }
    while (cur.len != 0) {
        bfs_vec swap;
        next.len = 0;
        for (i = 0; i < cur.len; i++) {
            const uint64_t *s = bfs_at(&cur, i);
            ws_sink k;
            uint32_t n;
            size_t j;
            succ.len = 0;
            k.emit = bfs_emit;
            k.user = &succ;
            k.generated = 0;
            k.kept = 0;
            k.overflow = 0;
            n = ws_successors(s, &k);
            gen += k.generated;
            if (k.overflow) {
                return bfs_finish(seen.len, gen, depth, "encoding", 0);
            }
            if (n == 0 && ws_check_deadlock) {
                return bfs_finish(seen.len, gen, depth, "deadlock", 0);
            }
            if (k.kept != succ.len) {
                fprintf(stderr, "the sink kept %llu, emit was called %zu times\n", (unsigned long long)k.kept, succ.len);
                return 2;
            }
#ifdef WS_CHECK_TRACE
            bfs_check_trace(s, &succ, &traced);
#endif
            for (j = 0; j < succ.len; j++) {
                const uint64_t *t = bfs_at(&succ, j);
                uint32_t c;
                if (!bfs_insert(&seen, ws_fingerprint(t))) {
                    continue;
                }
                c = ws_invariants_hold(t);
                if (c != 0) {
                    return bfs_finish(seen.len, gen, depth + 1, "invariant", c);
                }
                bfs_push(&next, t);
            }
        }
        if (next.len != 0) {
            depth++;
        }
        swap = cur;
        cur = next;
        next = swap;
    }
    return bfs_finish(seen.len, gen, depth, "none", 0);
}
