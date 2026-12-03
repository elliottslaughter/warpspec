---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, s2
vars == <<s1, s2>>
LOCAL D1(a1) == (((-1) % 4) # (CHOOSE q1 \in ((-3)..(-1)) : ((q1 < (-3)) \/ (q1 = (-1)))))
TypeOK == (s1 \in Seq((-15)..10)) /\ (Len(s1) <= 2) /\ (s2 \in Seq((-15)..11)) /\ (Len(s2) <= 2)
Bounds == (s1 \in Seq((-3)..(-2))) /\ (Len(s1) <= 2) /\ (s2 \in Seq((-3)..(-1))) /\ (Len(s2) <= 2)
Init == (s1 = <<>>) /\ (s2 = <<(-1)>>)
A1 == D1(2) /\ (s2' = (IF (Len((IF (s2 = <<>>) THEN s2 ELSE Tail(s2))) < 2) THEN Append((IF (s2 = <<>>) THEN s2 ELSE Tail(s2)), 4) ELSE (IF (s2 = <<>>) THEN s2 ELSE Tail(s2)))) /\ UNCHANGED <<s1>>
A2(p) == (2 >= Len(s2)) /\ (s1' = (IF (s1 = <<>>) THEN s1 ELSE Tail(s1))) /\ (s2' = <<4, Len(s2)>>)
A3 == (s1' = (IF ((Len(s2) >= (-4)) => (4 = (-4))) THEN (IF (s2 = <<>>) THEN s2 ELSE Tail(s2)) ELSE SubSeq(s1, 1, (IF (2 <= Len(s1)) THEN 2 ELSE Len(s1))))) /\ (s2' = SelectSeq((IF (Len(<<>>) < 2) THEN Append(<<>>, Len(s1)) ELSE <<>>), D1))
Next == A1 \/ (\E p \in 0..1 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (((-1) <= 1) /\ (((-1) # Len(s2)) /\ (Len(s2) >= 2)))
Inv2 == (4 = Len(s2))
====
