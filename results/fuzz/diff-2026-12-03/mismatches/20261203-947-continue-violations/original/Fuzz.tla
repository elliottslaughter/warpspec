---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, b2
vars == <<v1, b2>>
D1(a1) == (-3)
TypeOK == (v1 \in ([tag : {"A"}, n : (-1)..0] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (b2 \in BOOLEAN)
Bounds == (v1 \in ([tag : {"A"}, n : (-1)..0] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (b2 \in BOOLEAN)
Init == (v1 = [tag |-> "A", n |-> 0]) /\ (b2 \in BOOLEAN)
A1 == (D1(3) # (IF b2 THEN (IF (v1.tag = "A") THEN v1.n ELSE (-3)) ELSE (-2))) /\ (v1.tag = "A") /\ (v1' = v1) /\ (b2' = (((-4) - (-1)) >= (-(-2))))
A2 == ((v1 # v1) => (v1.tag = "A")) /\ (v1.tag = "B") /\ (b2' = ((-1) >= 0)) /\ UNCHANGED <<v1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (0 # (IF (v1.tag = "A") THEN v1.n ELSE (-3)))
Inv2 == ((b2 = b2) /\ (4 \in (0..2)))
====
