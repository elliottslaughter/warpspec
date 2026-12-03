---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, b2, i3
vars == <<i1, b2, i3>>
TypeOK == (i1 \in (-3)..1) /\ (b2 \in BOOLEAN) /\ (i3 \in (-3)..0)
Bounds == (i1 \in (-3)..1) /\ (b2 \in BOOLEAN) /\ (i3 \in (-3)..0)
Init == (i1 \in ((-3)..0)) /\ (b2 \in BOOLEAN) /\ (i3 \in ((-3)..(-3)))
A1 == (\A q1 \in ((-3)..(-3)) : ((-2) = (-2))) /\ (i1' = 3) /\ (b2' = (i3 <= (-1))) /\ (i3' = 2)
A2 == (i3 = (-1)) /\ (((-1) % 1) = (IF (Len(<<1>>) >= 2) THEN <<1>>[2] ELSE (-3))) /\ (i1' = (LET q2 == (CHOOSE q3 \in ((-2)..(-1)) : (b2 \/ (q3 = (-1)))) IN (IF (<<(-1)>> = <<>>) THEN (-4) ELSE Head(<<(-1)>>)))) /\ (i3' = ((i1 - 2) - i1)) /\ UNCHANGED <<b2>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (i1 > (-(-3)))
Con1 == (~(i1 > 3))
====
