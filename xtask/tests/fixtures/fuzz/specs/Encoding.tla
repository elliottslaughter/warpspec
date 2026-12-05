---- MODULE Encoding ----
\* s's 101 elements of 10 bits fill the widest sequence carrier warpspec has, so
\* Tail(Append(s, 0)) passes through a sequence no layout packs, however far the check
\* widens: TLC passes with 1 distinct state, warpspec stops with encoding_overflow, which
\* must never count as TLC's verdict
EXTENDS Naturals, Sequences
VARIABLE s
Init == s = [i \in 1..101 |-> 0]
Next == s' = Tail(Append(s, 0))
TypeOK == s \in Seq(0..1023)
Cap == Len(s) <= 101
Spec == Init /\ [][Next]_s
====
