---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s2
vars == <<s2>>
TypeOK == (s2 \in Seq((-1)..(-1))) /\ (Len(s2) <= 2)
Init == (s2 = <<0>>)
A2 == UNCHANGED <<s2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s2) >= 2)
Inv2 == (0 = Len(s2))
====
