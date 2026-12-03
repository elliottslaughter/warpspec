---- MODULE AssertAssume ----
\* An ASSUME whose Assert fails: TLC reports it could not evaluate the assumption (exit 10)
EXTENDS Naturals, TLC
CONSTANT Limit
VARIABLE x
ASSUME Assert(Limit > 5, "Limit is too small")
Init == x = 0
Next == x' = (x + 1) % Limit
====
