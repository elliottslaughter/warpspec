---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, i2
vars == <<v1, i2>>
TypeOK == (v1 \in ([tag : {"A"}, n : (-15)..12] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (i2 \in (-12)..16)
Bounds == (v1 \in ([tag : {"A"}, n : (-3)..0] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (i2 \in 0..4)
Init == (v1 = [tag |-> "A", n |-> 0]) /\ (i2 = 1)
A1(p) == (((-4) * 2) >= (i2 + i2)) /\ (i2' = (-4)) /\ UNCHANGED <<v1>>
A2 == ((-2) # (IF (v1.tag = "A") THEN v1.n ELSE 3)) /\ (v1' = [tag |-> "B", ok |-> ((-3) = i2)]) /\ (i2' = ((i2 \div 2) \div 3))
A3(p) == ((-1) < p) /\ (v1' = [tag |-> "A", n |-> (p \div 2)]) /\ (i2' = i2)
Next == (\E p \in (-1)..2 : A1(p)) \/ A2 \/ (\E p \in (-1)..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((CHOOSE q1 \in (0..0) : (((IF (v1.tag = "A") THEN v1.n ELSE 4) < i2) \/ (q1 = 0))) <= (IF ((-4) # 0) THEN i2 ELSE i2))
Inv2 == ((((-2) <= i2) \/ ((-3) > 3)) /\ (i2 > 2))
====
