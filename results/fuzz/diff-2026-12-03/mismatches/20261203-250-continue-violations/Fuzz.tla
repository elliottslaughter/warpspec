---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, s3
vars == <<f1, s3>>
TypeOK == (f1 \in [1..2 -> 0..0]) /\ (s3 \in Seq(0..0)) /\ (Len(s3) <= 2)
Init == (f1 = [k \in (1..2) |-> 0]) /\ (s3 = <<>>)
A1 == UNCHANGED <<f1, s3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (~(f1 = f1))
Inv2 == (Len(s3) > 0)
====
