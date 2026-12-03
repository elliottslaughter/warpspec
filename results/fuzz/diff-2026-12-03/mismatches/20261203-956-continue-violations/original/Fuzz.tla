---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
D1(a1) == ((a1 - 2) - (a1 \div 3))
LOCAL D2(a2) == (((-3) \div (-3)) \div (-1))
TypeOK == (v1 \in ([tag : {"A"}, n : (-15)..11] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : (-3)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "A", n |-> (-2)])
A1 == (v1' = v1)
A2(p) == (p < (IF (v1.tag = "A") THEN v1.n ELSE (-2))) /\ UNCHANGED <<v1>>
Next == A1 \/ (\E p \in (-1)..0 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((IF (v1.tag = "A") THEN v1.n ELSE 0) > 0)
Inv2 == (v1.tag = "B")
====
