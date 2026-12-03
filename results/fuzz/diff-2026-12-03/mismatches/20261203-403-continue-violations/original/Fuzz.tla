---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, b2, b3
vars == <<v1, b2, b3>>
LOCAL D1(a1) == (IF b3 THEN ((IF (v1.tag = "A") THEN v1.n ELSE 0) \div 1) ELSE (IF (Len(<<1>>) >= 1) THEN <<1>>[1] ELSE 0))
TypeOK == (v1 \in ([tag : {"A"}, n : (-14)..13] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Bounds == (v1 \in ([tag : {"A"}, n : (-2)..1] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Init == (v1 = [tag |-> "A", n |-> (-1)]) /\ (b2 \in BOOLEAN) /\ (b3 = FALSE)
A1 == b2 /\ UNCHANGED <<v1, b2, b3>>
A2 == ((4 \div 2) \in ((-1)..1)) /\ (b3' = (((2 = 3) \/ (4 < (-3))) \/ (v1 # v1))) /\ UNCHANGED <<v1, b2>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (\A q1 \in ((-2)..0) : (((IF (v1.tag = "A") THEN v1.n ELSE (-2)) = 4) /\ ((IF (v1.tag = "A") THEN v1.n ELSE (-4)) # (IF (v1.tag = "A") THEN v1.n ELSE 1))))
Inv2 == (\E q2 \in ((-1)..(-1)) : (v1 # v1))
ACon1 == ((v1' = v1') /\ ((IF (Len(<<1>>) >= 1) THEN <<1>>[1] ELSE 1) >= ((-4) \div 2)))
====
