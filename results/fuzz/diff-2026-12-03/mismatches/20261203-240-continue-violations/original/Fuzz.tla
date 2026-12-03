---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
LOCAL D1(a1) == ((-3) + (-2))
LOCAL D2(a2) == (IF (Len(s1) >= 1) THEN s1[1] ELSE 4)
D3(a3) == (a3 <= (-4))
TypeOK == (s1 \in Seq((-12)..15)) /\ (Len(s1) <= 2)
Bounds == (s1 \in Seq(0..3)) /\ (Len(s1) <= 2)
Init == (s1 = <<>>)
A1 == ((IF ((-3) < Len(s1)) THEN <<3, 1>> ELSE s1) # s1) /\ UNCHANGED <<s1>>
A2 == (s1' = (IF (Len((IF (<<3>> = <<>>) THEN <<3>> ELSE Tail(<<3>>))) < 2) THEN Append((IF (<<3>> = <<>>) THEN <<3>> ELSE Tail(<<3>>)), 0) ELSE (IF (<<3>> = <<>>) THEN <<3>> ELSE Tail(<<3>>))))
A3 == ((0 < 3) /\ (s1 = s1)) /\ ((Len(s1) - Len(s1)) > (IF (Len(s1) >= Len(s1)) THEN 1 ELSE 3)) /\ (s1' = (IF (SelectSeq(s1, D3) = <<>>) THEN SelectSeq(s1, D3) ELSE Tail(SelectSeq(s1, D3))))
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (3 < Len(s1))
Inv2 == ((IF (s1 = <<>>) THEN (-4) ELSE Head(s1)) = Len(s1))
Con1 == ((s1 = s1) /\ (1 \in ((-1)..1)))
====
