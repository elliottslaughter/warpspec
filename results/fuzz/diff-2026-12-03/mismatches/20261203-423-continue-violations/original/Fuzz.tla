---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, r2
vars == <<r1, r2>>
LOCAL D1(a1) == ((a1 \div (-1)) * 4)
LOCAL D2(a2) == ((IF (r1.a >= (-3)) THEN a2 ELSE 1) <= ((-2) + a2))
TypeOK == (r1 \in [a : (-13)..14, b : BOOLEAN]) /\ (r2 \in [a : (-12)..13, b : BOOLEAN])
Bounds == (r1 \in [a : (-1)..2, b : BOOLEAN]) /\ (r2 \in [a : 0..1, b : BOOLEAN])
Init == (r1 = [a |-> 2, b |-> FALSE]) /\ (r2 = [a |-> 1, b |-> TRUE])
A1 == r2.b /\ (~(r2 # r1)) /\ (r1' = r1) /\ UNCHANGED <<r2>>
A2(p) == (r2' = r1) /\ UNCHANGED <<r1>>
Next == A1 \/ (\E p \in (-1)..0 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ ((IF (<<0>> = <<>>) THEN 1 ELSE Head(<<0>>)) >= 4))
Inv2 == r1.b
ACon1 == ((r1' = r1') /\ ((-2) # (-1)))
====
