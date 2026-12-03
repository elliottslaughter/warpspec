---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, s2
vars == <<f1, s2>>
LOCAL D1(a1) == ((f1[1] # 0) \/ (f1[1] # (-3)))
LOCAL D2(a2) == f1[1]
TypeOK == (f1 \in [1..2 -> (-15)..11]) /\ (s2 \in Seq((-14)..12)) /\ (Len(s2) <= 1)
Bounds == (f1 \in [1..2 -> (-3)..(-1)]) /\ (s2 \in Seq((-2)..0)) /\ (Len(s2) <= 1)
Init == (f1 = [q1 \in (1..2) |-> (-1)]) /\ (s2 = <<>>)
A1 == (1 # 2) /\ (Len(s2) # Len(s2)) /\ UNCHANGED <<f1, s2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((Len(s2) <= f1[1]) /\ (s2 = s2))
Inv2 == ((IF (s2 = <<>>) THEN 0 ELSE Head(s2)) # (LET q2 == f1[1] IN Len(s2)))
====
