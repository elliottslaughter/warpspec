---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, f2
vars == <<r1, f2>>
LOCAL D1(a1) == (CHOOSE q2 \in ((-2)..2) : ((4 < f2[1]) \/ (q2 = 2)))
LOCAL D2(a2) == ((-4) <= a2)
TypeOK == (r1 \in [a : (-15)..10, b : BOOLEAN]) /\ (f2 \in [1..1 -> (-12)..13])
Bounds == (r1 \in [a : (-3)..(-2), b : BOOLEAN]) /\ (f2 \in [1..1 -> 0..1])
Init == (r1 = [a |-> (-3), b |-> FALSE]) /\ (f2 = [q1 \in (1..1) |-> 0])
A1 == (r1' = (IF D2(r1.a) THEN r1 ELSE [r1 EXCEPT !.a = (-2)])) /\ UNCHANGED <<f2>>
A2 == (0 # (-4)) /\ (r1' = (IF (((-1) >= r1.a) /\ r1.b) THEN r1 ELSE [r1 EXCEPT !.b = (4 <= 4)])) /\ (f2' = (IF D2(f2[1]) THEN [f2 EXCEPT ![1] = 3] ELSE [q3 \in (1..1) |-> q3]))
A3 == ((1 > r1.a) \/ (\A q4 \in (DOMAIN f2) : (f2[q4] # 0))) /\ (r1.a > 3) /\ (r1' = [a |-> (CHOOSE q5 \in ((-2)..(-1)) : (r1.b \/ (q5 = (-1)))), b |-> r1.b]) /\ UNCHANGED <<f2>>
Next == A1 \/ A2 \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((f2 = f2) /\ (1 < (-1)))
Inv2 == ((IF r1.b THEN (-4) ELSE r1.a) >= f2[1])
ACon1 == (\E q6 \in (1..2) : (r1'.a > q6))
====
