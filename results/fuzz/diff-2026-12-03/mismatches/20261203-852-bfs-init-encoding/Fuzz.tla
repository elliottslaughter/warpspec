---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r2
vars == <<r2>>
TypeOK == (r2 \in [a : 0..0, b : BOOLEAN])
Bounds == (r2 \in [a : 0..0, b : BOOLEAN])
Init == (r2 = [a |-> 0, b |-> FALSE])
A1 == UNCHANGED <<r2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (0 > r2.a)
====
