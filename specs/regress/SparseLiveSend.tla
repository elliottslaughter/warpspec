---- MODULE SparseLiveSend ----
\* Step sends `IF n = 2 THEN {} ELSE {[id |-> 2, sv |-> v]}` with a runtime n into the sparse
\* set msgs, a set over the 301 records its sv's range allows. ENABLED of Step stages that
\* union as Next does, its operand's 301 candidates and all, rather than refusing them as a
\* quantifier's domain past the 256 a liveness atom unrolls; Recv's fairness ranges over the
\* slots of msgs and stores at the received message's id
EXTENDS Naturals
VARIABLES msgs, k, got
vars == <<msgs, k, got>>
TypeOK == /\ msgs \subseteq [id : {1, 2}, sv : 0..5000]
          /\ k \in 0..300
          /\ got \in [{1, 2} -> 0..300]
Send(n, v) == IF n = 2 THEN {} ELSE {[id |-> 2, sv |-> v]}
Init == msgs = {[id |-> 1, sv |-> 0]} /\ k = 0 /\ got = [i \in {1, 2} |-> 0]
Step == /\ k < 3
        /\ k' = k + 1
        /\ msgs' = msgs \cup Send(1 + (k % 2), k + 1)
        /\ UNCHANGED got
Recv == \E m \in msgs : /\ msgs' = msgs \ {m}
                         /\ got' = [got EXCEPT ![m.id] = m.sv]
                         /\ UNCHANGED k
Next == Step \/ Recv
Spec == Init /\ [][Next]_vars /\ WF_vars(Step) /\ WF_vars(Recv)
Drained == <>[](msgs = {})
====
