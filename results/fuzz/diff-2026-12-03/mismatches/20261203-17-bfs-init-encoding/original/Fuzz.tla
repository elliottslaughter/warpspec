---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, b2
vars == <<r1, b2>>
LOCAL D1(a1) == (-4)
TypeOK == (r1 \in [a : (-13)..12, b : BOOLEAN]) /\ (b2 \in BOOLEAN)
Bounds == (r1 \in [a : (-1)..0, b : BOOLEAN]) /\ (b2 \in BOOLEAN)
Init == (r1 = [a |-> 0, b |-> FALSE]) /\ (b2 = FALSE)
A1(p) == (r1' = [r1 EXCEPT !.a = (-p)]) /\ UNCHANGED <<b2>>
Next == (\E p \in 0..2 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == r1.b
Inv2 == ((r1.a <= (-3)) /\ (r1.a # (-1)))
====
