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
  @type: (() => Bool);
*)
Act3 == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in (IF FALSE THEN { TRUE, FALSE } ELSE { TRUE, FALSE }) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { <<[field0 |-> "1", field1 |-> 1]>>,
        <<[field0 |-> "2", field1 |-> 2]>>,
        <<[field0 |-> "3", field1 |-> 3]>> }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
