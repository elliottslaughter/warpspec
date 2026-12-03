---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
D1(a1) == (IF (Len(<<(-2)>>) >= 1) THEN <<(-2)>>[1] ELSE 2)
TypeOK == (i1 \in (-14)..13)
Bounds == (i1 \in (-2)..1)
Init == (i1 = 1)
A1 == (~(i1 # i1)) /\ (i1' = (IF (Len(<<1>>) >= 2) THEN <<1>>[2] ELSE (-4)))
A2 == (D1(i1) <= 2) /\ (i1 = ((-4) + i1)) /\ (i1' = (LET q1 == (-1) IN 4))
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((i1 < (-3)) /\ (4 # 1))
ACon1 == ((i1' = i1') /\ (i1 # i1))
====
