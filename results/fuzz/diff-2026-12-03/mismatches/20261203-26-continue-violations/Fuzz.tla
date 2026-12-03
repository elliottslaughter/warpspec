---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
TypeOK == (s1 \in Seq(0..0)) /\ (Len(s1) <= 1)
Init == (s1 = <<0>>)
A3 == UNCHANGED <<s1>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s1) = 0)
Inv2 == (~(Len(s1) = Len(s1)))
====
