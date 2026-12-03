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
  @type: (() => Bool);
*)
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { "", "", "" } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in IF 1 <= 1
      THEN { "value1_OF_MODEL", "value2_OF_MODEL" }
      ELSE { "value1_OF_MODEL", "value2_OF_MODEL" }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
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
Prop == <>([field0 |-> FALSE] \in { [field0 |-> TRUE], [field0 |-> FALSE] })

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
