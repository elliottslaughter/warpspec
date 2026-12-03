---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, v2
vars == <<i1, v2>>
TypeOK == (i1 \in 0..0) /\ (v2 \in ([tag : {"A"}, n : 0..0] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (i1 = 0) /\ (v2 = [tag |-> "B", ok |-> TRUE])
A2 == UNCHANGED <<i1, v2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (i1 > i1)
Inv2 == ((-1) # (IF FALSE THEN v2.n ELSE (-1)))
====
