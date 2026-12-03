---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2
vars == <<r1, s2>>
TypeOK == (r1 \in [a : (-12)..14, b : BOOLEAN]) /\ (s2 \in Seq((-12)..15)) /\ (Len(s2) <= 1)
Bounds == (r1 \in [a : 0..2, b : BOOLEAN]) /\ (s2 \in Seq(0..3)) /\ (Len(s2) <= 1)
Init == (r1 = [a |-> 1, b |-> TRUE]) /\ (s2 = <<0>>)
A1 == (4 >= (IF (s2 = <<>>) THEN (-2) ELSE Head(s2))) /\ ((IF ((-4) # r1.a) THEN r1.a ELSE (-3)) <= (-2)) /\ (r1' = [r1 EXCEPT !.b = ((-1) = 3)]) /\ (s2' = (IF (s2 = <<>>) THEN s2 ELSE Tail(s2)))
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((s2 = s2) /\ (~(~((-3) = (-1)))))
Inv2 == ((CHOOSE q1 \in ((-1)..3) : ((Len(s2) # 4) \/ (q1 = 3))) > Len(s2))
====
