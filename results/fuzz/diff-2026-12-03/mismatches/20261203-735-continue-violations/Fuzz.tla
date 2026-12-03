---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v2
vars == <<v2>>
TypeOK == (v2 \in ([tag : {"A"}, n : 0..0] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v2 = [tag |-> "B", ok |-> FALSE])
A2 == UNCHANGED <<v2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == ((IF FALSE THEN v2.n ELSE 0) < 0)
Inv2 == (0 < (IF FALSE THEN v2.n ELSE 0))
====
