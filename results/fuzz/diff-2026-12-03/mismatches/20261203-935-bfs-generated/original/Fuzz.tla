---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, b2, b3
vars == <<i1, b2, b3>>
TypeOK == (i1 \in (-14)..13) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Bounds == (i1 \in (-2)..1) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Init == (i1 = (-1)) /\ (b2 = TRUE) /\ (b3 \in BOOLEAN)
A1(p) == ((-3) < (CHOOSE q1 \in (0..0) : ((q1 = p) \/ (q1 = 0)))) /\ (i1' = ((1 - i1) \div (-2))) /\ UNCHANGED <<b2, b3>>
A2 == (i1 <= (4 % 2)) /\ (0 = i1) /\ (i1' \in (i1..(i1 + 1))) /\ (b2' = (i1 <= (IF (Len(<<0>>) >= 2) THEN <<0>>[2] ELSE (-3)))) /\ (b3' = ((IF (<<0>> = <<>>) THEN 4 ELSE Head(<<0>>)) < (-1)))
A3(p) == ((3 > p) /\ (p # (-4))) /\ (((-4) # p) \/ (3 >= i1)) /\ (i1' = 0) /\ (b2' \in BOOLEAN) /\ (b3' = (~(i1 >= p)))
Next == (\E p \in (-1)..2 : A1(p)) \/ A2 \/ (\E p \in 0..2 : A3(p))
Spec == Init /\ [][Next]_vars
====
