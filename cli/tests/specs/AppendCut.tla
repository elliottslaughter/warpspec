---- MODULE AppendCut ----
\* Each action appends to a sequence already as long as warpspec makes room for, and TLC
\* reports Inv on the 13-element successor: under AppendCutFold, whose LenBound prunes it
\* after Fold's guard holds on it, and under AppendCutPrune, whose EvenX prunes it
EXTENDS Integers, Sequences
VARIABLES s, x
Init == s = <<0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0>> /\ x = 0
Fold == s' = Append(s, 0) /\ Len(s') > 12 /\ x' = x
Prune == s' = Append(s, 0) /\ x' = 1
LenBound == Len(s) <= 12
EvenX == x % 2 = 0
TypeOK == s \in Seq(Int)
Inv == ~(Len(s) > 12)
====
