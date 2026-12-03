---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, s2
vars == <<r1, s2>>
D1(a1) == ((-1) >= (-3))
D2(a2) == 0
TypeOK == (r1 \in [a : (-13)..12, b : BOOLEAN]) /\ (s2 \in Seq((-13)..13)) /\ (Len(s2) <= 1)
Bounds == (r1 \in [a : (-1)..0, b : BOOLEAN]) /\ (s2 \in Seq((-1)..1)) /\ (Len(s2) <= 1)
Init == (r1 = [a |-> (-1), b |-> FALSE]) /\ (s2 = <<1>>)
A1(p) == ((\E q1 \in ((-2)..0) : (Len(s2) < 1)) /\ (s2 # s2)) /\ (s2 # SelectSeq(s2, D1)) /\ (s2' = (IF (r1 = r1) THEN SelectSeq(s2, D1) ELSE (IF (p >= r1.a) THEN s2 ELSE s2))) /\ UNCHANGED <<r1>>
Next == (\E p \in 0..0 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ ((-3) >= 4))
Inv2 == ((s2 = s2) /\ (2 < 2))
====
