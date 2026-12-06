---- MODULE SparseForkIf ----
\* \E m \in msgs over a sparse set of more than four slots, whose body forks into IF arms
\* that each assign, is one slot that walks the members at run time and tries both arms at
\* each member before the next, as TLC does, rather than a slot per member and arm. TLC
\* orders the records by w, as it names w first, and the first member, w = 1, takes the ELSE
\* arm: walking each arm over every member in turn would visit w = 2 first, so the trace to
\* NotBoth's state would pass through ups = 2 rather than TLC's downs = 1, and the VIEW
\* would keep other states, which FirstKept tells apart
EXTENDS Naturals, FiniteSets
VARIABLES msgs, ups, downs
Init == /\ msgs = {[w |-> 1, up |-> FALSE], [w |-> 2, up |-> TRUE], [w |-> 4, up |-> FALSE],
                   [w |-> 8, up |-> TRUE], [w |-> 16, up |-> TRUE]}
        /\ ups = 0
        /\ downs = 0
Recv(m) == /\ msgs' = msgs \ {m}
           /\ IF m.up THEN /\ ups' = ups + m.w
                           /\ UNCHANGED downs
                      ELSE /\ downs' = downs + m.w
                           /\ UNCHANGED ups
Next == \E m \in msgs : Recv(m)
TypeOK == /\ msgs \subseteq [w : 0..9999, up : BOOLEAN]
          /\ Cardinality(msgs) <= 5
          /\ ups \in 0..63
          /\ downs \in 0..63
NotBoth == ~(ups = 2 /\ downs = 1)
Card == Cardinality(msgs)
\* the VIEW keeps the first state of each size TLC reaches: w = 1's, then w = 1's and w = 2's
FirstKept == /\ Cardinality(msgs) = 4 => downs = 1
             /\ Cardinality(msgs) = 3 => ups = 2 /\ downs = 1
====
