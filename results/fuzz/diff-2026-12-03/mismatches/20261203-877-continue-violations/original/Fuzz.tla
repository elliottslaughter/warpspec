---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2
vars == <<r1, s2>>
LOCAL D1(a1) == ((Len(s2) = a1) /\ ((-4) <= r1.a))
D2(a1) == (SelectSeq(s2, D1) = (IF (Len(<<>>) < 2) THEN Append(<<>>, 0) ELSE <<>>))
D3(a3) == ((LET q1 == Len(s2) IN Len(s2)) + Len(s2))
TypeOK == (r1 \in [a : (-13)..13, b : BOOLEAN]) /\ (s2 \in Seq((-13)..13)) /\ (Len(s2) <= 2)
Bounds == (r1 \in [a : (-1)..1, b : BOOLEAN]) /\ (s2 \in Seq((-1)..1)) /\ (Len(s2) <= 2)
Init == (r1 = [a |-> 1, b |-> TRUE]) /\ (s2 = <<(-1)>>)
A1(p) == (r1' = [r1 EXCEPT !.b = r1.b]) /\ (s2' = s2)
A2(p) == (2 >= (p % 4)) /\ (r1' = (IF (r1.b => (Len(s2) = (-3))) THEN r1 ELSE [r1 EXCEPT !.b = r1.b])) /\ UNCHANGED <<s2>>
Next == (\E p \in 0..2 : A1(p)) \/ (\E p \in 0..1 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((CHOOSE q2 \in ((-1)..1) : ((3 = Len(s2)) \/ (q2 = 1))) \in (0..0))
Inv2 == ((Len(s2) % 4) = (Len(s2) - 2))
====
