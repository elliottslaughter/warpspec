---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
TypeOK == (i1 \in (-2)..(-2))
Bounds == (i1 \in (-2)..(-2))
Init == (i1 = (-2))
A1 == UNCHANGED <<i1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (i1 >= 0)
====
