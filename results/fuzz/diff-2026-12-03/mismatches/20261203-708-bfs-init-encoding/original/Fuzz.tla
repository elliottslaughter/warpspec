---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, i2, i3
vars == <<i1, i2, i3>>
LOCAL D1(a1) == (4 >= i1)
TypeOK == (i1 \in (-13)..12) /\ (i2 \in (-12)..13) /\ (i3 \in (-12)..13)
Bounds == (i1 \in (-1)..0) /\ (i2 \in 0..1) /\ (i3 \in 0..1)
Init == (i1 \in ((-1)..0)) /\ (i2 = 1) /\ (i3 \in (0..1))
A1 == (i1 >= (-3)) /\ (i2' = i1) /\ (i3' = ((IF (<<1>> = <<>>) THEN (-4) ELSE Head(<<1>>)) \div (-2))) /\ UNCHANGED <<i1>>
A2(p) == (i1 <= i3) /\ (\A q1 \in ((-2)..(-1)) : (q1 \in ((-3)..0))) /\ (i1' = i1) /\ (i2' = (CHOOSE q2 \in ((-3)..(-1)) : (((q2 <= i2) /\ ((-2) <= i3)) \/ (q2 = (-1))))) /\ UNCHANGED <<i3>>
A3(p) == (4 = i1) /\ (2 # (-(-1))) /\ (i1' = (LET q3 == (LET q4 == i2 IN i3) IN 2)) /\ (i2' = (IF (p > p) THEN (i3 % 3) ELSE (-4))) /\ (i3' \in ((2 + (-3))..((2 + (-3)) + 1)))
Next == A1 \/ (\E p \in (-1)..1 : A2(p)) \/ (\E p \in 0..2 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (3 >= (IF (i2 >= 3) THEN i1 ELSE 0))
Inv2 == (1 <= i1)
Con1 == ((i2 = i2) /\ (4 # 3))
====
