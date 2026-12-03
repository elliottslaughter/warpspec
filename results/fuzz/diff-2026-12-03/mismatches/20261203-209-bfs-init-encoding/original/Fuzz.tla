---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2, i3
vars == <<r1, s2, i3>>
LOCAL D1(a1) == (2 = 2)
TypeOK == (r1 \in [a : (-15)..10, b : BOOLEAN]) /\ (s2 \in Seq((-14)..11)) /\ (Len(s2) <= 1) /\ (i3 \in (-14)..14)
Bounds == (r1 \in [a : (-3)..(-2), b : BOOLEAN]) /\ (s2 \in Seq((-2)..(-1))) /\ (Len(s2) <= 1) /\ (i3 \in (-2)..2)
Init == (r1 = [a |-> (-3), b |-> FALSE]) /\ (s2 = <<>>) /\ (i3 = 2)
A1(p) == (p # r1.a) /\ ((IF (3 <= r1.a) THEN s2 ELSE <<(-1)>>) = s2) /\ (s2' = (IF ((Len((IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2)) + Len((IF (s2 = <<>>) THEN s2 ELSE Tail(s2)))) <= 1) THEN ((IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2) \o (IF (s2 = <<>>) THEN s2 ELSE Tail(s2))) ELSE (IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2))) /\ UNCHANGED <<r1, i3>>
A2(p) == (r1' = [r1 EXCEPT !.b = (Len(s2) <= (-2))]) /\ (i3' \in ((3 \div 3)..((3 \div 3) + 1))) /\ UNCHANGED <<s2>>
A3 == (r1' = [r1 EXCEPT !.a = r1.a]) /\ (s2' = SelectSeq((IF (Len(s2) < 1) THEN Append(s2, i3) ELSE s2), D1)) /\ (i3' = ((-1) \div 2))
Next == (\E p \in 0..1 : A1(p)) \/ (\E p \in (-1)..2 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((-1) = Len(s2))
Inv2 == (4 < i3)
====
