---- MODULE RankFingerprint ----
EXTENDS Naturals
VARIABLES p, j, x
Init == p \in 1..5000 /\ j = 0 /\ x = {1}
Over == j = 0 /\ p = 1 /\ p' = p /\ j' = 1 /\ x' = {1, "a"}
Fill == j = 0 /\ p > 2 /\ p' = p /\ j' \in 1..(IF p <= 1024 THEN 4 ELSE 8) /\ x' = {1}
Stay == j > 0 /\ UNCHANGED <<p, j, x>>
Next == Over \/ Fill \/ Stay
Bad == ~(p = 4999 /\ j = 1)
====
