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
  @type: (() => Str);
*)
Op1 == ""

(*
  @type: ((((Bool) => Bool)) => Bool);
*)
Act3(actionArg2(_)) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { FALSE, FALSE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { [
          indexedArg5 \in {<<{1}, [field0 |-> TRUE]>>} |->
            TRUE
        ],
        [ indexedArg6 \in {<<{2}, [field0 |-> FALSE]>>} |-> FALSE ],
        [ indexedArg7 \in {<<{3}, [field0 |-> TRUE]>>} |-> TRUE ] }:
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
