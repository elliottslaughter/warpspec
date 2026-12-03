---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1
vars == <<b1>>
TypeOK == (b1 \in BOOLEAN)
Init == (b1 \in BOOLEAN)
A1 == UNCHANGED <<b1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((1 \div (-2)) \in ((-1)..(-1)))
====
