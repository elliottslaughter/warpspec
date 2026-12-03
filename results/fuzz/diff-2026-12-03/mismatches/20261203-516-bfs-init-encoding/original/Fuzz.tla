---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
D1(a1) == ((CHOOSE q1 \in ((-3)..(-2)) : ((r1.a >= (-4)) \/ (q1 = (-2)))) + (a1 % 4))
LOCAL D2(a2) == (\A q2 \in ((-2)..0) : (r1.a >= (-4)))
TypeOK == (r1 \in [a : (-2)..0, b : BOOLEAN])
Bounds == (r1 \in [a : (-2)..0, b : BOOLEAN])
Init == (r1 = [a |-> (-1), b |-> TRUE])
A1 == ((-3) >= r1.a) /\ ((r1.a > r1.a) \/ D2(r1.a)) /\ (r1' = [a |-> (IF (Len(<<(-1)>>) >= 2) THEN <<(-1)>>[2] ELSE (-3)), b |-> (((-1) >= 2) => ((-1) > (-3)))])
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((\A q3 \in ((-3)..(-2)) : r1.b) \/ (4 >= 2))
Inv2 == (r1.a > 1)
====
