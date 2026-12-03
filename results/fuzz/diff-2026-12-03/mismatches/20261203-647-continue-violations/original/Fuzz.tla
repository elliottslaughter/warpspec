---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
D1(a1) == (IF (<<(-2)>> = <<>>) THEN 3 ELSE Head(<<(-2)>>))
LOCAL D2(a2) == (~(a2 # (-4)))
TypeOK == (f1 \in [1..2 -> (-15)..10])
Bounds == (f1 \in [1..2 -> (-3)..(-2)])
Init == (f1 = [q1 \in (1..2) |-> (-2)])
A1(p) == UNCHANGED <<f1>>
Next == (\E p \in 0..2 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == (\E q2 \in (DOMAIN f1) : (f1[q2] <= (CHOOSE q3 \in ((-3)..(-3)) : (((-2) < 1) \/ (q3 = (-3))))))
Inv2 == ((-3) = f1[1])
ACon1 == ((f1' = f1') /\ (D1((-1)) \in ((-3)..(-3))))
====
