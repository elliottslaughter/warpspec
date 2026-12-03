---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f2
vars == <<f2>>
TypeOK == (f2 \in [1..2 -> (-1)..(-1)])
Bounds == (f2 \in [1..2 -> (-1)..(-1)])
Init == (f2 = [q1 \in (1..2) |-> (-1)])
A3 == UNCHANGED <<f2>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (0 < f2[1])
====
