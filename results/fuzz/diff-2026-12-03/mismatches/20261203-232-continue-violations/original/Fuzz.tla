---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
TypeOK == (v1 \in ([tag : {"A"}, n : (-12)..14] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : 0..2] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "B", ok |-> TRUE])
A1 == UNCHANGED <<v1>>
A2 == (v1.tag = "A") /\ ((0 % 3) = (-1)) /\ (v1' = (IF ((IF (v1.tag = "A") THEN v1.n ELSE (-4)) \in ((-1)..0)) THEN (IF (v1.tag = "A") THEN [v1 EXCEPT !.n = (IF (v1.tag = "A") THEN v1.n ELSE (-1))] ELSE v1) ELSE (IF (v1.tag = "A") THEN [v1 EXCEPT !.n = 0] ELSE v1)))
A3(p) == (\A q1 \in ((-2)..1) : (q1 >= p)) /\ (v1' = [tag |-> "B", ok |-> (~((IF (v1.tag = "A") THEN v1.n ELSE (-4)) < (IF (v1.tag = "A") THEN v1.n ELSE (-4))))])
Next == A1 \/ A2 \/ (\E p \in (-1)..2 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == ([tag |-> "B", ok |-> ((-2) <= 4)] # (IF (v1.tag = "A") THEN [v1 EXCEPT !.n = (-4)] ELSE v1))
Inv2 == (\A q2 \in ((-1)..0) : ((IF (v1.tag = "A") THEN v1.n ELSE 4) <= 1))
====
