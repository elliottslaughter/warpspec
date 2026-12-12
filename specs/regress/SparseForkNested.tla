---- MODULE SparseForkNested ----
\* \E m \in msgs over a sparse set of more than four slots, whose body forks into nested IF
\* arms that each assign and a disjunct beside them, is one slot that tries the four
\* branches at each member, in TLC's order, before the next member. TLC orders the records
\* by w, which it names first: w = 1 takes the c arm and w = 2 the a arm, so TLC reaches
\* NotAC's state through c = 1 where walking each branch over every member in turn would go
\* through a = 2 first; Touch at w = 4 comes before Recv at w = 8, so NotTC's state is
\* reached through t = 4, not c = 8
EXTENDS Naturals, FiniteSets
VARIABLES msgs, a, b, c, t
Init == /\ msgs = {[w |-> 1, k |-> 2], [w |-> 2, k |-> 0], [w |-> 4, k |-> 1],
                   [w |-> 8, k |-> 2], [w |-> 16, k |-> 0]}
        /\ a = 0 /\ b = 0 /\ c = 0 /\ t = 0
Recv(m) == /\ msgs' = msgs \ {m}
           /\ IF m.k < 2
                THEN IF m.k = 0 THEN /\ a' = a + m.w
                                     /\ UNCHANGED <<b, c, t>>
                                ELSE /\ b' = b + m.w
                                     /\ UNCHANGED <<a, c, t>>
                ELSE /\ c' = c + m.w
                     /\ UNCHANGED <<a, b, t>>
Touch(m) == /\ m.w >= 4
            /\ t = 0
            /\ t' = m.w
            /\ UNCHANGED <<msgs, a, b, c>>
Next == \E m \in msgs : Recv(m) \/ Touch(m)
TypeOK == /\ msgs \subseteq [w : 0..9999, k : 0..2]
          /\ Cardinality(msgs) <= 5
          /\ a \in 0..63 /\ b \in 0..63 /\ c \in 0..63 /\ t \in 0..63
NotAC == ~(a = 2 /\ c = 1)
NotTC == ~(t = 4 /\ c = 8)
\* the VIEW keeps the first state TLC reaches of each size and total, which TLC's order picks
SizeSum == <<Cardinality(msgs), a + b + c + t>>
====
