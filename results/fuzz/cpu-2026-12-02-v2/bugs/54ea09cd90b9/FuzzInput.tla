------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<Bool>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((Bool) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { <<FALSE>>, <<FALSE>>, <<FALSE>> } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in LET (*
        @type: ((Int) => Set(MODEL));
      *)
      LocalOp6(parameter5) == { "value1_OF_MODEL", "value2_OF_MODEL" }
      IN
      { "value1_OF_MODEL", "value2_OF_MODEL" }:
        step < 5 /\ var0' = <<FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q3 \in { "default_OF_MODEL", "default_OF_MODEL", "default_OF_MODEL" }:
    FALSE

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
