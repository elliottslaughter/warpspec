---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, s2
vars == <<i1, s2>>
LOCAL D1(a1) == i1
LOCAL D2(a2) == (IF (Len(s2) <= 2) THEN (CHOOSE q1 \in ((-2)..(-1)) : ((1 > i1) \/ (q1 = (-1)))) ELSE 2)
TypeOK == (i1 \in (-14)..14) /\ (s2 \in Seq((-14)..11)) /\ (Len(s2) <= 2)
Bounds == (i1 \in (-2)..2) /\ (s2 \in Seq((-2)..(-1))) /\ (Len(s2) <= 2)
Init == (i1 = (-1)) /\ (s2 = <<>>)
A1 == (i1' = ((Len(s2) * (-2)) + (IF (Len(s2) >= 2) THEN s2[2] ELSE (-3)))) /\ (s2' = (IF (Len(<<4, (-3)>>) < 2) THEN Append(<<4, (-3)>>, ((-4) - 0)) ELSE <<4, (-3)>>))
A2 == (<<i1>> = (IF (Len(s2) < 2) THEN Append(s2, Len(s2)) ELSE s2)) /\ (i1' = D2(i1)) /\ (s2' = (IF (Len(s2) >= Len(s2)) THEN (IF ((Len(s2) + Len(s2)) <= 2) THEN (s2 \o s2) ELSE s2) ELSE (IF (<<4, i1>> = <<>>) THEN <<4, i1>> ELSE Tail(<<4, i1>>))))
A3 == (i1 # i1) /\ UNCHANGED <<i1, s2>>
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((<<i1, i1>> = <<>>) \/ (i1 = (-1)))
Inv2 == (i1 < ((-3) \div 3))
====
