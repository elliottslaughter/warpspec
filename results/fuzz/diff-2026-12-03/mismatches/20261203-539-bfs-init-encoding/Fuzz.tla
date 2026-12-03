---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
TypeOK == (i1 \in (-1)..(-1))
Bounds == (i1 \in (-1)..(-1))
Init == (i1 = (-1))
A3 == UNCHANGED <<i1>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (i1 < (-1))
====
