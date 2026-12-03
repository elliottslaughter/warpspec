---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, i2
vars == <<b1, i2>>
D1(a1) == ((a1 - a1) = i2)
TypeOK == (b1 \in BOOLEAN) /\ (i2 \in (-14)..12)
Bounds == (b1 \in BOOLEAN) /\ (i2 \in (-2)..0)
Init == (b1 = TRUE) /\ (i2 = (-1))
A1 == ((b1 => (i2 > (-4))) => (((-3) = i2) /\ b1)) /\ ((b1 => (i2 >= 2)) \/ ((-4) < 2)) /\ UNCHANGED <<b1, i2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == D1(i2)
Inv2 == ((i2 * 4) = (i2 % 4))
ACon1 == ((i2' = i2') /\ (\E q1 \in ((-3)..(-3)) : (i2 > i2)))
====
