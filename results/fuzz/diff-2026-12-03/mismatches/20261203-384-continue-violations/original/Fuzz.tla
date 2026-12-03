---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1
vars == <<b1>>
LOCAL D1(a1) == ((-4) < 1)
TypeOK == (b1 \in BOOLEAN)
Bounds == (b1 \in BOOLEAN)
Init == (b1 = TRUE)
A1(p) == (b1' = b1)
A2 == ((1 + 2) # (CHOOSE q1 \in ((-3)..0) : ((2 # (-3)) \/ (q1 = 0)))) /\ UNCHANGED <<b1>>
Next == (\E p \in 0..0 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((b1 = b1) /\ ((IF (Len(<<0>>) >= 1) THEN <<0>>[1] ELSE (-2)) = 4))
Inv2 == ((b1 = b1) /\ (2 < (-3)))
====
