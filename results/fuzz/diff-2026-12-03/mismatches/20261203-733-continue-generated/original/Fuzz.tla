---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, b2, i3
vars == <<i1, b2, i3>>
LOCAL D1(a1) == ((-1) > (-3))
TypeOK == (i1 \in (-12)..15) /\ (b2 \in BOOLEAN) /\ (i3 \in (-12)..14)
Bounds == (i1 \in 0..3) /\ (b2 \in BOOLEAN) /\ (i3 \in 0..2)
Init == (i1 = 2) /\ (b2 = TRUE) /\ (i3 = 0)
A1(p) == (i1' = (-i3)) /\ (b2' = ((IF (Len(<<0>>) >= 1) THEN <<0>>[1] ELSE 0) <= (-(-4)))) /\ UNCHANGED <<i3>>
A2 == (b2' = b2) /\ (i3' \in (((-3) \div (-2))..(((-3) \div (-2)) + 1))) /\ UNCHANGED <<i1>>
Next == (\E p \in 0..1 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
ACon1 == ((i3' = i3') /\ D1((-3)))
====
