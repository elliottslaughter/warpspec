---- MODULE Encoding ----
\* With no TypeOK, x's range comes from Init and Next, and warpspec encodes it from 0 up, so
\* the negative values Next counts down to are outside warpspec's encoding: TLC passes with
\* 4 distinct states, warpspec stops with encoding_overflow, which must never count as TLC's
\* verdict
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x' = IF x > -3 THEN x - 1 ELSE x
Inv == TRUE
Spec == Init /\ [][Next]_x
====
