---- MODULE KeyTypedWideSet ----
\* box has no `box \in S` conjunct, so its type is inferred from Init, but the invariant types
\* each key's set as a subset of 10,000 pairs, too many for a bitset: those sets are sparse sets
\* the invariant bounds, which need no widening, so box stays packed
EXTENDS Naturals
VARIABLES box, n
S == (0..99) \X (0..99)
Init == box = [k \in {10, 20} |-> {}] /\ n = 0
Next == /\ n < 3
        /\ n' = n + 1
        /\ \E k \in {10, 20} : box' = [box EXCEPT ![k] = @ \cup {<<n, 2 * n>>}]
Inv == /\ box[10] \subseteq S
       /\ box[20] \subseteq S
       /\ n \in 0..3
====
