---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
TypeOK == (v1 \in ([tag : {"A"}, n : (-3)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : (-3)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "A", n |-> (-1)])
A1 == ((1 # 0) => (2 = (IF (v1.tag = "A") THEN v1.n ELSE 4))) /\ (v1' = v1)
A2 == (((-1) - (-4)) >= 1) /\ UNCHANGED <<v1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((v1 = v1) /\ (\E q1 \in ((-2)..(-2)) : (q1 = 0)))
Inv2 == ((v1 = v1) /\ (4 <= (-2)))
ACon1 == ((v1' = v1') /\ (((-4) \in (1..2)) \/ (4 # 3)))
====
