---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
TypeOK == (s1 \in Seq((-14)..12)) /\ (Len(s1) <= 1)
Bounds == (s1 \in Seq((-2)..0)) /\ (Len(s1) <= 1)
Init == (s1 = <<>>)
A1(p) == UNCHANGED <<s1>>
A2 == (s1' = s1)
A3 == (s1' = (IF ((-4) = 2) THEN (IF (Len(<<(-2), (-1)>>) < 1) THEN Append(<<(-2), (-1)>>, Len(s1)) ELSE <<(-2), (-1)>>) ELSE (IF (Len(<<>>) < 1) THEN Append(<<>>, Len(s1)) ELSE <<>>)))
Next == (\E p \in 0..2 : A1(p)) \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (~(<<1, 1>> # s1))
Inv2 == ((s1 = s1) /\ ((-3) >= 3))
====
