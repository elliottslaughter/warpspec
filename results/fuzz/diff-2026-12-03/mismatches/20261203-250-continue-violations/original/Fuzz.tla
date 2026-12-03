---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, v2, s3
vars == <<f1, v2, s3>>
LOCAL D1(a1) == (2 \div 1)
LOCAL D2(a2) == (IF ((IF (v2.tag = "A") THEN v2.n ELSE 0) < 1) THEN Len(s3) ELSE (a2 + f1[1]))
TypeOK == (f1 \in [1..2 -> (-1)..1]) /\ (v2 \in ([tag : {"A"}, n : (-2)..1] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (s3 \in Seq(0..2)) /\ (Len(s3) <= 2)
Bounds == (f1 \in [1..2 -> (-1)..1]) /\ (v2 \in ([tag : {"A"}, n : (-2)..1] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (s3 \in Seq(0..2)) /\ (Len(s3) <= 2)
Init == (f1 = [q1 \in (1..2) |-> (-1)]) /\ (v2 = [tag |-> "B", ok |-> TRUE]) /\ (s3 = <<0>>)
A1 == (s3 = (IF (Len(s3) < 2) THEN Append(s3, (IF (v2.tag = "A") THEN v2.n ELSE (-1))) ELSE s3)) /\ (v2' = v2) /\ UNCHANGED <<f1, s3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (~(f1 = f1))
Inv2 == (Len(s3) > (IF (v2.tag = "A") THEN v2.n ELSE 1))
====
