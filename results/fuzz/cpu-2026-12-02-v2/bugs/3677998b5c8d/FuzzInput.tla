------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Bool };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Act1 == var0' = [field0 |-> FALSE]

(*
  @type: (() => Bool);
*)
Init == var0 = [field0 |-> FALSE] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in IF LET (*
        @type: ((Bool) => Bool);
      *)
      LocalOp4(parameter3) == parameter3
      IN
      FALSE
      THEN { <<1>>, <<2>>, <<3>> }
      ELSE { <<1>>, <<2>>, <<3>> }:
        step < 5 /\ var0' = [field0 |-> FALSE] /\ step' = step + 1))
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
Prop ==
  (\E q5 \in { [field1 |-> 1], [field1 |-> 2], [field1 |-> 3] }: FALSE) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
