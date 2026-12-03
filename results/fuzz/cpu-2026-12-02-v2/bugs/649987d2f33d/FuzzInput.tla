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
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in { TRUE, FALSE }:
        step < 5 /\ var0' = actionParam1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step > 1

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
Prop ==
  { [ indexedArg2 \in {TRUE} |-> TRUE ], [ indexedArg3 \in {FALSE} |-> FALSE ] }
    \subseteq { [ indexedArg4 \in {TRUE} |-> TRUE ],
      [ indexedArg5 \in {FALSE} |-> FALSE ] }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
