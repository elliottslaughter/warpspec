---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, b2, f3
vars == <<f1, b2, f3>>
D1(a1) == a1
LOCAL D2(a2) == f1[1]
TypeOK == (f1 \in [1..2 -> (-14)..11]) /\ (b2 \in BOOLEAN) /\ (f3 \in [1..2 -> (-13)..14])
Bounds == (f1 \in [1..2 -> (-2)..(-1)]) /\ (b2 \in BOOLEAN) /\ (f3 \in [1..2 -> (-1)..2])
Init == (f1 = [q1 \in (1..2) |-> (-2)]) /\ (b2 \in BOOLEAN) /\ (f3 = [[k \in (1..2) |-> (-1)] EXCEPT ![1] = 1])
A1 == ([q2 \in (1..2) |-> f1[2]] # [q3 \in (1..2) |-> 2]) /\ b2 /\ (b2' \in BOOLEAN) /\ (f3' = (IF (2 # 0) THEN f3 ELSE [q4 \in (1..2) |-> 1])) /\ UNCHANGED <<f1>>
A2 == (f1' = (IF ((3 > 1) => (f1[1] <= 3)) THEN [q5 \in (1..2) |-> 4] ELSE f3)) /\ (b2' \in BOOLEAN) /\ UNCHANGED <<f3>>
A3 == (f3[1] >= f1[2]) /\ (b2' = ((~(f3[1] # 0)) \/ (0 \in (0..0)))) /\ (f3' = [q6 \in (1..2) |-> 0]) /\ UNCHANGED <<f1>>
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == (4 <= f1[1])
Inv2 == (((-2) > (-1)) \/ (0 # f1[2]))
ACon1 == ((f1' = f1') /\ (\E q7 \in ((-1)..2) : (((-2) >= 3) \/ (q7 = 3))))
====
