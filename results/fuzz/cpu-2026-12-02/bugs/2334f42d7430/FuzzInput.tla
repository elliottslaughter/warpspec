------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Set(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Bool;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Init == var0 = {{}} /\ var1 \in BOOLEAN /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' = (IF var1 THEN var0 ELSE var0)
        /\ UNCHANGED var1
        /\ step' = step + 1
        /\ var1
        /\ (IF var1 THEN FALSE ELSE var1)))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q2 \in UNION (IF (CHOOSE bound3 \in { step, 1, step }: var1) >= 1
  THEN { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} }
  ELSE { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} }):
    FALSE

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == var1

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
