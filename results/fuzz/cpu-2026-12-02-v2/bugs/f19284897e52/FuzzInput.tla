------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Act1 == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = (FALSE) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { [field0 |-> TRUE, field1 |-> [field2 |-> TRUE]],
        [field0 |-> FALSE, field1 |-> [field2 |-> FALSE]] }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == "" /= ""

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == <>var0

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
