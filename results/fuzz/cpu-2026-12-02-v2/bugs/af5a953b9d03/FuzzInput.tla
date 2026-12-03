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
Init ==
  var0 \in (IF FALSE THEN { TRUE, FALSE } ELSE { TRUE, FALSE }) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { [field0 |-> {[ indexedArg3 \in {1} |-> 1 ]},
          field1 |-> TRUE],
        [field0 |-> {[ indexedArg4 \in {2} |-> 2 ]}, field1 |-> FALSE],
        [field0 |-> {[ indexedArg5 \in {3} |-> 3 ]}, field1 |-> TRUE] }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step >= 1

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
