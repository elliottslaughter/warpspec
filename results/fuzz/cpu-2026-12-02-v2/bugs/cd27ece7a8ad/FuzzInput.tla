------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<MODEL>>;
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
  var0 = Head(<<<<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ ((1 > 1 <=> FALSE) <=> FALSE)
        /\ var0' = <<"default_OF_MODEL">>
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \A q1 \in { <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">> }
    \union { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }:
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
