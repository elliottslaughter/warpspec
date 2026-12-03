---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
D1(a1) == (((-3) - 0) = (LET q1 == i1 IN (-4)))
TypeOK == (i1 \in (-14)..11)
Bounds == (i1 \in (-2)..(-1))
Init == (i1 = (-2))
A1(p) == ((-1) <= i1) /\ UNCHANGED <<i1>>
Next == (\E p \in 0..0 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == (i1 = 2)
Inv2 == (\E q2 \in ((-2)..(-2)) : (0 = i1))
====
