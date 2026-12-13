---- MODULE RuntimePrintPruned ----
\* Next prints, and Inv fails on x = 2, which Con prunes; TLC still checks Inv there, so the
\* search stops on it and both trace walks repeat the steps
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x < 3 /\ PrintT(<<"step", x>>) /\ x' = x + 1
Con == x < 2
Inv == x < 2
====
