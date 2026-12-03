---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s2
vars == <<s2>>
TypeOK == (s2 \in Seq(0..0)) /\ (Len(s2) <= 1)
Init == (s2 = <<>>)
A1 == UNCHANGED <<s2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (FALSE /\ (s2 = s2))
Inv2 == (0 # Len(s2))
====
