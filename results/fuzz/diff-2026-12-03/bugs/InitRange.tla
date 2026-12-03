---- MODULE InitRange ----
EXTENDS Integers
VARIABLES i
Init == i = -1
Next == UNCHANGED i
\* Init violates Inv; with the CONSTRAINT, warpspec stops on Init's encoding instead
Bounds == i \in -1..-1
Inv == i > 0
====
