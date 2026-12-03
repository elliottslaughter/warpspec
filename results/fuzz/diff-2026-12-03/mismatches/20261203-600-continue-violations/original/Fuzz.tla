---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, s2, i3
vars == <<i1, s2, i3>>
LOCAL D1(a1) == (IF (Len(s2) >= 2) THEN s2[2] ELSE (-4))
D2(a2) == (s2 = <<Len(s2)>>)
TypeOK == (i1 \in (-15)..10) /\ (s2 \in Seq((-13)..13)) /\ (Len(s2) <= 2) /\ (i3 \in (-13)..16)
Bounds == (i1 \in (-3)..(-2)) /\ (s2 \in Seq((-1)..1)) /\ (Len(s2) <= 2) /\ (i3 \in (-1)..4)
Init == (i1 = (-3)) /\ (s2 = <<0>>) /\ (i3 \in (4..4))
A1(p) == ((i3 % 3) >= (i1 \div (-3))) /\ (p >= 2) /\ (i1' = (LET q1 == (IF (Len(s2) >= 2) THEN s2[2] ELSE (-1)) IN (-3))) /\ UNCHANGED <<s2, i3>>
A2 == ((i1 <= Len(s2)) \/ (~(Len(s2) < Len(s2)))) /\ (s2' = (IF (Len(s2) < i1) THEN (IF (s2 = <<>>) THEN s2 ELSE Tail(s2)) ELSE SubSeq(s2, 1, (IF (2 <= Len(s2)) THEN 2 ELSE Len(s2))))) /\ UNCHANGED <<i1, i3>>
A3 == ((IF (s2 = <<>>) THEN (-3) ELSE Head(s2)) = Len(s2)) /\ (s2 # SelectSeq(s2, D2)) /\ (s2' = SelectSeq((IF (i1 > i3) THEN <<(-4)>> ELSE s2), D2)) /\ UNCHANGED <<i1, i3>>
Next == (\E p \in 0..2 : A1(p)) \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (i1 \in (0..0))
Inv2 == ((i1 = i1) /\ (((-1) + 0) = (-3)))
====
