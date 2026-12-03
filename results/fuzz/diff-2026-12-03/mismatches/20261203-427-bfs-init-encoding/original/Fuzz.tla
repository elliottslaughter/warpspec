---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, f2
vars == <<b1, f2>>
LOCAL D1(a1) == (IF (<<1>> = <<>>) THEN (-1) ELSE Head(<<1>>))
D2(a2) == (-4)
TypeOK == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-1)..2])
Bounds == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-1)..2])
Init == (b1 = TRUE) /\ (f2 = [k \in (1..2) |-> 0])
A1 == (0 < 1) /\ (b1' = ((LET q1 == 1 IN f2[1]) \in ((-1)..0))) /\ (f2' = f2)
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (f2[2] > 3)
Inv2 == (((-3) < (-1)) \/ (\E q2 \in (1..4) : ((-3) < f2[1])))
====
