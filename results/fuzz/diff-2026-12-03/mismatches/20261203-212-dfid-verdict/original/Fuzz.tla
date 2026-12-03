---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1
vars == <<b1>>
LOCAL D1(a1) == ((-2) + (IF (<<0>> = <<>>) THEN 1 ELSE Head(<<0>>)))
D2(a2) == a2
TypeOK == (b1 \in BOOLEAN)
Bounds == (b1 \in BOOLEAN)
Init == (b1 \in BOOLEAN)
A1 == (b1' \in BOOLEAN)
A2(p) == (\A q1 \in (0..2) : (\E q2 \in ((-2)..0) : b1)) /\ (~((-1) <= (-2))) /\ UNCHANGED <<b1>>
A3 == (\E q3 \in ((-1)..0) : (\E q4 \in ((-1)..2) : (2 > q3))) /\ ((-1) > (-4)) /\ (b1' = ((1 % 4) > (-1)))
Next == A1 \/ (\E p \in 0..2 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((b1 = b1) /\ ((1 \div (-2)) \in ((-3)..(-1))))
====
