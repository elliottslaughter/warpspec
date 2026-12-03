---- MODULE Encoding ----
\* With no TypeOK, v's shape comes from Init alone, so the longer tuple Next builds is
\* outside warpspec's encoding: TLC passes with 2 distinct states, warpspec stops with
\* encoding_overflow, which must never count as TLC's verdict
EXTENDS Naturals, Sequences
VARIABLE v
Init == v = <<1>>
Next == v = <<1>> /\ v' = <<1, 2>>
Inv == TRUE
Spec == Init /\ [][Next]_v
====
