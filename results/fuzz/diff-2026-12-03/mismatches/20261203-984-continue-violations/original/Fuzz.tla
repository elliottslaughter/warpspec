---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1
vars == <<v1>>
LOCAL D1(a1) == (v1.tag = "A")
LOCAL D2(a2) == a2
TypeOK == (v1 \in ([tag : {"A"}, n : (-3)..(-2)] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (v1 \in ([tag : {"A"}, n : (-3)..(-2)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (v1 = [tag |-> "B", ok |-> TRUE])
A1(p) == UNCHANGED <<v1>>
A2(p) == UNCHANGED <<v1>>
A3 == (v1' = [tag |-> "B", ok |-> (~((-3) >= (-3)))])
Next == (\E p \in 0..0 : A1(p)) \/ (\E p \in (-1)..2 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (((-1) = (-3)) \/ ((IF (v1.tag = "A") THEN v1.n ELSE (-3)) = 0))
Inv2 == ((IF ((IF (v1.tag = "A") THEN v1.n ELSE (-1)) <= (IF (v1.tag = "A") THEN v1.n ELSE 3)) THEN v1 ELSE v1) # (IF (v1.tag = "A") THEN [v1 EXCEPT !.n = 2] ELSE v1))
ACon1 == ((v1' = v1') /\ ((3 > 3) /\ ((4 # (-3)) \/ ((-4) <= 4))))
====
