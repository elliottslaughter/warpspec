---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2
vars == <<r1, s2>>
TypeOK == (r1 \in [a : 0..0, b : BOOLEAN]) /\ (s2 \in Seq(0..1)) /\ (Len(s2) <= 1)
Init == (r1 = [a |-> (-1), b |-> FALSE]) /\ (s2 = <<>>)
A1 == UNCHANGED <<r1, s2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ FALSE)
Inv2 == ((s2 = s2) /\ FALSE)
====
