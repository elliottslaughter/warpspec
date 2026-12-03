---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
TypeOK == (f1 \in [1..2 -> (-2)..(-2)])
Bounds == (f1 \in [1..2 -> (-2)..(-2)])
Init == (f1 = [q1 \in (1..2) |-> (-2)])
A3 == UNCHANGED <<f1>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (0 <= f1[1])
====
