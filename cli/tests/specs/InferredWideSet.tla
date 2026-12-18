---- MODULE InferredWideSet ----
\* s has no invariant type, so its type is inferred from Init and the values Next stores into it.
\* Grow stores up to 5,000 records, more than a bitset holds, so s packs as a sparse set over the
\* records listed so far; Bump then derives records whose b the listing never held. TLC finds no
\* error; a sparse set over that listing stopped the run with an encoding overflow at Bump. Grow
\* writes `s \cup {...}` where `s = {}` holds, as the generator writes a far smaller model for it
EXTENDS Naturals
VARIABLES x, s
Init == x = 0 /\ s = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {[a |-> x, b |-> 0]}
           \/ s' = s \cup {[a |-> x + 2500, b |-> 0]}
        /\ UNCHANGED x
Bump == /\ \E m \in s : /\ m.b < 2
                        /\ s' = s \cup {[a |-> m.a, b |-> m.b + 1]}
        /\ UNCHANGED x
Next == Grow \/ Bump
Inv == x \in 0..2499
====
