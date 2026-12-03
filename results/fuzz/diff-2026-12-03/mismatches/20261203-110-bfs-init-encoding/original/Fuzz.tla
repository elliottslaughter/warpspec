---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, i2
vars == <<i1, i2>>
LOCAL D1(a1) == (-3)
D2(a2) == (i1 = i1)
TypeOK == (i1 \in (-13)..16) /\ (i2 \in (-14)..12)
Bounds == (i1 \in (-1)..4) /\ (i2 \in (-2)..0)
Init == (i1 = (-1)) /\ (i2 = 0)
A1 == ((i2 < 3) /\ (0 < i1)) /\ (i1' = (((-1) % 4) \div 3)) /\ (i2' = (IF (<<(-1)>> = <<>>) THEN 0 ELSE Head(<<(-1)>>)))
A2(p) == (i1' = (LET q1 == D1(i2) IN 4)) /\ UNCHANGED <<i2>>
Next == A1 \/ (\E p \in (-1)..1 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == (i1 > 0)
Inv2 == (3 # (i1 * 4))
ACon1 == ((\E q2 \in ((-1)..1) : ((-4) > q2)) \/ (i2' = (-2)))
====
