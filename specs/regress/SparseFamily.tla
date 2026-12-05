---- MODULE SparseFamily ----
\* \E m \in msgs over a sparse set of more than four slots, whose body does not fork, walks
\* the members at run time in TLC's order in one family slot, rather than staging the body
\* once per slot; the records' fields are named out of their text order, so the walk sorts
\* the slots by TLC-order keys
EXTENDS Naturals, FiniteSets
VARIABLES msgs, seen
TypeOK == /\ msgs \subseteq [src : 0..99, dst : 0..99, hop : 0..2]
          /\ Cardinality(msgs) <= 5
          /\ seen \subseteq 0..99
Init == /\ msgs = {[src |-> 1, dst |-> 50, hop |-> 0], [src |-> 2, dst |-> 60, hop |-> 1]}
        /\ seen = {}
Recv(m) ==
    /\ m \in msgs
    /\ msgs' = IF m.hop < 2 /\ Cardinality(msgs) < 5
                 THEN (msgs \ {m})
                      \cup {[src |-> m.dst, dst |-> (m.src + 7) % 100, hop |-> m.hop + 1],
                            [src |-> m.dst, dst |-> (m.src * 3) % 100, hop |-> m.hop + 1]}
                 ELSE msgs \ {m}
    /\ seen' = seen \cup {m.dst}
Drop == \E m \in msgs : m.hop = 2 /\ m.src > 55 /\ msgs' = msgs \ {m} /\ UNCHANGED seen
Next == (\E m \in msgs : Recv(m)) \/ Drop
Inv == \A m \in msgs : m.hop = 0 => m \in {[src |-> 1, dst |-> 50, hop |-> 0]}
====
