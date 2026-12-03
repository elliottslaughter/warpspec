---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
TypeOK == (s1 \in Seq(0..0)) /\ (Len(s1) <= 2)
Init == (s1 = <<>>)
A1 == UNCHANGED <<s1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (s1 # s1)
Inv2 == (s1 # s1)
====
