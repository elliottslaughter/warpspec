---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i3
vars == <<i3>>
TypeOK == (i3 \in 0..0)
Bounds == (i3 \in 0..0)
Init == (i3 = 0)
A3 == UNCHANGED <<i3>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (0 < i3)
====
