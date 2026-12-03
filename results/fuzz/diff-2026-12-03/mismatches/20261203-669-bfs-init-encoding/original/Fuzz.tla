---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, f2
vars == <<b1, f2>>
TypeOK == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-15)..10])
Bounds == (b1 \in BOOLEAN) /\ (f2 \in [1..2 -> (-3)..(-2)])
Init == (b1 \in BOOLEAN) /\ (f2 = [[k \in (1..2) |-> (-3)] EXCEPT ![2] = (-2)])
A1 == (~(2 <= (-2))) /\ (\A q1 \in (0..0) : (b1 => b1)) /\ (f2' = [q2 \in (1..2) |-> 2]) /\ UNCHANGED <<b1>>
A2 == ((IF (Len(<<1>>) >= 2) THEN <<1>>[2] ELSE (-4)) = (IF ((-2) > f2[2]) THEN (-4) ELSE f2[2])) /\ (b1' = ((-1) > 3)) /\ (f2' = f2)
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (f2[2] >= (-1))
====
