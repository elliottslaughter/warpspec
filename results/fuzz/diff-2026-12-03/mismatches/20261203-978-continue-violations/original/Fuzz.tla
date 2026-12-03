---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, s2, f3
vars == <<f1, s2, f3>>
TypeOK == (f1 \in [1..2 -> (-15)..12]) /\ (s2 \in Seq((-15)..11)) /\ (Len(s2) <= 1) /\ (f3 \in [1..2 -> (-14)..11])
Bounds == (f1 \in [1..2 -> (-3)..0]) /\ (s2 \in Seq((-3)..(-1))) /\ (Len(s2) <= 1) /\ (f3 \in [1..2 -> (-2)..(-1)])
Init == (f1 = [k \in (1..2) |-> (-1)]) /\ (s2 = <<>>) /\ (f3 = [q1 \in (1..2) |-> (-1)])
A1 == (f1' = f3) /\ (s2' = (IF ((Len(s2) + Len((IF (Len(<<Len(s2), 2>>) < 1) THEN Append(<<Len(s2), 2>>, Len(s2)) ELSE <<Len(s2), 2>>))) <= 1) THEN (s2 \o (IF (Len(<<Len(s2), 2>>) < 1) THEN Append(<<Len(s2), 2>>, Len(s2)) ELSE <<Len(s2), 2>>)) ELSE s2)) /\ UNCHANGED <<f3>>
A2(p) == (f1' = [f3 EXCEPT ![1] = (p \div 3)]) /\ (s2' = (IF (Len(s2) < 1) THEN Append(s2, (IF (Len(s2) > Len(s2)) THEN (-1) ELSE f1[1])) ELSE s2)) /\ (f3' = [f1 EXCEPT ![2] = p])
Next == A1 \/ (\E p \in 0..1 : A2(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((IF ((-4) = Len(s2)) THEN f3 ELSE f3) = [q2 \in (1..2) |-> (-3)])
Inv2 == (Len(s2) > Len(s2))
====
