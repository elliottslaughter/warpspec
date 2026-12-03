---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, f2, f3
vars == <<f1, f2, f3>>
LOCAL D1(a1) == ((LET q2 == (-4) IN q2) \in (0..1))
TypeOK == (f1 \in [1..2 -> (-13)..12]) /\ (f2 \in [1..2 -> (-15)..11]) /\ (f3 \in [1..1 -> (-13)..12])
Bounds == (f1 \in [1..2 -> (-1)..0]) /\ (f2 \in [1..2 -> (-3)..(-1)]) /\ (f3 \in [1..1 -> (-1)..0])
Init == (f1 = [q1 \in (1..2) |-> 0]) /\ (f2 = [[k \in (1..2) |-> (-2)] EXCEPT ![2] = (-2)]) /\ (f3 = [[k \in (1..1) |-> (-1)] EXCEPT ![1] = (-1)])
A1 == (f3[1] = 0) /\ (f3[1] <= 0) /\ (f2' = (IF (f2[2] = f2[1]) THEN [q3 \in (1..2) |-> (-1)] ELSE [f2 EXCEPT ![2] = f3[1]])) /\ UNCHANGED <<f1, f3>>
A2 == (f1' = [q4 \in (1..2) |-> 3]) /\ (f2' = (IF (\A q5 \in (DOMAIN f2) : (f2[q5] # (-1))) THEN (IF (f1[2] < (-4)) THEN f2 ELSE f1) ELSE (IF (f1[2] >= (-1)) THEN f2 ELSE f1))) /\ (f3' = (IF (((-2) # 3) /\ (f3[1] # f1[1])) THEN (IF (f2[1] = 0) THEN f3 ELSE f3) ELSE [q6 \in (1..1) |-> 2]))
A3 == D1((4 - f3[1])) /\ (f1' = f1) /\ (f2' = (IF (((-3) <= (-3)) \/ (3 = 2)) THEN [q7 \in (1..2) |-> 3] ELSE (IF (f3[1] < 2) THEN f2 ELSE f2))) /\ (f3' = f3)
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((f2[1] * 1) = 3)
Inv2 == (((0 <= 0) => (f2[2] > f3[1])) \/ (((-1) <= f3[1]) => (f2[1] = 1)))
====
