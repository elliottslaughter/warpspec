------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((Bool) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: ((MODEL, Bool) => Bool);
*)
Act5(actionArg3, actionArg4) == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 \in <<{"1"}, {"2"}, {"3"}>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in { (Head((Head(<<<<TRUE>>, <<FALSE>>>>)))),
        FALSE,
        FALSE,
        FALSE,
        FALSE,
        FALSE,
        FALSE }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == Len(<<TRUE, FALSE>>) <= step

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
