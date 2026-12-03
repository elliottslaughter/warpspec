---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, s2
vars == <<f1, s2>>
LOCAL D1(a1) == (a1 < f1[1])
TypeOK == (f1 \in [1..1 -> (-14)..13]) /\ (s2 \in Seq((-15)..12)) /\ (Len(s2) <= 2)
Bounds == (f1 \in [1..1 -> (-2)..1]) /\ (s2 \in Seq((-3)..0)) /\ (Len(s2) <= 2)
Init == (f1 = [q1 \in (1..1) |-> 0]) /\ (s2 = <<>>)
A1 == (~((-3) <= f1[1])) /\ (s2' = (IF ((Len(SelectSeq(s2, D1)) + Len(s2)) <= 2) THEN (SelectSeq(s2, D1) \o s2) ELSE SelectSeq(s2, D1))) /\ UNCHANGED <<f1>>
A2 == (\E q2 \in ((-3)..(-3)) : (3 \in (0..2))) /\ ((((-1) < 4) \/ ((-3) <= (-2))) /\ D1(f1[1])) /\ UNCHANGED <<f1, s2>>
A3 == (s2' = (IF ((IF ((Len(s2) + Len(s2)) <= 2) THEN (s2 \o s2) ELSE s2) = <<>>) THEN (IF ((Len(s2) + Len(s2)) <= 2) THEN (s2 \o s2) ELSE s2) ELSE Tail((IF ((Len(s2) + Len(s2)) <= 2) THEN (s2 \o s2) ELSE s2)))) /\ UNCHANGED <<f1>>
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (2 < f1[1])
Inv2 == ((Len(s2) # (-4)) /\ (\E q3 \in ((-1)..(-1)) : ((-3) >= 0)))
====
