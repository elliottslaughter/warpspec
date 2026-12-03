---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
TypeOK == (f1 \in [1..1 -> (-1)..(-1)])
Bounds == (f1 \in [1..1 -> (-1)..(-1)])
Init == (f1 = [k \in (1..1) |-> (-1)])
A2 == UNCHANGED <<f1>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (f1[1] > 0)
====
