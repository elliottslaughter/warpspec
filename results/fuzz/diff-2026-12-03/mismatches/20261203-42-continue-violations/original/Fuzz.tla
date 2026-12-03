---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, b2, b3
vars == <<s1, b2, b3>>
TypeOK == (s1 \in Seq(0..3)) /\ (Len(s1) <= 2) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Bounds == (s1 \in Seq(0..3)) /\ (Len(s1) <= 2) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Init == (s1 = <<>>) /\ (b2 = TRUE) /\ (b3 = TRUE)
A1 == (((-4) % 1) > (IF (s1 = <<>>) THEN 2 ELSE Head(s1))) /\ (Len(s1) # 2) /\ (b2' \in BOOLEAN) /\ (b3' = (((Len(s1) >= 4) /\ (4 = 0)) \/ (((-3) < 0) => (0 # 0)))) /\ UNCHANGED <<s1>>
A2 == (b2' = (b2 => (\A q1 \in (1..3) : (q1 = q1)))) /\ (b3' \in BOOLEAN) /\ UNCHANGED <<s1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s1) > (LET q2 == (-2) IN 1))
Inv2 == ((IF (Len(<<2, 0>>) < 2) THEN Append(<<2, 0>>, (-2)) ELSE <<2, 0>>) = (IF (Len(s1) < 2) THEN Append(s1, (-4)) ELSE s1))
====
