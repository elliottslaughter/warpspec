---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, s2, i3
vars == <<s1, s2, i3>>
D1(a1) == Len(s2)
TypeOK == (s1 \in Seq(0..1)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-3)..(-2))) /\ (Len(s2) <= 1) /\ (i3 \in (-2)..2)
Bounds == (s1 \in Seq(0..1)) /\ (Len(s1) <= 1) /\ (s2 \in Seq((-3)..(-2))) /\ (Len(s2) <= 1) /\ (i3 \in (-2)..2)
Init == (s1 = <<0>>) /\ (s2 = <<>>) /\ (i3 \in (2..2))
A1(p) == (\A q1 \in ((-3)..(-3)) : (Len(s2) = i3)) /\ (s2' = SubSeq((IF (Len(s2) < 1) THEN Append(s2, Len(s2)) ELSE s2), 1, (IF (1 <= Len((IF (Len(s2) < 1) THEN Append(s2, Len(s2)) ELSE s2))) THEN 1 ELSE Len((IF (Len(s2) < 1) THEN Append(s2, Len(s2)) ELSE s2))))) /\ UNCHANGED <<s1, i3>>
A2 == (Len(s2) < (-2)) /\ (s2' = SubSeq((IF (Len(<<(-2), i3>>) < 1) THEN Append(<<(-2), i3>>, (-1)) ELSE <<(-2), i3>>), 1, (IF (2 <= Len((IF (Len(<<(-2), i3>>) < 1) THEN Append(<<(-2), i3>>, (-1)) ELSE <<(-2), i3>>))) THEN 2 ELSE Len((IF (Len(<<(-2), i3>>) < 1) THEN Append(<<(-2), i3>>, (-1)) ELSE <<(-2), i3>>))))) /\ UNCHANGED <<s1, i3>>
A3 == ((IF (Len(s1) < 1) THEN Append(s1, i3) ELSE s1) = (IF (Len(s1) < 1) THEN Append(s1, 0) ELSE s1)) /\ UNCHANGED <<s1, s2, i3>>
Next == (\E p \in (-1)..0 : A1(p)) \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s1) <= 0)
Inv2 == ((LET q2 == Len(s2) IN Len(s1)) >= ((-3) % 4))
ACon1 == ((IF (s2' = <<>>) THEN (-1) ELSE Head(s2')) = (Len(s1) \div 1))
====
