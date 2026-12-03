---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, s3
vars == <<b1, s3>>
TypeOK == (b1 \in BOOLEAN) /\ (s3 \in Seq(0..0)) /\ (Len(s3) <= 2)
Init == (b1 \in BOOLEAN) /\ (s3 = <<>>)
A1 == UNCHANGED <<b1, s3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s3) > 0)
Inv2 == b1
====
