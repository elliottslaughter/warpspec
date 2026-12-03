---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
TypeOK == (r1 \in [a : (-2)..(-2), b : BOOLEAN])
Init == (r1 = [a |-> 0, b |-> FALSE])
A2 == UNCHANGED <<r1>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ FALSE)
Inv2 == ([r1 EXCEPT !.a = 1] = r1)
====
