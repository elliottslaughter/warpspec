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
  @type: ((<<Int, Set(MODEL), Bool>>) => Bool);
*)
Act3(actionArg2) == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = Head(([field0 |-> <<"value1_OF_MODEL", "value2_OF_MODEL">>]["field0"]
        \o <<"value1_OF_MODEL", "value2_OF_MODEL">>))
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {}:
        \E actionParam5 \in { "model6_OF_MODEL",
          var0,
          [ terminalArg7 \in { TRUE, FALSE } |-> "default_OF_MODEL" ][
            actionParam4
          ],
          var0,
          "default_OF_MODEL" }:
          step < 5 /\ var0' = "default_OF_MODEL" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \E q1 \in { <<<<1>>, 1>>, <<<<2>>, 2>>, <<<<3>>, 3>> }: FALSE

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
