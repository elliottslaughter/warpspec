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
Act4(actionArg3) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { FALSE, FALSE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = Head(<<TRUE, FALSE>>) /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*@type: ((Bool) => Bool); *) LocalOp2(parameter1) == parameter1 IN FALSE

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
Prop == <>(<>FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
