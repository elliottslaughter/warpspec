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
  @type: ((Bool) => Bool);
*)
Act2(actionArg1) == var0' = actionArg1

(*
  @type: (() => Bool);
*)
Init == var0 = (1 <= 1) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL" }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
Prop == <>(<>var0)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
