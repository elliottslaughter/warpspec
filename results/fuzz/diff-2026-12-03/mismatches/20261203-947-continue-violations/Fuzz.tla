---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, b2
vars == <<v1, b2>>
TypeOK == (v1 \in ([tag : {"A"}, n : 0..0] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (b2 \in BOOLEAN)
Init == (v1 = [tag |-> "A", n |-> 0]) /\ (b2 \in BOOLEAN)
A2 == UNCHANGED <<v1, b2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (0 # v1.n)
Inv2 == b2
====
