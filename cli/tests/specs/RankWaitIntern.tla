---- MODULE RankWaitIntern ----
\* RankWait with a nested sequence beside its state, which no packed layout holds, so the plain
\* search keeps its frontier as serialized records: each new state's q holds a sequence of j
\* copies of p
EXTENDS Naturals, Sequences, TLC
CONSTANTS a, b
VARIABLES x, p, j, q
Init == x = a /\ p \in 1..8192 /\ j = 0 /\ q = << >>
New == j = 0 /\ p < 8192 /\ x' = a /\ p' = p /\ j' \in 1..16 /\ q' = Append(q, [k \in 1..j' |-> p])
Copy == j = 0 /\ p = 8192 /\ x' = b /\ p' = 6000 /\ j' = 1 /\ q' = Append(q, <<6000>>)
Stay == j > 0 /\ UNCHANGED <<x, p, j, q>>
Next == New \/ Copy \/ Stay
First == x = a
Second == ~(p = 8191 /\ j = 16)
Third == ~(p = 1 /\ j = 1)
TypeOK == q \in Seq(Seq(Nat))
Perms == Permutations({a, b})
====
