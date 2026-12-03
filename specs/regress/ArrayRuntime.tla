---- MODULE ArrayRuntime ----
\* braf's 0-indexed arrays: a function over 0..(n-1) with n known only at run time,
\* passed to an operator that applies it; SubSeq of a [1..k -> S] value at a runtime bound;
\* \o of sequences whose elements range over different symbols; a sequence of runtime
\* length assigned where TypeOK fixes it to 1..2; and an ASSUME over {n \in Nat : P}
EXTENDS Naturals, Sequences
CONSTANTS Symbols, Blank, Max
ASSUME {1, Max} \subseteq {n \in Nat : n > 0}
VARIABLES file, buff, len, copy

Arr(T, k) == [elems : [1..k -> T]]
MkArray(k, f) == [elems |-> [i \in 1..k |-> f[i - 1]]]
Slice(a, lo, hi) == [elems |-> SubSeq(a.elems, lo + 1, hi)]
Pad(a, k) == [elems |-> a.elems \o [i \in 1..k |-> Blank]]
Copy(a) == MkArray(Len(a.elems), [i \in 0..(Len(a.elems) - 1) |-> a.elems[i + 1]])

TypeOK == /\ buff \in Arr(Symbols \cup {Blank}, 2)
          /\ len \in 0..Max
          /\ file \in [elems : Seq(Symbols \cup {Blank})]
          /\ copy \in [elems : Seq(Symbols \cup {Blank})]

Init == /\ buff \in Arr(Symbols, 2)
        /\ len = 0
        /\ file = [elems |-> <<>>]
        /\ copy = file

Next == \/ /\ len < Max
           /\ file' = Pad(Slice(buff, 0, 1 + (len % 2)), len % 2)
           /\ len' = len + 1
           /\ UNCHANGED <<buff, copy>>
        \/ /\ Len(file.elems) >= 1
           /\ buff' = [elems |-> SubSeq(<<Blank>> \o file.elems, 1, 2)]
           /\ copy' = Copy(file)
           /\ UNCHANGED <<file, len>>

Inv == /\ Len(file.elems) <= 3
       /\ \A i \in 1..Len(file.elems) : file.elems[i] \in Symbols \cup {Blank}
       /\ Len(copy.elems) <= 3
====
