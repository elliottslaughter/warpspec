---- MODULE CodeLimit ----
\* A message set over 400 values, each received by marking its slot of a function. As a
\* bitset every action unrolls per value, over 1 MB of code: under the default --max-code-mb
\* it generates so, and under --max-code-mb 1 the set is held as interned handles instead,
\* where Recv's EXCEPT at a member is refused
EXTENDS Naturals

VARIABLES msgs, got, sent

vars == <<msgs, got, sent>>

Init == msgs = {} /\ got = [v \in 1..400 |-> FALSE] /\ sent = FALSE

Send == ~sent /\ sent' = TRUE /\ \E v \in 1..400 : msgs' = {v} /\ UNCHANGED got

Recv == \E m \in msgs : msgs' = msgs \ {m} /\ got' = [got EXCEPT ![m] = TRUE] /\ UNCHANGED sent

Done == sent /\ msgs = {} /\ UNCHANGED vars

Next == Send \/ Recv \/ Done
====
