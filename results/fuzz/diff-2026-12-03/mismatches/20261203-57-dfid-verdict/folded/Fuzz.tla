---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1
vars == <<s1>>
LOCAL D1(a1) == ((-1) \div (-2))
TypeOK == (s1 \in Seq((-3)..1)) /\ (Len(s1) <= 2)
Bounds == (s1 \in Seq((-2)..0)) /\ (Len(s1) <= 2)
Init == (s1 = <<>>)
A1(p) == (s1' = Append(<<>>, D1(0)))
Next == (\E p \in (-1)..0 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == (\A q1 \in (DOMAIN s1) : FALSE)
FoldInit == Init /\ Bounds
FoldNext == Next /\ (Bounds)'
FoldSpec == FoldInit /\ [][FoldNext]_vars
====
