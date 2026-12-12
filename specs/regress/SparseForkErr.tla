---- MODULE SparseForkErr ----
\* \E m \in msgs over a sparse set of more than four slots, whose body forks into IF arms
\* that each assign, one of which divides by zero on the state where w = 1 and w = 2 are
\* gone, before a guard after it: the error stops the run there, with TLC's trace through
\* downs = 1, as TLC tries both arms at w = 1, its first member, before w = 2's. Over every
\* member in turn, the THEN arm would reach that state through ups = 2
EXTENDS Naturals, FiniteSets
VARIABLES msgs, ups, downs
Init == /\ msgs = {[w |-> 1, up |-> FALSE], [w |-> 2, up |-> TRUE], [w |-> 4, up |-> FALSE],
                   [w |-> 8, up |-> TRUE], [w |-> 16, up |-> TRUE]}
        /\ ups = 0
        /\ downs = 0
Recv(m) == /\ msgs' = msgs \ {m}
           /\ IF m.up THEN /\ ups' = ups + m.w
                           /\ UNCHANGED downs
                      ELSE /\ m.w \div (IF ups = 2 /\ downs = 1 THEN 0 ELSE 1) < 100
                           /\ downs < 60
                           /\ downs' = downs + m.w
                           /\ UNCHANGED ups
Next == \E m \in msgs : Recv(m)
TypeOK == /\ msgs \subseteq [w : 0..9999, up : BOOLEAN]
          /\ Cardinality(msgs) <= 5
          /\ ups \in 0..63
          /\ downs \in 0..63
====
