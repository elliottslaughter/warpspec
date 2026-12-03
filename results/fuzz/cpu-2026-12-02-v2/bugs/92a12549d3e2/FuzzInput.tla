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
  @type: (({ field0: { field1: <<Bool>> } }) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act5 == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Act6 == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init == var0 \in {"model7_OF_MODEL"} /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = (IF (CASE CHOOSE bound8 \in { FALSE, FALSE, FALSE }
              \union { TRUE, FALSE }:
              bound8
              -> [
                terminalArg9 \in { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} } |->
                  FALSE
              ])[
            { "value1_OF_MODEL", "value2_OF_MODEL" }
          ]
          THEN "default_OF_MODEL"
          ELSE var0)
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*
    @type: ((Int) => Bool);
  *)
  LocalOp4(parameter3) == { FALSE, FALSE, FALSE } = { TRUE, FALSE }
  IN
  FALSE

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
