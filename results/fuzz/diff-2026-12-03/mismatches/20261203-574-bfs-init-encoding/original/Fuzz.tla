---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
LOCAL D1(a1) == ((IF (<<2>> = <<>>) THEN 2 ELSE Head(<<2>>)) * 0)
LOCAL D2(a2) == 2
TypeOK == (f1 \in [1..2 -> (-3)..0])
Bounds == (f1 \in [1..2 -> (-3)..0])
Init == (f1 = [[k \in (1..2) |-> 0] EXCEPT ![2] = (-3)])
A1 == ([q1 \in (1..2) |-> q1] # [f1 EXCEPT ![2] = 3]) /\ (\A q2 \in (DOMAIN f1) : (f1[q2] # (-2))) /\ UNCHANGED <<f1>>
A2 == (f1[1] > (-1)) /\ (f1' = f1)
A3(p) == (\E q3 \in (DOMAIN f1) : (p < 0)) /\ ([f1 EXCEPT ![2] = 3] # [f1 EXCEPT ![1] = (-2)]) /\ (f1' = f1)
Next == A1 \/ A2 \/ (\E p \in 0..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (f1[2] < (-4))
====
