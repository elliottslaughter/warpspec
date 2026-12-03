---- MODULE Agree ----
\* records, a variant record, a bounded sequence, a function, LOCAL definitions, CHOOSE,
\* quantifiers and div/mod on negative values, under a CONSTRAINT and an ACTION_CONSTRAINT
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i, r, v, s, f
vars == <<i, r, v, s, f>>
LOCAL Half(a) == a \div 2
LOCAL Pos(a) == a % 3 = 1
TypeOK == /\ i \in -15..15
          /\ r \in [a : -15..15, b : BOOLEAN]
          /\ v \in [tag : {"A"}, n : -15..15] \cup [tag : {"B"}, ok : BOOLEAN]
          /\ s \in Seq(-15..15) /\ Len(s) <= 2
          /\ f \in [1..2 -> -15..15]
Bounds == /\ i \in -3..2
          /\ r.a \in -2..2
          /\ s \in Seq(-3..3)
          /\ f \in [1..2 -> -2..2]
Init == /\ i \in -2..-1
        /\ r = [a |-> 0, b |-> FALSE]
        /\ v = [tag |-> "B", ok |-> FALSE]
        /\ s = <<>>
        /\ f = [k \in 1..2 |-> 0]
Step(p) == /\ i' = i + p
           /\ r' = [r EXCEPT !.a = Half(i), !.b = ~@]
           /\ UNCHANGED <<v, s, f>>
Push == /\ Len(s) < 2
        /\ s' = Append(s, i % 3)
        /\ f' = [f EXCEPT ![1] = CHOOSE c \in -2..2 : c >= (i \div 2)]
        /\ UNCHANGED <<i, r, v>>
Pop == /\ s # <<>>
       /\ s' = SelectSeq(Tail(s), Pos)
       /\ v' = IF \E k \in DOMAIN s : s[k] = 0 THEN [tag |-> "A", n |-> Head(s)] ELSE v
       /\ UNCHANGED <<i, r, f>>
Next == (\E p \in {-1, 1} : Step(p)) \/ Push \/ Pop
Spec == Init /\ [][Next]_vars
Inv == \A k \in DOMAIN f : f[k] \in -2..2
Con == ~(v.tag = "A" /\ r.b)
ACon == i' >= i - 1
====
