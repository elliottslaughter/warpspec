---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i2
vars == <<i2>>
TypeOK == (i2 \in (-1)..(-1))
Bounds == (i2 \in (-1)..(-1))
Init == (i2 = (-1))
A2 == UNCHANGED <<i2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == ((-3) >= i2)
====
