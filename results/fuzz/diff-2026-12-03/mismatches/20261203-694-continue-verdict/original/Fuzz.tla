---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, f2
vars == <<v1, f2>>
LOCAL D1(a1) == (\E q1 \in (DOMAIN f2) : (f2[q1] < (IF (v1.tag = "A") THEN v1.n ELSE 3)))
TypeOK == (v1 \in ([tag : {"A"}, n : (-1)..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (f2 \in [1..1 -> (-1)..2])
Bounds == (v1 \in ([tag : {"A"}, n : (-1)..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (f2 \in [1..1 -> (-1)..2])
Init == (v1 = [tag |-> "B", ok |-> TRUE]) /\ (f2 = [k \in (1..1) |-> 0])
A1 == ((-3) >= f2[1]) /\ (f2[1] >= (1 + 2)) /\ (v1' = [tag |-> "B", ok |-> ((-3) <= f2[1])]) /\ UNCHANGED <<f2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((CHOOSE q2 \in ((-1)..(-1)) : (((IF (v1.tag = "A") THEN v1.n ELSE 0) < 0) \/ (q2 = (-1)))) < ((-1) + (IF (v1.tag = "A") THEN v1.n ELSE (-4))))
====
