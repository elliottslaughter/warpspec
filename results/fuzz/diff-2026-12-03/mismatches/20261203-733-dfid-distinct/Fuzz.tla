---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i3
vars == <<i3>>
TypeOK == (i3 \in 0..0)
Init == (i3 = 0)
A2 == (i3' \in (((-3) \div (-2))..1))
Next == A2
Spec == Init /\ [][Next]_vars
====
