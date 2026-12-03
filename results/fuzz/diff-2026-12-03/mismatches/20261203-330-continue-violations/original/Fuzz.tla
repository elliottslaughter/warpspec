---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
LOCAL D1(a1) == 4
D2(a2) == 0
TypeOK == (r1 \in [a : (-13)..13, b : BOOLEAN])
Bounds == (r1 \in [a : (-1)..1, b : BOOLEAN])
Init == (r1 = [a |-> 1, b |-> TRUE])
A1 == UNCHANGED <<r1>>
A2 == (r1' = [r1 EXCEPT !.b = (0 <= (-1))])
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ (\A q1 \in (1..3) : (((-2) >= q1) /\ ((-2) = (-3)))))
Inv2 == ((r1.a % 1) = r1.a)
====
