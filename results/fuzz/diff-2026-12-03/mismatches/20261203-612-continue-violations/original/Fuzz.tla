---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, b2, f3
vars == <<f1, b2, f3>>
LOCAL D1(a1) == (2 % 3)
LOCAL D2(a2) == ((-3) \in ((-2)..(-2)))
TypeOK == (f1 \in [1..1 -> (-12)..15]) /\ (b2 \in BOOLEAN) /\ (f3 \in [1..1 -> (-13)..12])
Bounds == (f1 \in [1..1 -> 0..3]) /\ (b2 \in BOOLEAN) /\ (f3 \in [1..1 -> (-1)..0])
Init == (f1 = [k \in (1..1) |-> 0]) /\ (b2 = TRUE) /\ (f3 = [[k \in (1..1) |-> (-1)] EXCEPT ![1] = (-1)])
A1(p) == (\E q1 \in (DOMAIN f1) : (f1[q1] <= (IF (Len(<<(-1)>>) >= 2) THEN <<(-1)>>[2] ELSE 0))) /\ (2 > f3[1]) /\ (f1' = (IF (p = p) THEN [q2 \in (1..1) |-> f1[1]] ELSE f1)) /\ (f3' = [q3 \in (1..1) |-> ((-1) % 1)]) /\ UNCHANGED <<b2>>
A2(p) == (f1' = (IF (f3 = f3) THEN [f3 EXCEPT ![1] = 0] ELSE [q4 \in (1..1) |-> f1[1]])) /\ UNCHANGED <<b2, f3>>
Next == (\E p \in 0..0 : A1(p)) \/ (\E p \in (-1)..2 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((IF b2 THEN f1 ELSE f3) = f3)
Inv2 == ((f3 = f3) /\ (1 \in ((-2)..(-2))))
====
