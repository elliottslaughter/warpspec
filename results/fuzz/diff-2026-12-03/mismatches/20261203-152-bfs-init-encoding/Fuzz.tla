---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i2
vars == <<i2>>
TypeOK == (i2 \in 0..0)
Bounds == (i2 \in 0..0)
Init == (i2 = 0)
A3 == UNCHANGED <<i2>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (i2 > 0)
====
