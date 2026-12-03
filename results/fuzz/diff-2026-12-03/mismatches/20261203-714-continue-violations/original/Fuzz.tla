---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, f2
vars == <<b1, f2>>
LOCAL D1(a1) == f2[1]
TypeOK == (b1 \in BOOLEAN) /\ (f2 \in [1..1 -> (-14)..13])
Bounds == (b1 \in BOOLEAN) /\ (f2 \in [1..1 -> (-2)..1])
Init == (b1 = TRUE) /\ (f2 = [[k \in (1..1) |-> (-1)] EXCEPT ![1] = (-1)])
A1 == ((IF (1 > 2) THEN f2 ELSE f2) # (IF (f2[1] < 0) THEN f2 ELSE f2)) /\ (b1' \in BOOLEAN) /\ UNCHANGED <<f2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((b1 = b1) /\ ((-1) >= 0))
Inv2 == ((b1 = b1) /\ (3 <= 0))
====
