---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
TypeOK == (i1 \in 0..0)
Init == (i1 = (-1))
A1 == (i1' = (i1 \div (-2)))
Next == A1
Spec == Init /\ [][Next]_vars
====
