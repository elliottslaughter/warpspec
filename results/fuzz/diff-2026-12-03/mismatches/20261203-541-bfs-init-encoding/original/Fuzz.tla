---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
D1(a1) == (i1 > (-3))
D2(a2) == (-3)
TypeOK == (i1 \in (-14)..14)
Bounds == (i1 \in (-2)..2)
Init == (i1 \in ((-2)..2))
A1 == D1((-1)) /\ ((i1 * (-1)) = i1) /\ (i1' = (i1 % 1))
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (i1 > 0)
ACon1 == (((-3) < i1') /\ (\E q1 \in (0..0) : (q1 > i1)))
====
