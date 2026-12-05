---- MODULE SparseLiveOrder ----
\* msgs is a sparse set of tuples whose strings TLC interns "zz" before "aa", so TLC takes
\* <<"zz", 0>> before <<"aa", 0>>, where their packed order puts "aa" first. The fairness of
\* Recv searches msgs's 16 slots in one loop, in TLC's order: its ENABLED and step atoms find
\* the "zz" witness first and never evaluate the "aa" member's guard, which divides by 0.
\* Next takes Recv's steps without the guard, so only the atoms read it, and TLC finds no
\* error, where a search in packed order would
EXTENDS Naturals
VARIABLES msgs, n
vars == <<msgs, n>>
TypeOK == /\ msgs \subseteq ({"zz", "aa"} \X (0..3000))
          /\ n \in 0..3
Init == msgs = {<<"zz", 0>>, <<"aa", 0>>} /\ n = 0
Ok(m) == IF m[1] = "aa" THEN 1 \div m[2] > 0 ELSE TRUE
Step == n' = (n + 1) % 4 /\ UNCHANGED msgs
Recv == \E m \in msgs : Ok(m) /\ Step
Spec == Init /\ [][Step]_vars /\ WF_vars(Recv)
Done == []<>(n = 3)
====
