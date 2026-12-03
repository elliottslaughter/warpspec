---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, i2
vars == <<b1, i2>>
TypeOK == (b1 \in BOOLEAN) /\ (i2 \in (-13)..12)
Bounds == (b1 \in BOOLEAN) /\ (i2 \in (-1)..0)
Init == (b1 \in BOOLEAN) /\ (i2 = (-1))
A1 == (b1' = ((IF (Len(<<2>>) >= 1) THEN <<2>>[1] ELSE (-3)) >= (IF (<<0>> = <<>>) THEN 2 ELSE Head(<<0>>)))) /\ (i2' \in ((2 * 0)..((2 * 0) + 1)))
A2(p) == (p >= (i2 % 2)) /\ (b1' = (\E q1 \in (0..2) : (b1 \/ (2 >= i2)))) /\ (i2' \in (1..(1 + 1)))
A3(p) == b1 /\ ((CHOOSE q2 \in ((-1)..3) : ((3 < p) \/ (q2 = 3))) <= (CHOOSE q3 \in (0..2) : (b1 \/ (q3 = 2)))) /\ (b1' = ((-p) \in ((-2)..1))) /\ (i2' = ((LET q4 == i2 IN i2) * (-2)))
Next == A1 \/ (\E p \in (-1)..2 : A2(p)) \/ (\E p \in 0..2 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (i2 > (CHOOSE q5 \in ((-1)..1) : (b1 \/ (q5 = 1))))
Inv2 == ((-3) >= i2)
Con1 == ((i2 = i2) /\ (((-4) # (-4)) => (3 # 2)))
====
