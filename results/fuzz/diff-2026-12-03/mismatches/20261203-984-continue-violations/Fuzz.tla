---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
TypeOK == (v1 \in ([tag : {"A"}, n : (-2)..(-2)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "B", ok |-> TRUE])
A1 == UNCHANGED <<v1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((IF FALSE THEN v1.n ELSE (-1)) = 0)
Inv2 == (v1 # v1)
====
