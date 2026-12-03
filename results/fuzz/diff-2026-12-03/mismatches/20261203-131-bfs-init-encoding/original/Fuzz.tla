---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, v2
vars == <<i1, v2>>
LOCAL D1(a1) == (LET q1 == (LET q2 == i1 IN 0) IN i1)
TypeOK == (i1 \in (-12)..17) /\ (v2 \in ([tag : {"A"}, n : (-14)..11] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (i1 \in 0..5) /\ (v2 \in ([tag : {"A"}, n : (-2)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (i1 = 3) /\ (v2 = [tag |-> "A", n |-> (-1)])
A1 == (v2' = [tag |-> "B", ok |-> (2 <= (-3))]) /\ UNCHANGED <<i1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((i1 = i1) /\ (1 \in (0..2)))
Inv2 == ((v2 = v2) /\ (i1 >= 4))
ACon1 == ([tag |-> "A", n |-> i1'] = (IF (v2.tag = "A") THEN [v2 EXCEPT !.n = (-2)] ELSE v2))
====
