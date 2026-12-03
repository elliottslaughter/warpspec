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
  @type: ((Int, <<Bool>>) => Bool);
*)
Op3(parameter1, parameter2) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { TRUE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' \in { var0, ("" \notin { "1", "2", "3" }), var0, FALSE }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  { <<"default_OF_MODEL">>, <<"default_OF_MODEL">>, <<"default_OF_MODEL">> }
    \subseteq { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }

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
