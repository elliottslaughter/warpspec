---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES v1, r2, s3
vars == <<v1, r2, s3>>
LOCAL D1(a1) == Len(s3)
LOCAL D2(a2) == (a2 <= a2)
TypeOK == (v1 \in ([tag : {"A"}, n : (-12)..14] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (r2 \in [a : (-15)..11, b : BOOLEAN]) /\ (s3 \in Seq((-15)..10)) /\ (Len(s3) <= 1)
Bounds == (v1 \in ([tag : {"A"}, n : 0..2] \cup [tag : {"B"}, ok : BOOLEAN])) /\ (r2 \in [a : (-3)..(-1), b : BOOLEAN]) /\ (s3 \in Seq((-3)..(-2))) /\ (Len(s3) <= 1)
Init == (v1 = [tag |-> "B", ok |-> TRUE]) /\ (r2 = [a |-> (-1), b |-> TRUE]) /\ (s3 = <<(-2)>>)
A1(p) == ((s3 = <<>>) /\ (v1.tag = "A")) /\ (v1.tag = "A") /\ (r2' = [r2 EXCEPT !.a = (p % 3)]) /\ (s3' = SubSeq(s3, 1, (IF (2 <= Len(s3)) THEN 2 ELSE Len(s3)))) /\ UNCHANGED <<v1>>
A2(p) == (~(Len(s3) <= (-1))) /\ ((r2.a <= 4) => (r2.a = (IF (v1.tag = "A") THEN v1.n ELSE 3))) /\ (s3' = (IF ((Len(SelectSeq(s3, D2)) + Len(s3)) <= 1) THEN (SelectSeq(s3, D2) \o s3) ELSE SelectSeq(s3, D2))) /\ UNCHANGED <<v1, r2>>
Next == (\E p \in (-1)..0 : A1(p)) \/ (\E p \in (-1)..0 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ([tag |-> "B", ok |-> (Len(s3) >= 1)] # v1)
Inv2 == ((v1 = v1) /\ ((3 * 1) \in (0..1)))
====
