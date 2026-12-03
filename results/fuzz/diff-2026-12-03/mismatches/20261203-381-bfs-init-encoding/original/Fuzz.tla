---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, v2
vars == <<i1, v2>>
TypeOK == (i1 \in (-14)..14) /\ (v2 \in ([tag : {"A"}, n : (-12)..13] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (i1 \in (-2)..2) /\ (v2 \in ([tag : {"A"}, n : 0..1] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (i1 = (-1)) /\ (v2 = [tag |-> "A", n |-> 1])
A1 == (v2' = (IF (v2.tag = "A") THEN [v2 EXCEPT !.n = (IF (Len(<<1>>) >= 1) THEN <<1>>[1] ELSE 0)] ELSE v2)) /\ UNCHANGED <<i1>>
A2 == (\E q1 \in ((-3)..(-1)) : ((-2) = (-4))) /\ (0 >= (IF (v2.tag = "A") THEN v2.n ELSE (-4))) /\ (v2' = [tag |-> "B", ok |-> ((-1) <= (-4))]) /\ UNCHANGED <<i1>>
A3(p) == (v2.tag = "B") /\ (\E q2 \in ((-1)..2) : (1 >= 1)) /\ (v2' = v2) /\ UNCHANGED <<i1>>
Next == A1 \/ A2 \/ (\E p \in (-1)..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (4 > ((-2) - (IF (v2.tag = "A") THEN v2.n ELSE (-1))))
Inv2 == ((-1) < i1)
====
