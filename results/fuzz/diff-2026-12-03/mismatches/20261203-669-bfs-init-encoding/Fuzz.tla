---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f2
vars == <<f2>>
TypeOK == (f2 \in [1..2 -> (-3)..(-3)])
Bounds == (f2 \in [1..2 -> (-3)..(-3)])
Init == (f2 = [k \in (1..2) |-> (-3)])
A1 == UNCHANGED <<f2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (f2[1] >= 0)
====
