---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, f2
vars == <<r1, f2>>
TypeOK == (r1 \in [a : (-12)..15, b : BOOLEAN]) /\ (f2 \in [1..2 -> (-14)..12])
Bounds == (r1 \in [a : 0..3, b : BOOLEAN]) /\ (f2 \in [1..2 -> (-2)..0])
Init == (r1 = [a |-> 2, b |-> FALSE]) /\ (f2 = [q1 \in (1..2) |-> (-1)])
A1(p) == (r1' = [r1 EXCEPT !.a = (r1.a % 2)]) /\ (f2' = [q2 \in (1..2) |-> p])
A2 == (r1' = (IF (~((-1) # f2[2])) THEN [r1 EXCEPT !.a = r1.a] ELSE [r1 EXCEPT !.b = r1.b])) /\ UNCHANGED <<f2>>
A3 == (r1' = [a |-> f2[1], b |-> r1.b]) /\ UNCHANGED <<f2>>
Next == (\E p \in 0..2 : A1(p)) \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((IF (<<(-1)>> = <<>>) THEN 4 ELSE Head(<<(-1)>>)) < f2[1])
====
