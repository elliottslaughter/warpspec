---- MODULE SparseLive ----
\* msgs is a sparse set (its universe, 2 x 5001 records, is over 4096). A message bounces
\* between the two ids, its sv counting down to 0, and Drop takes one out once its sv is 0
\* and it is at id 1. Fairness of `\E m \in msgs : A(m)` needs ENABLED over msgs's slots, and
\* ZeroLeadsOut a state atom over them. Under SF on Drop every message is dropped; under WF
\* Drop is enabled only every other step of the bounce, so a message may bounce forever.
\* Drop counts drops at the message's id, which the interned arena msgs went to before
\* liveness atoms took a sparse set could not stage. With 16 slots the atoms loop over them
\* at run time; SparseLiveSmall.cfg's Small bound leaves 3, which they unroll
EXTENDS Naturals, FiniteSets
CONSTANT Two
VARIABLES msgs, drops
vars == <<msgs, drops>>
TypeOK == /\ msgs \subseteq [id : {1, 2}, sv : 0..5000]
          /\ drops \in [{1, 2} -> 0..3]
Init == /\ msgs = {[id |-> 1, sv |-> 2]} \cup (IF Two THEN {[id |-> 2, sv |-> 1]} ELSE {})
        /\ drops = [i \in {1, 2} |-> 0]
Bounce(m) == /\ msgs' = (msgs \ {m}) \cup {[id |-> 3 - m.id, sv |-> IF m.sv > 0 THEN m.sv - 1 ELSE 0]}
             /\ UNCHANGED drops
Drop(m) == /\ m.sv = 0 /\ m.id = 1
           /\ msgs' = msgs \ {m}
           /\ drops' = [drops EXCEPT ![m.id] = (@ + 1) % 4]
Next == \/ \E m \in msgs : Bounce(m)
        \/ \E m \in msgs : Drop(m)
Strong == Init /\ [][Next]_vars /\ WF_vars(\E m \in msgs : Bounce(m))
                                /\ SF_vars(\E m \in msgs : Drop(m))
Weak == Init /\ [][Next]_vars /\ WF_vars(\E m \in msgs : Bounce(m))
                              /\ WF_vars(\E m \in msgs : Drop(m))
Small == Cardinality(msgs) <= 2
Drained == <>(msgs = {})
ZeroLeadsOut == (\E m \in msgs : m.sv = 0) ~> (\A m \in msgs : m.sv > 0)
====
