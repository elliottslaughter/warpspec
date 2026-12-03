---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, v2, r3
vars == <<s1, v2, r3>>
LOCAL D1(a1) == (IF (s1 = <<>>) THEN 4 ELSE Head(s1))
D2(a2) == (4 > 3)
TypeOK == (s1 \in Seq((-1)..0)) /\ (Len(s1) <= 2) /\ (v2 \in ([tag : {"A"}, n : (-1)..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (r3 \in [a : 0..3, b : BOOLEAN])
Bounds == (s1 \in Seq((-1)..0)) /\ (Len(s1) <= 2) /\ (v2 \in ([tag : {"A"}, n : (-1)..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (r3 \in [a : 0..3, b : BOOLEAN])
Init == (s1 = <<(-1)>>) /\ (v2 = [tag |-> "B", ok |-> FALSE]) /\ (r3 = [a |-> 1, b |-> TRUE])
A1 == ((LET q1 == r3.a IN r3.a) \in ((-1)..0)) /\ (s1' = SelectSeq(s1, D2)) /\ (r3' = r3) /\ UNCHANGED <<v2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (r3.a <= (-1))
Inv2 == (2 = (IF (v2.tag = "A") THEN v2.n ELSE 2))
====
