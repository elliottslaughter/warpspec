---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1
vars == <<i1>>
TypeOK == (i1 \in (-15)..10)
Bounds == (i1 \in (-3)..(-2))
Init == (i1 \in ((-3)..(-2)))
A1 == (i1 >= i1) /\ UNCHANGED <<i1>>
A2 == ((i1 >= i1) /\ (4 # i1)) /\ (i1' = (IF (i1 < i1) THEN (CHOOSE q1 \in (0..1) : ((i1 >= 2) \/ (q1 = 1))) ELSE (-2)))
A3(p) == (i1' = (IF (<<(-2)>> = <<>>) THEN (-1) ELSE Head(<<(-2)>>)))
Next == A1 \/ A2 \/ (\E p \in 0..1 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == (((i1 > i1) \/ (i1 < i1)) /\ (i1 >= (-2)))
====
