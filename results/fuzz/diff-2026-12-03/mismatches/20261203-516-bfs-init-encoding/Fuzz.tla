---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
TypeOK == (r1 \in [a : (-1)..(-1), b : BOOLEAN])
Bounds == (r1 \in [a : (-1)..(-1), b : BOOLEAN])
Init == (r1 = [a |-> (-1), b |-> TRUE])
A1 == UNCHANGED <<r1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (r1.a > 0)
====
