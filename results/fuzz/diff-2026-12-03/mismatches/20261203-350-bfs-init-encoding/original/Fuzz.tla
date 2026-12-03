---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, f2
vars == <<s1, f2>>
LOCAL D1(a1) == a1
LOCAL D2(a2) == a2
D3(a3) == (\E q2 \in ((-3)..(-3)) : (f2[1] < q2))
TypeOK == (s1 \in Seq((-15)..11)) /\ (Len(s1) <= 1) /\ (f2 \in [1..2 -> (-14)..13])
Bounds == (s1 \in Seq((-3)..(-1))) /\ (Len(s1) <= 1) /\ (f2 \in [1..2 -> (-2)..1])
Init == (s1 = <<(-3)>>) /\ (f2 = [q1 \in (1..2) |-> (-2)])
A1 == ((IF (1 >= (-1)) THEN s1 ELSE <<Len(s1), Len(s1)>>) = SubSeq(s1, 1, (IF (1 <= Len(s1)) THEN 1 ELSE Len(s1)))) /\ (Len(s1) > f2[2]) /\ (s1' = (IF (Len(SelectSeq(<<(-1), 2>>, D3)) < 1) THEN Append(SelectSeq(<<(-1), 2>>, D3), (Len(s1) - f2[1])) ELSE SelectSeq(<<(-1), 2>>, D3))) /\ UNCHANGED <<f2>>
A2 == ((IF (3 <= (-1)) THEN f2 ELSE f2) = (IF (2 > 2) THEN f2 ELSE f2)) /\ ((IF (Len(s1) >= 2) THEN s1[2] ELSE 3) \in ((-3)..0)) /\ (f2' = (IF (f2[2] = 2) THEN (IF ((-4) # (-1)) THEN f2 ELSE f2) ELSE [f2 EXCEPT ![2] = Len(s1)])) /\ UNCHANGED <<s1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (f2[2] > 3)
====
