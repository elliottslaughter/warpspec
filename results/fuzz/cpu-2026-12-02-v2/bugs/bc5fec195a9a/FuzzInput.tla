------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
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
  var0
      \in (LET (*@type: (() => Set(Int)); *) LocalOp2 == { 1, 2, 3 } IN
      { 1, 2, 3 })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in LET (*
        @type: (() => Set(Seq(MODEL)));
      *)
      LocalOp4 == { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }
      IN
      { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }:
        step < 5 /\ var0' = 1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == CASE CHOOSE bound1 \in { TRUE, FALSE }: bound1 -> FALSE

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
