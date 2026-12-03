---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, f2, f3
vars == <<i1, f2, f3>>
D1(a1) == (f2[1] > a1)
TypeOK == (i1 \in (-15)..10) /\ (f2 \in [1..1 -> (-14)..12]) /\ (f3 \in [1..1 -> (-15)..11])
Bounds == (i1 \in (-3)..(-2)) /\ (f2 \in [1..1 -> (-2)..0]) /\ (f3 \in [1..1 -> (-3)..(-1)])
Init == (i1 = (-2)) /\ (f2 = [k \in (1..1) |-> 0]) /\ (f3 = [k \in (1..1) |-> (-1)])
A1 == D1((IF (<<1>> = <<>>) THEN (-1) ELSE Head(<<1>>))) /\ (i1 <= i1) /\ (i1' = (-1)) /\ (f2' = f3) /\ (f3' = f3)
A2 == (i1' = f3[1]) /\ (f2' = [q1 \in (1..1) |-> (IF (<<(-1)>> = <<>>) THEN (-2) ELSE Head(<<(-1)>>))]) /\ (f3' = f3)
A3(p) == (p >= (CHOOSE q2 \in ((-3)..0) : ((f3[1] < 2) \/ (q2 = 0)))) /\ (i1' \in ((-4)..((-4) + 1))) /\ (f2' = [f3 EXCEPT ![1] = (i1 - i1)]) /\ (f3' = f2)
Next == A1 \/ A2 \/ (\E p \in 0..2 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((i1 >= 3) /\ (((-3) # (-3)) => (i1 > f2[1])))
====
