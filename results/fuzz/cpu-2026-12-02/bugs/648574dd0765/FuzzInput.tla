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
  @type: ((<<Bool>>) => Bool);
*)
Act3(actionArg2) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = IsFiniteSet({ TRUE, FALSE }) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in DOMAIN <<[field0 |-> var0]>>:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \E q1 \in { <<<<TRUE>>>>, <<<<FALSE>>>> }: var0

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
  LET (*
    @type: ((((Set(Bool), Bool) => Bool)) => Bool);
  *)
  LocalOp6(parameter5(_, _)) == var0
  IN
  FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
