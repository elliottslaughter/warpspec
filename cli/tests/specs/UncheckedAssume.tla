---- MODULE UncheckedAssume ----
EXTENDS Naturals
VARIABLE x
\* TLC tests the membership without listing Nat, which the generator cannot evaluate
ASSUME [i \in {1, 2} |-> i] \in [{1, 2} -> {n \in Nat : n > 0}]
Init == x = 0
Next == x' = 1 - x
====
