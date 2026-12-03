---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f2, f3
vars == <<f2, f3>>
TypeOK == (f2 \in [1..2 -> (-1)..(-1)]) /\ (f3 \in [1..1 -> 0..0])
Init == (f2 = [k \in (1..2) |-> (-2)]) /\ (f3 = [k \in (1..1) |-> 0])
A1 == UNCHANGED <<f2, f3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (f2[1] = 0)
Inv2 == (0 > f3[1])
====
