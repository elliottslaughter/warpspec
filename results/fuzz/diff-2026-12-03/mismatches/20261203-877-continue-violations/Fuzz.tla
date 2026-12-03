---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s2
vars == <<s2>>
TypeOK == (s2 \in Seq(0..1)) /\ (Len(s2) <= 2)
Init == (s2 = <<(-1)>>)
A1 == (s2' = s2)
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((CHOOSE q2 \in ((-1)..1) : ((0 = Len(s2)) \/ TRUE)) \in (0..0))
Inv2 == (0 = Len(s2))
====
