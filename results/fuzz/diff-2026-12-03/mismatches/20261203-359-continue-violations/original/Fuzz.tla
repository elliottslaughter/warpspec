---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, f2, s3
vars == <<f1, f2, s3>>
TypeOK == (f1 \in [1..1 -> (-14)..13]) /\ (f2 \in [1..1 -> (-14)..12]) /\ (s3 \in Seq((-13)..13)) /\ (Len(s3) <= 1)
Bounds == (f1 \in [1..1 -> (-2)..1]) /\ (f2 \in [1..1 -> (-2)..0]) /\ (s3 \in Seq((-1)..1)) /\ (Len(s3) <= 1)
Init == (f1 = [[k \in (1..1) |-> (-1)] EXCEPT ![1] = (-1)]) /\ (f2 = [[k \in (1..1) |-> (-1)] EXCEPT ![1] = (-2)]) /\ (s3 = <<1>>)
A1(p) == (1 > p) /\ UNCHANGED <<f1, f2, s3>>
A2 == ([f2 EXCEPT ![1] = 4] # f2) /\ ((f1[1] >= 4) /\ (\A q1 \in (DOMAIN s3) : (s3[q1] <= 4))) /\ (f1' = [q2 \in (1..1) |-> (Len(s3) + f1[1])]) /\ (f2' = [f2 EXCEPT ![1] = ((-2) \div 2)]) /\ UNCHANGED <<s3>>
A3(p) == (~((-1) > (-4))) /\ ((Len(s3) < p) \/ (Len(s3) = f1[1])) /\ (f1' = f2) /\ (f2' = (IF (f2[1] > Len(s3)) THEN (IF (p <= (-1)) THEN f1 ELSE f2) ELSE [q3 \in (1..1) |-> f1[1]])) /\ (s3' = (IF (Len(s3) < 1) THEN Append(s3, (3 % 2)) ELSE s3))
Next == (\E p \in (-1)..2 : A1(p)) \/ A2 \/ (\E p \in (-1)..2 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((s3 = s3) /\ ((-2) <= (3 * (-1))))
Inv2 == (\A q4 \in (DOMAIN f1) : (Len(s3) \in ((-3)..0)))
Con1 == (\A q5 \in (DOMAIN f2) : (f2[q5] <= (LET q6 == Len(s3) IN f1[1])))
ACon1 == ((s3' = s3') /\ (\E q7 \in (DOMAIN s3) : (s3[q7] <= 4)))
====
