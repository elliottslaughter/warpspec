---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, f2
vars == <<r1, f2>>
D1(a1) == (a1 > (-2))
TypeOK == (r1 \in [a : (-15)..10, b : BOOLEAN]) /\ (f2 \in [1..2 -> (-14)..12])
Bounds == (r1 \in [a : (-3)..(-2), b : BOOLEAN]) /\ (f2 \in [1..2 -> (-2)..0])
Init == (r1 = [a |-> (-3), b |-> FALSE]) /\ (f2 = [q1 \in (1..2) |-> 0])
A1 == (\E q2 \in ((-3)..(-1)) : (f2[2] = 2)) /\ ((CHOOSE q3 \in ((-1)..0) : ((r1.a <= f2[2]) \/ (q3 = 0))) < f2[2]) /\ (r1' = [r1 EXCEPT !.a = (r1.a % 3)]) /\ (f2' = [f2 EXCEPT ![1] = f2[2]])
A2(p) == (~(p <= f2[2])) /\ (p # f2[1]) /\ (r1' = [a |-> p, b |-> ((r1.a > 2) => (p <= 0))]) /\ (f2' = (IF (f2[1] \in ((-1)..0)) THEN [q4 \in (1..2) |-> 3] ELSE f2))
Next == A1 \/ (\E p \in (-1)..2 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((r1 = r1) /\ ((IF (<<(-1)>> = <<>>) THEN (-1) ELSE Head(<<(-1)>>)) \in (0..1)))
Inv2 == ([r1 EXCEPT !.a = 1] = [r1 EXCEPT !.a = (-2)])
Con1 == ((r1.a \div (-3)) \in (1..4))
====
