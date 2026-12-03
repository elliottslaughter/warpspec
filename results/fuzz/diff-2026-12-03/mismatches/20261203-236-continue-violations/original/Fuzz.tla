---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
D1(a1) == ((2 * (-2)) * 2)
TypeOK == (f1 \in [1..1 -> (-13)..12])
Bounds == (f1 \in [1..1 -> (-1)..0])
Init == (f1 = [q1 \in (1..1) |-> (-1)])
A1 == ((-3) = f1[1]) /\ (f1' = (IF (\E q2 \in ((-1)..0) : ((-3) = f1[1])) THEN f1 ELSE (IF (f1[1] # 0) THEN f1 ELSE f1)))
A2 == (f1' = f1)
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((f1[1] % 2) = (CHOOSE q3 \in ((-1)..2) : ((q3 < f1[1]) \/ (q3 = 2))))
Inv2 == ((f1 = f1) /\ (1 < 1))
ACon1 == (0 < f1'[1])
====
