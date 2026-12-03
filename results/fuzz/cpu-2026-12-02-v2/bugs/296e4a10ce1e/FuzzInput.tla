------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

(*
  @type: ((Bool) => Bool);
*)
Act4(actionArg3) == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init == var0 = "default_OF_MODEL" /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { [field0 |-> TRUE,
          field1 |-> [ indexedArg6 \in {TRUE} |-> TRUE ]],
        [field0 |-> FALSE, field1 |-> [ indexedArg7 \in {FALSE} |-> FALSE ]] }:
        step < 5 /\ var0' = "default_OF_MODEL" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (FALSE)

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
