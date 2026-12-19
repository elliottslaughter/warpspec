---- MODULE CodeLimit ----
\* A message set over 600 values, each received by marking its slot of a function if it is
\* past 300. As a bitset its code is over 1 MB: Send unrolls per value, and Recv, whose IF
\* assigns in both arms, forks at a member into two branches that are one slot's arms. Under
\* the default --max-code-mb it generates so, and under --max-code-mb 1 the set is held as
\* interned handles instead, where a loop over interned values cannot fork
EXTENDS Naturals

VARIABLES msgs, got, sent

vars == <<msgs, got, sent>>

Init == msgs = {} /\ got = [v \in 1..600 |-> FALSE] /\ sent = FALSE

Send == ~sent /\ sent' = TRUE /\ \E v \in 1..600 : msgs' = {v} /\ UNCHANGED got

Recv == \E m \in msgs : /\ msgs' = msgs \ {m}
                        /\ IF m > 300 THEN got' = [got EXCEPT ![m] = TRUE] ELSE got' = got
                        /\ UNCHANGED sent

Done == sent /\ msgs = {} /\ UNCHANGED vars

Next == Send \/ Recv \/ Done
====
