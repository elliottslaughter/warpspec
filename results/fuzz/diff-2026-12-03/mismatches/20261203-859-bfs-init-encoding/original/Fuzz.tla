---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
D1(a1) == (IF (<<(-2)>> = <<>>) THEN (-1) ELSE Head(<<(-2)>>))
TypeOK == (i1 \in (-1)..3)
Bounds == (i1 \in (-1)..3)
Init == (i1 = (-1))
A1 == (i1' \in ((i1 - i1)..((i1 - i1) + 1)))
A2(p) == ((-1) # (IF (Len(<<(-1)>>) >= 1) THEN <<(-1)>>[1] ELSE (-4))) /\ (D1(i1) # (IF (i1 = p) THEN (-3) ELSE 1)) /\ (i1' = 1)
Next == A1 \/ (\E p \in (-1)..0 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((i1 - (-1)) <= (i1 % 1))
Inv2 == (i1 < (-3))
====
