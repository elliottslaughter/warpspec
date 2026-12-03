------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Bool);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (((Bool -> Bool)) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (((Bool -> Bool)) => Bool);
*)
Act4(actionArg3) == var0' = { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Init == var0 \in { {TRUE}, {FALSE} } \intersect { {TRUE}, {FALSE} } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { { "default_OF_MODEL",
          "default_OF_MODEL",
          "default_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" } }:
        step < 5 /\ var0' = { TRUE, FALSE } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE = FALSE => FALSE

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
