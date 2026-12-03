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
Act2 ==
  var0'
    = (CHOOSE bound3 \in { <<"1", "2", "3">>,
      <<"1", "2", "3">>,
      <<"1", "2", "3">> }:
      FALSE)[
      1
    ]

(*
  @type: (() => Bool);
*)
Init == var0 = "" /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {(LET (*
        @type: (() => { field0: Str });
      *)
      LocalOp5 == <<>>[(Cardinality({ 1, 1, 1 }))]
      IN
      [field0 |-> var0])}:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q1 \in { <<
      { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }, <<
        "value1_OF_MODEL", "value2_OF_MODEL"
      >>, FALSE
    >>,
    <<
      { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }, <<
        "value1_OF_MODEL", "value2_OF_MODEL"
      >>, FALSE
    >>,
    <<
      { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }, <<
        "value1_OF_MODEL", "value2_OF_MODEL"
      >>, FALSE
    >> }:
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
