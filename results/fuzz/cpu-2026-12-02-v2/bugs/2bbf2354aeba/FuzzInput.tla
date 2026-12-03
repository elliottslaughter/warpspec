------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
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
  @type: ((((Bool -> Seq(Bool)) -> Bool)) => Bool);
*)
Op3(parameter2) == FALSE

(*
  @type: ((Set(<<Set(MODEL)>>)) => Bool);
*)
Act6(actionArg5) == var0' = var1 /\ UNCHANGED var1

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { FALSE, FALSE, FALSE, FALSE, FALSE } /\ var1 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ Act6(({ (CASE var1 -> <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>),
          <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>,
          <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>,
          <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>,
          <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>,
          <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>> }
          \ { <<{"value1_OF_MODEL"}>>, <<{"value2_OF_MODEL"}>> }))
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv == CHOOSE bound4 \in {var0} \intersect { TRUE, FALSE }: bound4

(*
  @type: (() => Bool);
*)
Fairness == WF_var0((IF <<(~FALSE)>>_var0 THEN var1 ELSE FALSE))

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
