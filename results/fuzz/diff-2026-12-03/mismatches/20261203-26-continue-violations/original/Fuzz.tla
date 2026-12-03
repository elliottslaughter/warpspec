---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, s2, b3
vars == <<s1, s2, b3>>
LOCAL D1(a1) == ((IF (s1 = <<>>) THEN 3 ELSE Head(s1)) * 1)
LOCAL D2(a2) == (-4)
LOCAL D3(a3) == ((a3 >= Len(s1)) /\ (2 > a3))
TypeOK == (s1 \in Seq((-13)..14)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-14)..11)) /\ (Len(s2) <= 1) /\ (b3 \in BOOLEAN)
Bounds == (s1 \in Seq((-1)..2)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-2)..(-1))) /\ (Len(s2) <= 1) /\ (b3 \in BOOLEAN)
Init == (s1 = <<(-1)>>) /\ (s2 = <<>>) /\ (b3 = TRUE)
A1(p) == (p >= (Len(s2) - p)) /\ (b3' = ((IF ((Len(<<4, 0>>) + Len(s1)) <= 1) THEN (<<4, 0>> \o s1) ELSE <<4, 0>>) # (IF b3 THEN s2 ELSE <<Len(s1)>>))) /\ UNCHANGED <<s1, s2>>
A2(p) == (s1' = (IF (Len((IF (s1 = <<>>) THEN s1 ELSE Tail(s1))) < 1) THEN Append((IF (s1 = <<>>) THEN s1 ELSE Tail(s1)), p) ELSE (IF (s1 = <<>>) THEN s1 ELSE Tail(s1)))) /\ (s2' = SelectSeq(s1, D3)) /\ (b3' \in BOOLEAN)
A3 == (b3' = ((2 \div 1) = 2)) /\ UNCHANGED <<s1, s2>>
Next == (\E p \in (-1)..1 : A1(p)) \/ (\E p \in (-1)..2 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (((-3) = (-4)) /\ (\A q1 \in ((-1)..1) : (Len(s1) = Len(s2))))
Inv2 == (~(Len(s1) = Len(s1)))
ACon1 == ((s2 = s2') /\ (s1' = s1))
====
