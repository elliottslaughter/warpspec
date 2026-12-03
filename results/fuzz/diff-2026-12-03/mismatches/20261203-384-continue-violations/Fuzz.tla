---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1
vars == <<b1>>
TypeOK == (b1 \in BOOLEAN)
Init == (b1 = TRUE)
A1 == UNCHANGED <<b1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (b1 /\ FALSE)
Inv2 == (b1 /\ FALSE)
====
