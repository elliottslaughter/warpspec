---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, i2
vars == <<r1, i2>>
LOCAL D1(a1) == ((IF (Len(<<0>>) >= 1) THEN <<0>>[1] ELSE (-1)) - 2)
LOCAL D2(a2) == (\E q1 \in ((-2)..1) : (i2 = 3))
TypeOK == (r1 \in [a : (-13)..14, b : BOOLEAN]) /\ (i2 \in (-15)..11)
Bounds == (r1 \in [a : (-1)..2, b : BOOLEAN]) /\ (i2 \in (-3)..(-1))
Init == (r1 = [a |-> 1, b |-> TRUE]) /\ (i2 \in ((-3)..(-2)))
A1 == (i2' \in ((-2)..((-2) + 1))) /\ UNCHANGED <<r1>>
A2(p) == (r1' = r1) /\ (i2' = p)
A3 == (i2' \in (i2..(i2 + 1))) /\ UNCHANGED <<r1>>
Next == A1 \/ (\E p \in (-1)..0 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (r1.a = 3)
Inv2 == (((-2) * 4) = (4 + i2))
====
