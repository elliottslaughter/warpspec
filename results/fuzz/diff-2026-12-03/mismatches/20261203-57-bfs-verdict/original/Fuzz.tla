---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, f2, s3
vars == <<s1, f2, s3>>
LOCAL D1(a1) == ((IF (s1 = <<>>) THEN (-1) ELSE Head(s1)) \div (-2))
D2(a2) == ((IF (Len(s3) >= 2) THEN s3[2] ELSE 3) \in (0..1))
TypeOK == (s1 \in Seq((-14)..12)) /\ (Len(s1) <= 2) /\ (f2 \in [1..2 -> (-14)..12]) /\ (s3 \in Seq((-14)..13)) /\ (Len(s3) <= 2)
Bounds == (s1 \in Seq((-2)..0)) /\ (Len(s1) <= 2) /\ (f2 \in [1..2 -> (-2)..0]) /\ (s3 \in Seq((-2)..1)) /\ (Len(s3) <= 2)
Init == (s1 = <<(-2)>>) /\ (f2 = [[k \in (1..2) |-> (-1)] EXCEPT ![2] = (-1)]) /\ (s3 = <<1>>)
A1(p) == (s1' = (IF (Len((IF ((Len(<<>>) + Len(s1)) <= 2) THEN (<<>> \o s1) ELSE <<>>)) < 2) THEN Append((IF ((Len(<<>>) + Len(s1)) <= 2) THEN (<<>> \o s1) ELSE <<>>), D1(f2[1])) ELSE (IF ((Len(<<>>) + Len(s1)) <= 2) THEN (<<>> \o s1) ELSE <<>>))) /\ (s3' = (IF (Len(s1) <= (-2)) THEN s3 ELSE SubSeq(s3, 1, (IF (1 <= Len(s3)) THEN 1 ELSE Len(s3))))) /\ UNCHANGED <<f2>>
A2 == (s1' = SelectSeq((IF ((Len(s3) + Len(s3)) <= 2) THEN (s3 \o s3) ELSE s3), D2)) /\ UNCHANGED <<f2, s3>>
Next == (\E p \in (-1)..0 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s1) # 4)
Inv2 == (\A q1 \in (DOMAIN s1) : (s1[q1] < (IF (s3 = <<>>) THEN 1 ELSE Head(s3))))
====
