---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
LOCAL D1(a1) == ((-1) \div (-2))
TypeOK == (s1 \in Seq((-1)..1)) /\ (Len(s1) <= 2)
Bounds == (s1 \in Seq(0..0)) /\ (Len(s1) <= 2)
Init == (s1 = <<>>)
A1 == (s1' = Append(s1, D1(0)))
Next == A1
Spec == Init /\ [][Next]_vars
FoldInit == Init /\ Bounds
FoldNext == Next /\ (Bounds)'
FoldSpec == FoldInit /\ [][FoldNext]_vars
====
