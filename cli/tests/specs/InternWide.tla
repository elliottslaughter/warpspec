---- MODULE InternWide ----
\* InternSym's sets of sets, too wide for a bitset and so held as interned handles, with a
\* level of more than a block's 1,024 states, so the level runs as two blocks on two workers
EXTENDS Naturals, FiniteSets, TLC

CONSTANT P
VARIABLE groups

Cells == P \X (1..7)

Init == groups = {}

Next == /\ Cardinality(groups) < 4
        /\ \E p \in P, k \in 1..7 :
              LET S == Cells \ {<<p, k>>, <<p, (k % 7) + 1>>}
              IN /\ S \notin groups
                 /\ groups' = groups \cup {S}

TypeOK == groups \subseteq SUBSET Cells

Perms == Permutations(P)
====
