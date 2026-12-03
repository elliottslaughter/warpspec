---- MODULE TraceOverflow ----
\* Div divides by zero once x = 2, an error computing a successor (TLC's exit 75) that the
\* generated checker reports as an overflow in Next; both print the behavior up to x = 2
EXTENDS Integers
VARIABLE x
Init == x = 0
Inc == x < 3 /\ x' = x + 1
Div == 10 \div (2 - x) > 0 /\ x' = x
Next == Inc \/ Div
====
