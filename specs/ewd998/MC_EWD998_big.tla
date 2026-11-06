---- MODULE MC_EWD998_big ----
\* EWD998 under wider StateConstraint bounds: counter <= 4, pending <= 4, token.q <= 12
EXTENDS EWD998

BigConstraint ==
  /\ \A i \in Node : counter[i] <= 4 /\ pending[i] <= 4
  /\ token.q <= 12
====
