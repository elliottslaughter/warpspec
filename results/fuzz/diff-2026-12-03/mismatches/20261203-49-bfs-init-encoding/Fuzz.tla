---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r3
vars == <<r3>>
TypeOK == (r3 \in [a : 0..0, b : BOOLEAN])
Bounds == (r3 \in [a : 0..0, b : BOOLEAN])
Init == (r3 = [a |-> 0, b |-> FALSE])
A1 == UNCHANGED <<r3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (r3.a <= (-1))
====
