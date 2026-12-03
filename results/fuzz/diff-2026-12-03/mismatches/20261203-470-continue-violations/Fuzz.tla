---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i2
vars == <<i2>>
D1(a1) == FALSE
TypeOK == (i2 \in 0..0)
Init == (i2 = (-1))
A1 == UNCHANGED <<i2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == D1(i2)
Inv2 == (0 = i2)
====
