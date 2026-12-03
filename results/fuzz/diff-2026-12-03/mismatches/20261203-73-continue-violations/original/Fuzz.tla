---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, s2, b3
vars == <<s1, s2, b3>>
LOCAL D1(a1) == ((\E q1 \in (0..3) : (Len(s1) > Len(s2))) /\ (2 < 3))
D2(a2) == a2
TypeOK == (s1 \in Seq((-12)..13)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-15)..11)) /\ (Len(s2) <= 1) /\ (b3 \in BOOLEAN)
Bounds == (s1 \in Seq(0..1)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-3)..(-1))) /\ (Len(s2) <= 1) /\ (b3 \in BOOLEAN)
Init == (s1 = <<>>) /\ (s2 = <<(-1)>>) /\ (b3 = TRUE)
A1 == (\A q2 \in (DOMAIN s1) : (q2 > 1)) /\ ((-2) \in ((-1)..1)) /\ (s1' = (IF (Len((IF (Len(s1) < 1) THEN Append(s1, (-2)) ELSE s1)) < 1) THEN Append((IF (Len(s1) < 1) THEN Append(s1, (-2)) ELSE s1), ((-2) \div (-2))) ELSE (IF (Len(s1) < 1) THEN Append(s1, (-2)) ELSE s1))) /\ (s2' = SubSeq(s2, 1, (IF (1 <= Len(s2)) THEN 1 ELSE Len(s2)))) /\ (b3' = (Len(s2) > (-(-3))))
A2 == (s1' = s2) /\ (s2' = (IF (\E q3 \in ((-1)..1) : (q3 <= q3)) THEN SelectSeq(s1, D1) ELSE SelectSeq(s1, D1))) /\ (b3' = (Len(s2) > (-2)))
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((s2 = s2) /\ (4 < 1))
Inv2 == ((s2 = s2) /\ D1(D2(2)))
====
