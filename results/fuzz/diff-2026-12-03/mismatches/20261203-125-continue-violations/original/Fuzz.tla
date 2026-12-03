---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, f2
vars == <<s1, f2>>
LOCAL D1(a1) == ((-4) % 1)
D2(a2) == D1((a2 - a2))
TypeOK == (s1 \in Seq((-3)..(-1))) /\ (Len(s1) <= 1) /\ (f2 \in [1..1 -> 0..3])
Bounds == (s1 \in Seq((-3)..(-1))) /\ (Len(s1) <= 1) /\ (f2 \in [1..1 -> 0..3])
Init == (s1 = <<(-3)>>) /\ (f2 = [q1 \in (1..1) |-> 3])
A1 == ((\A q2 \in (DOMAIN f2) : (f2[q2] <= 0)) /\ ((-4) >= (-2))) /\ (f2' = [f2 EXCEPT ![1] = (4 \div 3)]) /\ UNCHANGED <<s1>>
A2(p) == (s1' = SubSeq((IF (Len(s1) < 1) THEN Append(s1, (-3)) ELSE s1), 1, (IF (0 <= Len((IF (Len(s1) < 1) THEN Append(s1, (-3)) ELSE s1))) THEN 0 ELSE Len((IF (Len(s1) < 1) THEN Append(s1, (-3)) ELSE s1))))) /\ UNCHANGED <<f2>>
A3 == (f2[1] <= f2[1]) /\ UNCHANGED <<s1, f2>>
Next == A1 \/ (\E p \in 0..1 : A2(p)) \/ A3
Spec == Init /\ [][Next]_vars
Inv1 == ((LET q3 == f2[1] IN 3) \in ((-3)..(-2)))
Inv2 == (\E q4 \in (DOMAIN f2) : (f2[q4] <= (q4 \div 1)))
Con1 == (~(<<0>> = s1))
ACon1 == ((s1' = s1') /\ (~((-3) <= f2[1])))
====
