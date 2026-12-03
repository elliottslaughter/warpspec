---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, s2
vars == <<f1, s2>>
LOCAL D1(a1) == (~(\A q1 \in (0..1) : ((-2) = (-4))))
TypeOK == (f1 \in [1..1 -> 0..1]) /\ (s2 \in Seq((-3)..(-1))) /\ (Len(s2) <= 1)
Bounds == (f1 \in [1..1 -> 0..1]) /\ (s2 \in Seq((-3)..(-1))) /\ (Len(s2) <= 1)
Init == (f1 = [[k \in (1..1) |-> 0] EXCEPT ![1] = 1]) /\ (s2 = <<>>)
A1 == ((-1) = Len(s2)) /\ ((-2) > Len(s2)) /\ (f1' = f1) /\ UNCHANGED <<s2>>
A2 == (f1' = [f1 EXCEPT ![1] = (-3)]) /\ (s2' = (IF ((Len((IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2)) + Len(SubSeq(s2, 1, (IF (0 <= Len(s2)) THEN 0 ELSE Len(s2))))) <= 1) THEN ((IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2) \o SubSeq(s2, 1, (IF (0 <= Len(s2)) THEN 0 ELSE Len(s2)))) ELSE (IF ((Len(s2) + Len(s2)) <= 1) THEN (s2 \o s2) ELSE s2)))
A3(p) == ((p \div (-1)) <= (LET q2 == Len(s2) IN p)) /\ (f1' = [q3 \in (1..1) |-> (2 + p)]) /\ (s2' = (IF (<<>> = <<>>) THEN <<>> ELSE Tail(<<>>)))
Next == A1 \/ A2 \/ (\E p \in (-1)..1 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (f1[1] <= (-3))
====
