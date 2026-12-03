---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, f2
vars == <<b1, f2>>
TypeOK == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-1)..0])
Bounds == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-1)..0])
Init == (b1 = FALSE) /\ (f2 = [[k \in (1..2) |-> (-1)] EXCEPT ![2] = 0])
A1(p) == ((f2[1] \in (0..1)) /\ ((-4) \in ((-3)..(-3)))) /\ (b1' = ((p + 4) > (0 % 1))) /\ (f2' = f2)
A2 == (\E q1 \in ((-3)..(-2)) : (1 \in (0..0))) /\ (f2' = (IF ((-3) = 3) THEN [q2 \in (1..2) |-> 4] ELSE [f2 EXCEPT ![2] = 2])) /\ UNCHANGED <<b1>>
Next == (\E p \in (-1)..0 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (0 <= f2[1])
Inv2 == (((-3) <= f2[1]) \/ (0 <= 3))
Con1 == ((f2 = f2) /\ ((-1) < 3))
====
