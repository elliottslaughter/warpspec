---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s2
vars == <<s2>>
TypeOK == (s2 \in Seq((-1)..(-1))) /\ (Len(s2) <= 1)
Init == (s2 = <<>>)
A2 == UNCHANGED <<s2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == ((s2 = s2) /\ FALSE)
Inv2 == ((s2 = s2) /\ FALSE)
====
