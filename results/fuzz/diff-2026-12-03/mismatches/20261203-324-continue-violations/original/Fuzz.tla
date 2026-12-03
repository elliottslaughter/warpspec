---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, s2, s3
vars == <<b1, s2, s3>>
LOCAL D1(a1) == Len(s3)
D2(a2) == (a2 # Len(s3))
TypeOK == (b1 \in BOOLEAN) /\ (s2 \in Seq((-15)..10)) /\ (Len(s2) <= 2) /\ (s3 \in Seq((-13)..14)) /\ (Len(s3) <= 2)
Bounds == (b1 \in BOOLEAN) /\ (s2 \in Seq((-3)..(-2))) /\ (Len(s2) <= 2) /\ (s3 \in Seq((-1)..2)) /\ (Len(s3) <= 2)
Init == (b1 \in BOOLEAN) /\ (s2 = <<>>) /\ (s3 = <<0>>)
A1 == ((-3) > 4) /\ (b1' = (3 > ((-4) - Len(s2)))) /\ (s2' = s3) /\ (s3' = (IF (Len(s3) < 2) THEN Append(s3, Len(s2)) ELSE s3))
A2(p) == (\A q1 \in ((-2)..0) : ((-4) < (-4))) /\ (~(0 <= 2)) /\ (s2' = SelectSeq((IF (Len(<<Len(s2)>>) < 2) THEN Append(<<Len(s2)>>, 4) ELSE <<Len(s2)>>), D2)) /\ (s3' = (IF (0 = 0) THEN SubSeq(s3, 1, (IF (0 <= Len(s3)) THEN 0 ELSE Len(s3))) ELSE s3)) /\ UNCHANGED <<b1>>
A3(p) == (b1' = D2(2)) /\ (s2' = SubSeq(SelectSeq(s2, D2), 1, (IF (1 <= Len(SelectSeq(s2, D2))) THEN 1 ELSE Len(SelectSeq(s2, D2))))) /\ (s3' = (IF (Len((IF ((Len(<<3>>) + Len(s3)) <= 2) THEN (<<3>> \o s3) ELSE <<3>>)) < 2) THEN Append((IF ((Len(<<3>>) + Len(s3)) <= 2) THEN (<<3>> \o s3) ELSE <<3>>), (1 % 3)) ELSE (IF ((Len(<<3>>) + Len(s3)) <= 2) THEN (<<3>> \o s3) ELSE <<3>>)))
Next == A1 \/ (\E p \in (-1)..0 : A2(p)) \/ (\E p \in 0..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s3) > (IF (Len(s2) >= 1) THEN s2[1] ELSE 4))
Inv2 == b1
====
