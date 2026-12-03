---- MODULE PrunedTruncated ----
\* Grow's only successor appends a 13th element, which Cap prunes. TLC checks TypeOK on it,
\* but the sequence's capacity of 12, which Cap gives it, cuts the successor short, so the
\* checker stops as an encoding overflow and names Grow from the initial state
EXTENDS Sequences, Naturals
VARIABLE s
Init == s = <<0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0>>
Grow == s' = Append(s, 1)
Next == Grow
TypeOK == s \in Seq(Nat)
Cap == Len(s) <= 12
====
