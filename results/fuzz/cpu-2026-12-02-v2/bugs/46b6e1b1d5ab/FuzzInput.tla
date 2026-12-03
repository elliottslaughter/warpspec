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
  @type: ((MODEL) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in BOOLEAN /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in {
        ([ terminalArg7 \in { 1, 2, 3 } |-> { TRUE, FALSE } ]):
          mapped6 \in { var0, FALSE, var0 }
      }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*@type: (({ field0: Bool }) => Bool); *) LocalOp4(parameter3) == var0 IN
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
Prop ==
  (LET (*
    @type: ((Bool) => MODEL);
  *)
  LocalOp9(parameter8) == "default_OF_MODEL"
  IN
  Op2("default_OF_MODEL"))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
