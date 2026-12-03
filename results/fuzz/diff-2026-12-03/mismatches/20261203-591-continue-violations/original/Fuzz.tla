---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, f2, v3
vars == <<f1, f2, v3>>
LOCAL D1(a1) == (CHOOSE q3 \in ((-2)..2) : ((f1 = f2) \/ (q3 = 2)))
TypeOK == (f1 \in [1..2 -> (-15)..10]) /\ (f2 \in [1..2 -> (-15)..12]) /\ (v3 \in ([tag : {"A"}, n : (-15)..11] \cup [tag : {"B"}, ok : BOOLEAN]))
Bounds == (f1 \in [1..2 -> (-3)..(-2)]) /\ (f2 \in [1..2 -> (-3)..0]) /\ (v3 \in ([tag : {"A"}, n : (-3)..(-1)] \cup [tag : {"B"}, ok : BOOLEAN]))
Init == (f1 = [q1 \in (1..2) |-> (-2)]) /\ (f2 = [q2 \in (1..2) |-> (-3)]) /\ (v3 = [tag |-> "B", ok |-> TRUE])
A1(p) == ((IF (v3.tag = "A") THEN v3.n ELSE (-1)) \in (0..1)) /\ (f1' = [f1 EXCEPT ![2] = (-1)]) /\ (f2' = [q4 \in (1..2) |-> (IF (v3.tag = "A") THEN v3.n ELSE 1)]) /\ UNCHANGED <<v3>>
Next == (\E p \in 0..2 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == (\E q5 \in ((-1)..1) : (f1 # f1))
Inv2 == ((f2 = f2) /\ (1 <= (-3)))
====
