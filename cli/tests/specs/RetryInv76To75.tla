---- MODULE RetryInv76To75 ----
\* CheckSeq overflows the encoding at n = 21 (exit 76), with s a sparse set too wide for a bitset.
\* Held as handles, s makes t handles too, Take does not generate over them, b loses its enum and
\* StepB overflows at depth 1, so the retry is not kept and the first overflow stands. TLC finds no
\* error: 410 distinct states, 893 generated, depth 44
EXTENDS Naturals, Sequences
CONSTANTS OK
VARIABLES x, n, b, s, t
Init == x = 0 /\ n = 0 /\ b = 0 /\ s = {} /\ t = {}
Grow == /\ b = 0 /\ s = {}
        /\ \/ s' = s \cup {<<x, 0>>}
           \/ s' = s \cup {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, n, b, t>>
CopyT == b = 0 /\ t = {} /\ t' = s /\ UNCHANGED <<x, n, b, s>>
StepB == b = 0 /\ b' = OK /\ UNCHANGED <<x, n, s, t>>
Take == b = OK /\ \E <<d, v>> \in t : v = 0 /\ t' = t \ {<<d, v>>} /\ UNCHANGED <<x, n, b, s>>
Inc == n < 40 /\ n' = n + 1 /\ UNCHANGED <<x, b, s, t>>
Next == Grow \/ CopyT \/ StepB \/ Take \/ Inc
Inv == x \in 0..2499 /\ n \in 0..40 /\ t \subseteq ((0..4999) \X {0})
CheckSeq == Len([j \in 1..n |-> j]) = n
====
