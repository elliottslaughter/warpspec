---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, b2
vars == <<f1, b2>>
TypeOK == (f1 \in [1..2 -> (-2)..0]) /\ (b2 \in BOOLEAN)
Bounds == (f1 \in [1..2 -> (-2)..0]) /\ (b2 \in BOOLEAN)
Init == (f1 = [q1 \in (1..2) |-> (-2)]) /\ (b2 \in BOOLEAN)
A1 == ([q2 \in (1..2) |-> 4] # [q3 \in (1..2) |-> f1[1]]) /\ ((-4) > f1[1]) /\ (f1' = f1) /\ (b2' \in BOOLEAN)
A2 == (((3 = (-1)) /\ b2) /\ (((-4) <= (-2)) /\ b2)) /\ (f1' = [q4 \in (1..2) |-> (IF (<<(-1)>> = <<>>) THEN 1 ELSE Head(<<(-1)>>))]) /\ (b2' = (2 <= (-f1[2])))
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((LET q5 == f1[2] IN 1) < f1[2])
ACon1 == ((f1' = f1') /\ ((CHOOSE q6 \in ((-3)..1) : (b2 \/ (q6 = 1))) >= f1[1]))
====
