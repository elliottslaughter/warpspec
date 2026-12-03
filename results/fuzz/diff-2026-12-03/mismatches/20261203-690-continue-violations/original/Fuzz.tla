---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, b2
vars == <<s1, b2>>
D1(a1) == (<<>> = s1)
TypeOK == (s1 \in Seq((-13)..14)) /\ (Len(s1) <= 2) /\ (b2 \in BOOLEAN)
Bounds == (s1 \in Seq((-1)..2)) /\ (Len(s1) <= 2) /\ (b2 \in BOOLEAN)
Init == (s1 = <<1>>) /\ (b2 = FALSE)
A1 == ((-0) > Len(s1)) /\ (s1' = (IF (Len(SelectSeq(<<1, (-3)>>, D1)) < 2) THEN Append(SelectSeq(<<1, (-3)>>, D1), (CHOOSE q1 \in ((-2)..1) : ((q1 < 0) \/ (q1 = 1)))) ELSE SelectSeq(<<1, (-3)>>, D1))) /\ (b2' = (\A q2 \in ((-2)..0) : (3 <= (-1))))
A2(p) == ((4 = Len(s1)) /\ ((p > Len(s1)) => (2 < 3))) /\ UNCHANGED <<s1, b2>>
A3 == ((Len(s1) # 3) \/ (((-3) < Len(s1)) /\ (Len(s1) < 0))) /\ (Len(s1) >= 0) /\ (s1' = s1) /\ (b2' \in BOOLEAN)
Next == A1 \/ (\E p \in 0..0 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == D1((Len(s1) * (-2)))
Inv2 == ((s1 = s1) /\ (((-2) + (-3)) >= (4 - 3)))
====
