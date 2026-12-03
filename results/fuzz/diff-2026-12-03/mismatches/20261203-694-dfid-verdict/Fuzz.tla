---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
TypeOK == (v1 \in ([tag : {"A"}, n : 0..2] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "B", ok |-> TRUE])
A1 == FALSE /\ UNCHANGED <<v1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (0 < ((-1) + (IF (v1.tag = "A") THEN v1.n ELSE (-2))))
====
