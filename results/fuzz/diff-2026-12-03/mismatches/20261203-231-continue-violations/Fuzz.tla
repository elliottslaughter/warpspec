---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i2
vars == <<i2>>
TypeOK == (i2 \in 0..0)
Init == (i2 = 0)
A2 == UNCHANGED <<i2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (i2 > i2)
Inv2 == (0 <= ((-1) - i2))
====
