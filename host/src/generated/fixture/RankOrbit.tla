---- MODULE RankOrbit ----
\* The fixture of generated.rs's unit tests of a level that only ranks its errors: Init's (a, 0)
\* steps to (a, 1), which holds Holds, and (b, 1), which fails it. Under the SYMMETRY they are
\* one orbit, with one fingerprint. rank_orbit.rs is tla-gpu-gen's model of this spec and its cfg
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, y
Init == x = a /\ y = 0
Next == \/ y = 0 /\ x' \in {a, b} /\ y' = 1
        \/ y = 1 /\ UNCHANGED <<x, y>>
Holds == y = 0 \/ x = a
Perms == Permutations({a, b})
====
