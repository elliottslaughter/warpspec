// The counterexample kernels, compiled after the prelude and a lowered model only when a
// search stopped on a failure. The model provides, beside what bfs.metal reads,
//
//   template <typename F> uint traced_successors(thread const State& s, thread F& f);
//
// which calls f.emit(k, t) for each successor t that slot k builds and the CONSTRAINT keeps,
// in the order `successors` emits them, and f.overflow(k) for each build of slot k that left
// the encoding, and returns what `successors` returns (0 is a deadlock). One thread expands one state; the host lays the successors out by parent, so
// the order a level's states are found in is the CPU runner's, whatever order threads run in

/// The number of states a dispatch covers
struct TrArgs {
    ulong n;
};

/// Counts a state's successors
struct TrCount {
    uint kids;

    void emit(uint k, thread const State& t) {
        kids += 1;
    }

    void overflow(uint k) {}
};

/// Writes a state's successors from `at` on, each with its fingerprint, invariant code and
/// slot
struct TrEmit {
    device ulong* out;
    device ulong* fp;
    device uint* code;
    device uint* slot;
    ulong at;

    void emit(uint k, thread const State& t) {
        ws_store(out + at * WS_W, t);
        fp[at] = fingerprint(t);
        code[at] = invariants_hold(t);
        slot[at] = k;
        at += 1;
    }

    void overflow(uint k) {}
};

/// The first slot whose build overflows, in the order `successors` builds them, as the CPU
/// runner's `overflow_action` names it; WS_NO_SLOT when none does
constant uint WS_NO_SLOT = 0xffffffffu;
struct TrOverflow {
    uint first;

    void emit(uint k, thread const State& t) {}

    void overflow(uint k) {
        if (first == WS_NO_SLOT) {
            first = k;
        }
    }
};

/// Per state of `cur`: how many successors it has, and what `successors` would return
kernel void ws_tr_count(
    device const ulong* cur [[buffer(0)]],
    device uint* kids [[buffer(1)]],
    device uint* generated [[buffer(2)]],
    constant TrArgs& a [[buffer(3)]],
    uint tid [[thread_position_in_grid]])
{
    if (ulong(tid) >= a.n) {
        return;
    }
    State s = ws_load(cur + ulong(tid) * WS_W);
    TrCount c;
    c.kids = 0;
    generated[tid] = traced_successors(s, c);
    kids[tid] = c.kids;
}

/// Writes the successors of each state of `cur` from `first[tid]` on, the offsets the counts
/// of ws_tr_count give
kernel void ws_tr_emit(
    device const ulong* cur [[buffer(0)]],
    device const ulong* first [[buffer(1)]],
    device ulong* out [[buffer(2)]],
    device ulong* fp [[buffer(3)]],
    device uint* code [[buffer(4)]],
    device uint* slot [[buffer(5)]],
    constant TrArgs& a [[buffer(6)]],
    uint tid [[thread_position_in_grid]])
{
    if (ulong(tid) >= a.n) {
        return;
    }
    State s = ws_load(cur + ulong(tid) * WS_W);
    TrEmit e;
    e.out = out;
    e.fp = fp;
    e.code = code;
    e.slot = slot;
    e.at = first[tid];
    traced_successors(s, e);
}

/// The fingerprint and invariant code of each state of `cur`, for Init's states
kernel void ws_tr_eval(
    device const ulong* cur [[buffer(0)]],
    device ulong* fp [[buffer(1)]],
    device uint* code [[buffer(2)]],
    constant TrArgs& a [[buffer(3)]],
    uint tid [[thread_position_in_grid]])
{
    if (ulong(tid) >= a.n) {
        return;
    }
    State s = ws_load(cur + ulong(tid) * WS_W);
    fp[tid] = fingerprint(s);
    code[tid] = invariants_hold(s);
}

/// Per state of `cur`: the first slot whose build of a successor overflows the encoding, or
/// WS_NO_SLOT
kernel void ws_tr_overflow(
    device const ulong* cur [[buffer(0)]],
    device uint* slot [[buffer(1)]],
    constant TrArgs& a [[buffer(2)]],
    uint tid [[thread_position_in_grid]])
{
    if (ulong(tid) >= a.n) {
        return;
    }
    State s = ws_load(cur + ulong(tid) * WS_W);
    TrOverflow o;
    o.first = WS_NO_SLOT;
    traced_successors(s, o);
    slot[tid] = o.first;
}
