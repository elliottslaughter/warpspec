// A BFS over a lowered model with TLC's counts: distinct states (by the model's
// fingerprint), states generated (Init's plus every successor Next generates) and depth.
// Stops at the first invariant violation, encoding error or deadlock, in a fixed order

// the MSL shim's address-space qualifiers are names the standard library uses (std::thread),
// and the model above is the last code that needs them
#undef thread
#undef device
#undef constant
#include <cstdio>
#include <unordered_set>
#include <vector>

struct HostSink {
    std::vector<State>* out;
    unsigned long long gen = 0;
    bool ovf = false;
    void generated() { gen++; }
    void emit(const State& s) { out->push_back(s); }
    void overflow() { ovf = true; }
};

static void finish(unsigned long long distinct, unsigned long long gen, unsigned long long depth, const char* stop, unsigned long long code) {
    printf("{\"distinct\":%llu,\"generated\":%llu,\"depth\":%llu,\"stop\":\"%s\",\"code\":%llu}\n", distinct, gen, depth, stop, code);
}

int main() {
    std::unordered_set<unsigned long long> seen;
    std::vector<State> cur, next, succ;
    unsigned long long gen = WS_INIT_GENERATED, depth = 0;
    for (unsigned long long i = 0; i < WS_NINIT; i++) {
        State s;
        for (unsigned w = 0; w < WS_W; w++) {
            s[w] = ws_init_words[i * WS_W + w];
        }
        if (!seen.insert((unsigned long long)fingerprint(s)).second) {
            continue;
        }
        unsigned long long c = invariants_hold(s);
        if (c != 0) {
            finish(seen.size(), gen, 1, "invariant", c);
            return 0;
        }
        cur.push_back(s);
    }
    if (!cur.empty()) {
        depth = 1;
    }
    while (!cur.empty()) {
        next.clear();
        for (auto& s : cur) {
            succ.clear();
            HostSink k{&succ};
            unsigned long long n = successors(s, k);
            gen += k.gen;
            if (k.ovf) {
                finish(seen.size(), gen, depth, "encoding", 0);
                return 0;
            }
            if (n == 0 && CHECK_DEADLOCK) {
                finish(seen.size(), gen, depth, "deadlock", 0);
                return 0;
            }
            for (auto& t : succ) {
                if (!seen.insert((unsigned long long)fingerprint(t)).second) {
                    continue;
                }
                unsigned long long c = invariants_hold(t);
                if (c != 0) {
                    finish(seen.size(), gen, depth + 1, "invariant", c);
                    return 0;
                }
                next.push_back(t);
            }
        }
        if (!next.empty()) {
            depth++;
        }
        cur.swap(next);
    }
    finish(seen.size(), gen, depth, "none", 0);
    return 0;
}
