---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
TypeOK == (r1 \in [a : 0..0, b : BOOLEAN])
Init == (r1 = [a |-> 0, b |-> TRUE])
A2 == UNCHANGED <<r1>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == ([a |-> 0, b |-> FALSE] = r1)
Inv2 == (r1 # r1)
====
