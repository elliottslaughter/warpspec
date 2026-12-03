---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
LOCAL D1(a1) == ((IF (r1.a = (-2)) THEN r1 ELSE r1) # (IF (a1 < (-2)) THEN r1 ELSE r1))
TypeOK == (r1 \in [a : (-14)..13, b : BOOLEAN])
Bounds == (r1 \in [a : (-2)..1, b : BOOLEAN])
Init == (r1 = [a |-> 1, b |-> FALSE])
A1 == (\E q1 \in ((-1)..0) : (4 # 2)) /\ (r1' = [a |-> (-4), b |-> (2 <= 3)])
A2 == (3 = 1) /\ ((-2) > (-2)) /\ (r1' = [r1 EXCEPT !.a = (IF (<<2>> = <<>>) THEN 1 ELSE Head(<<2>>))])
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ (\A q2 \in ((-1)..1) : D1(4)))
Inv2 == ((r1 = r1) /\ ((-1) = (-2)))
====
