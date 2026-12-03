---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, v2
vars == <<v1, v2>>
LOCAL D1(a1) == ((a1 - (IF (v1.tag = "A") THEN v1.n ELSE (-1))) \div 3)
D2(a2) == (CHOOSE q1 \in ((-1)..3) : ((v1 = v2) \/ (q1 = 3)))
TypeOK == (v1 \in ([tag : {"A"}, n : 0..1] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (v2 \in ([tag : {"A"}, n : (-1)..1] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : 0..1] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (v2 \in ([tag : {"A"}, n : (-1)..1] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "A", n |-> 0]) /\ (v2 = [tag |-> "B", ok |-> FALSE])
A1 == (((-4) \in ((-3)..(-2))) /\ (((IF (v2.tag = "A") THEN v2.n ELSE 1) <= 1) /\ ((-4) < 4))) /\ (v1' = [tag |-> "A", n |-> ((IF (v1.tag = "A") THEN v1.n ELSE (-4)) + 1)]) /\ UNCHANGED <<v2>>
A2(p) == (v1' = (IF ((IF (v1.tag = "A") THEN v1.n ELSE (-2)) <= (IF (v1.tag = "A") THEN v1.n ELSE 2)) THEN [tag |-> "B", ok |-> (0 >= 2)] ELSE v1)) /\ UNCHANGED <<v2>>
A3 == (~((-2) # 2)) /\ (v2' = [tag |-> "B", ok |-> (((IF (v1.tag = "A") THEN v1.n ELSE (-2)) <= 1) \/ ((IF (v1.tag = "A") THEN v1.n ELSE (-3)) > 0))]) /\ UNCHANGED <<v1>>
Next == A1 \/ (\E p \in 0..2 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((IF (v2.tag = "A") THEN v2.n ELSE 3) < (-3))
Inv2 == (4 < (IF (v2.tag = "A") THEN v2.n ELSE 0))
====
