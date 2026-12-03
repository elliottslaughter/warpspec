---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
D1(a1) == (<<>> = s1)
TypeOK == (s1 \in Seq(0..0)) /\ (Len(s1) <= 2)
Init == (s1 = <<0>>)
A2 == UNCHANGED <<s1>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == D1(0)
Inv2 == ((s1 = s1) /\ FALSE)
====
