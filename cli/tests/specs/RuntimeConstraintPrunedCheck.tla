---- MODULE RuntimeConstraintPrunedCheck ----
\* Con prunes x = 1, where TLC still checks Safe and reports it violated; a model running
\* TLC's operators leaves out the checks of a pruned successor, so warpspec refuses
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x = 0 /\ x' = 1
Con == x # 1 /\ TLCSet(0, x)
Safe == x # 1
====
