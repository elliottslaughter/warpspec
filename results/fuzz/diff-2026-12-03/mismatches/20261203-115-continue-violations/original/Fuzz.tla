---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
LOCAL D1(a1) == ((LET q1 == a1 IN 1) # (-Len(s1)))
TypeOK == (s1 \in Seq((-13)..14)) /\ (Len(s1) <= 2)
Bounds == (s1 \in Seq((-1)..2)) /\ (Len(s1) <= 2)
Init == (s1 = <<>>)
A1 == ((\E q2 \in ((-2)..(-2)) : ((-1) >= q2)) \/ (s1 = s1)) /\ (\A q3 \in (1..2) : (\A q4 \in ((-1)..0) : (q4 # Len(s1)))) /\ (s1' = (IF (Len((IF (Len(s1) < 2) THEN Append(s1, 1) ELSE s1)) < 2) THEN Append((IF (Len(s1) < 2) THEN Append(s1, 1) ELSE s1), 4) ELSE (IF (Len(s1) < 2) THEN Append(s1, 1) ELSE s1)))
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((~((-2) # Len(s1))) /\ (s1 # s1))
Inv2 == (s1 # s1)
====
