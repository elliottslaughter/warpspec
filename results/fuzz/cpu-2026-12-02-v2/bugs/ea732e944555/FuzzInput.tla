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
  @type: (() => Bool);
*)
Init == var0 = "default_OF_MODEL" /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { [field0 |->
            [
              indexedArg6 \in {[field1 |-> "value1_OF_MODEL", field2 |-> TRUE]} |->
                TRUE
            ]],
        [field0 |->
            [
              indexedArg7 \in {[field1 |-> "value2_OF_MODEL", field2 |-> FALSE]} |->
                FALSE
            ]] }:
        step < 5 /\ var0' = "default_OF_MODEL" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]
    /= [ terminalArg4 \in { TRUE, FALSE } |-> FALSE ]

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
  <>([](LET (*@type: ((Bool) => Bool); *) LocalOp9(parameter8) == FALSE IN FALSE))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
