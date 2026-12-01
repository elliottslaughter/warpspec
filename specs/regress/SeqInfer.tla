---- MODULE SeqInfer ----
\* A queue that starts empty takes its element type from Next's writes; a set of tuples of
\* different lengths is a set of sequences; Range, Head and Tail of a packed sequence, and a
\* read past its length guarded by a length test
EXTENDS Naturals, Sequences, SequencesExt
VARIABLES q, hist
Words == {<<>>, <<1>>, <<1, 2>>}
TypeOK == hist \in Words
Init == q = <<>> /\ hist = <<>>
Push(x) == /\ Len(q) < 3
           /\ q' = Append(q, <<x, "in">>)
           /\ UNCHANGED hist
Pop == /\ q /= <<>>
       /\ q' = Tail(q)
       /\ hist' = IF Len(hist) < 2 THEN Append(hist, Len(hist) + 1) ELSE <<>>
Next == (\E x \in 1..2 : Push(x)) \/ Pop
Inv == /\ \A e \in Range(q) : e[2] = "in"
       /\ Len(q) > 1 => q[2][1] \in 1..2
       /\ q /= <<>> => Head(q)[1] \in {e[1] : e \in Range(q)}
====
