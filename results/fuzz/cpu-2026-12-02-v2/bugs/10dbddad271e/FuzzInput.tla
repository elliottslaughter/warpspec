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
  @type: (() => Bool);
*)
Init ==
  var0 \in { { TRUE, FALSE }, { TRUE, FALSE }, { TRUE, FALSE } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in { <<{<<"value1_OF_MODEL">>}>>,
        <<{<<"value2_OF_MODEL">>}>> }:
        step < 5 /\ var0' = { TRUE, FALSE } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [field0 |-> FALSE]["field0"]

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
Prop == LET (*@type: (() => Bool); *) LocalOp2 == FALSE = FALSE IN FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
