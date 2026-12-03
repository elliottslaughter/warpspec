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
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { 1, 1, 1 }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q2 \in { TRUE, FALSE }: q2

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
Prop == CHOOSE bound4 \in CHOOSE bound5 \in { {TRUE}, {FALSE} }: var0: bound4

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
