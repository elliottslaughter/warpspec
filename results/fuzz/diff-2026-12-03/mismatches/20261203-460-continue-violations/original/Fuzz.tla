---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2, s3
vars == <<r1, s2, s3>>
LOCAL D1(a1) == (IF (s2 = <<>>) THEN 0 ELSE Head(s2))
TypeOK == (r1 \in [a : (-3)..(-1), b : BOOLEAN]) /\ (s2 \in Seq(0..3)) /\ (Len(s2) <= 2) /\ (s3 \in Seq((-3)..0)) /\ (Len(s3) <= 2)
Bounds == (r1 \in [a : (-3)..(-1), b : BOOLEAN]) /\ (s2 \in Seq(0..3)) /\ (Len(s2) <= 2) /\ (s3 \in Seq((-3)..0)) /\ (Len(s3) <= 2)
Init == (r1 = [a |-> (-3), b |-> TRUE]) /\ (s2 = <<>>) /\ (s3 = <<(-2)>>)
A1 == ((IF (s2 = <<>>) THEN 4 ELSE Head(s2)) <= (IF (s3 = <<>>) THEN (-1) ELSE Head(s3))) /\ (s2' = (IF (Len((IF r1.b THEN s2 ELSE s2)) < 2) THEN Append((IF r1.b THEN s2 ELSE s2), (-4)) ELSE (IF r1.b THEN s2 ELSE s2))) /\ UNCHANGED <<r1, s3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((r1.a > Len(s3)) /\ (4 = (-1)))
Inv2 == ([a |-> (-4), b |-> (3 > (-1))] = [r1 EXCEPT !.b = (0 = Len(s3))])
====
