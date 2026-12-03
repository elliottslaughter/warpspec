---- MODULE Width ----
\* a state of more than the 64 words the model ABI's drivers take at --int-bits 32
EXTENDS Naturals
VARIABLE x
Init == x = [i \in 1..130 |-> 0]
Next == x[1] < 2 /\ x' = [x EXCEPT ![1] = @ + 1]
====
