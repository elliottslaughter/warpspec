---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
D1(a1) == (CHOOSE q1 \in (0..2) : ((f1[1] > f1[1]) \/ (q1 = 2)))
TypeOK == (f1 \in [1..1 -> (-3)..(-1)])
Bounds == (f1 \in [1..1 -> (-3)..(-1)])
Init == (f1 = [k \in (1..1) |-> (-3)])
A1 == UNCHANGED <<f1>>
A2 == UNCHANGED <<f1>>
A3 == (\E q2 \in (DOMAIN f1) : (f1[q2] # (IF (Len(<<1>>) >= 2) THEN <<1>>[2] ELSE 2))) /\ (f1' = [q3 \in (1..1) |-> (f1[1] % 2)])
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (f1[1] > (-2))
====
