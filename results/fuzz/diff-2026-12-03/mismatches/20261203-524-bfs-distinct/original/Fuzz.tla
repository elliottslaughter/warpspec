---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, v2, f3
vars == <<b1, v2, f3>>
LOCAL D1(a1) == ([f3 EXCEPT ![1] = f3[1]] = (IF (f3[1] > (IF (v2.tag = "A") THEN v2.n ELSE 4)) THEN f3 ELSE f3))
LOCAL D2(a2) == (4 > f3[1])
TypeOK == (b1 \in BOOLEAN) /\ (v2 \in ([tag : {"A"}, n : (-13)..14] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (f3 \in [1..1 -> (-12)..14])
Bounds == (b1 \in BOOLEAN) /\ (v2 \in ([tag : {"A"}, n : (-1)..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (f3 \in [1..1 -> 0..2])
Init == (b1 \in BOOLEAN) /\ (v2 = [tag |-> "A", n |-> 2]) /\ (f3 = [k \in (1..1) |-> 1])
A1(p) == (f3 # (IF b1 THEN f3 ELSE f3)) /\ ((IF (<<1>> = <<>>) THEN 1 ELSE Head(<<1>>)) >= (p % 1)) /\ (b1' = D1((IF (Len(<<2>>) >= 2) THEN <<2>>[2] ELSE (-1)))) /\ (f3' = (IF (1 >= (IF (v2.tag = "A") THEN v2.n ELSE (-3))) THEN (IF ((IF (v2.tag = "A") THEN v2.n ELSE 2) <= (IF (v2.tag = "A") THEN v2.n ELSE (-3))) THEN f3 ELSE f3) ELSE (IF (f3[1] > (-4)) THEN f3 ELSE f3))) /\ UNCHANGED <<v2>>
A2 == (\A q1 \in (0..0) : (b1 \/ (f3[1] # f3[1]))) /\ (f3' = [q2 \in (1..1) |-> (f3[1] \div (-3))]) /\ UNCHANGED <<b1, v2>>
Next == (\E p \in 0..0 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (3 # f3[1])
====
