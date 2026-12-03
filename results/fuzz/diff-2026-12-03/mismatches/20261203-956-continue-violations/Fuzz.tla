---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
TypeOK == (v1 \in ([tag : {"A"}, n : (-1)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "A", n |-> 0])
A1 == UNCHANGED <<v1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (v1.n > 0)
Inv2 == (v1.tag = "B")
====
