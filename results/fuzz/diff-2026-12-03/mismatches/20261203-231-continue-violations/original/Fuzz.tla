---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, i2, r3
vars == <<b1, i2, r3>>
D1(a1) == (i2 = 2)
TypeOK == (b1 \in BOOLEAN) /\ (i2 \in (-12)..17) /\ (r3 \in [a : (-15)..12, b : BOOLEAN])
Bounds == (b1 \in BOOLEAN) /\ (i2 \in 0..5) /\ (r3 \in [a : (-3)..0, b : BOOLEAN])
Init == (b1 \in BOOLEAN) /\ (i2 = 0) /\ (r3 = [a |-> (-1), b |-> FALSE])
A1 == ((3 % 3) >= r3.a) /\ (~(r3 = r3)) /\ (b1' = ((r3.a \in (1..2)) \/ b1)) /\ (r3' = r3) /\ UNCHANGED <<i2>>
A2 == (i2' \in (i2..(i2 + 1))) /\ (r3' = (IF (i2 <= i2) THEN [r3 EXCEPT !.b = b1] ELSE [a |-> r3.a, b |-> r3.b])) /\ UNCHANGED <<b1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (i2 > i2)
Inv2 == ((IF (<<2>> = <<>>) THEN 4 ELSE Head(<<2>>)) <= ((-3) - i2))
====
