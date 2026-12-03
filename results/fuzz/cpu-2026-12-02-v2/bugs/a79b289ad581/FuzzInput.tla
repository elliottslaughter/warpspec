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
  @type: (() => MODEL);
*)
Op1 == "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init == var0 = (FALSE) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = <<TRUE, FALSE>>[1] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (CHOOSE bound2 \in { 1, 2, 3 }: var0) < step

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
Prop == IF { TRUE, FALSE } = { TRUE, FALSE } THEN FALSE ELSE var0

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
