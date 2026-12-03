---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, v2
vars == <<i1, v2>>
LOCAL D1(a1) == (i1 + (CHOOSE q1 \in ((-3)..(-3)) : ((a1 < (-3)) \/ (q1 = (-3)))))
LOCAL D2(a2) == i1
TypeOK == (i1 \in (-12)..15) /\ (v2 \in ([tag : {"A"}, n : (-13)..13] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (i1 \in 0..3) /\ (v2 \in ([tag : {"A"}, n : (-1)..1] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (i1 \in (3..3)) /\ (v2 = [tag |-> "B", ok |-> TRUE])
A1(p) == ((i1 + i1) <= (-1)) /\ (v2.tag = "B") /\ (i1' = (IF (i1 = i1) THEN (LET q2 == i1 IN 3) ELSE (-1))) /\ UNCHANGED <<v2>>
A2 == (v2' = v2) /\ UNCHANGED <<i1>>
A3 == (v2 = [tag |-> "B", ok |-> ((-1) > i1)]) /\ ([tag |-> "B", ok |-> (i1 >= (-3))] # (IF (i1 < 0) THEN v2 ELSE v2)) /\ (v2' = [tag |-> "B", ok |-> ((IF (v2.tag = "A") THEN v2.n ELSE 2) > 1)]) /\ UNCHANGED <<i1>>
Next == (\E p \in (-1)..1 : A1(p)) \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((LET q3 == i1 IN (IF (v2.tag = "A") THEN v2.n ELSE (-1))) > i1)
Inv2 == ((-1) # ((IF (v2.tag = "A") THEN v2.n ELSE (-1)) + 0))
ACon1 == ((i1' = i1') /\ (((-3) % 1) \in (1..3)))
====
