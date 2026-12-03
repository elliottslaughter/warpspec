---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s3
vars == <<r1, s3>>
TypeOK == (r1 \in [a : (-1)..(-1), b : BOOLEAN]) /\ (s3 \in Seq(0..0)) /\ (Len(s3) <= 2)
Init == (r1 = [a |-> 0, b |-> TRUE]) /\ (s3 = <<>>)
A1 == UNCHANGED <<r1, s3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (0 > Len(s3))
Inv2 == ([a |-> 0, b |-> FALSE] = r1)
====
