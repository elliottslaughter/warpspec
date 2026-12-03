---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
LOCAL D1(a1) == (v1 = [tag |-> "B", ok |-> (a1 # 1)])
TypeOK == (v1 \in ([tag : {"A"}, n : (-12)..14] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : 0..2] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "B", ok |-> TRUE])
A1 == (3 \in ((-3)..(-1))) /\ (1 > (-3)) /\ (v1' = v1)
A2 == ((-2) = (-1)) /\ (v1' = (IF (v1.tag = "A") THEN [v1 EXCEPT !.n = (CHOOSE q1 \in ((-3)..1) : ((1 = (IF (v1.tag = "A") THEN v1.n ELSE 0)) \/ (q1 = 1)))] ELSE v1))
A3(p) == ((((-2) # 0) /\ ((-3) > (IF (v1.tag = "A") THEN v1.n ELSE (-2)))) => (1 > 4)) /\ (1 < (-3)) /\ (v1' = v1)
Next == A1 \/ A2 \/ (\E p \in (-1)..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (~(v1.tag = "B"))
Inv2 == (v1.tag = "A")
====
