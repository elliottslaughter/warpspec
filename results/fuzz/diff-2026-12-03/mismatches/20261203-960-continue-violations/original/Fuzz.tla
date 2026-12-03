---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1
vars == <<b1>>
D1(a1) == (a1 = (4 * 2))
LOCAL D2(a2) == 0
TypeOK == (b1 \in BOOLEAN)
Bounds == (b1 \in BOOLEAN)
Init == (b1 = FALSE)
A1 == ((CHOOSE q1 \in (0..0) : (((-1) >= (-1)) \/ (q1 = 0))) > D2(1)) /\ UNCHANGED <<b1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((b1 = b1) /\ (((-3) * 4) > 2))
Inv2 == ((b1 = b1) /\ ((-2) >= (1 * 2)))
====
