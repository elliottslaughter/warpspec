------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(<<<<Str>>>>);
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
Act4 ==
  var0'
      = (var0 \intersect { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> })
        \intersect var0
    \/ var0' = { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*
        @type: (() => Set(<<<<Str>>>>));
      *)
      LocalOp5 ==
        Head((<<{<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>}>>
          \o <<{<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>}>>))
      IN
      { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in {
        (mapped7):
          mapped7 \in
            <<
              [
                terminalArg11 \in { {{{TRUE}}}, {{{FALSE}}} } |->
                  { "1", "2", "3" }
              ]
            >>[
              1
            ][
              { {{TRUE}}, {{FALSE}} }
            ],
          mapped8 \in { TRUE, FALSE },
          mapped9 \in
            { [field1 |-> 1, field2 |-> "1"],
              [field1 |-> 2, field2 |-> "2"],
              [field1 |-> 3, field2 |-> "3"] },
          mapped10 \in { "value1_OF_MODEL", "value2_OF_MODEL" }
      }:
        step < 5
          /\ var0' = { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> }
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  step
    > Len(<<
      <<[field0 |-> [ indexedArg1 \in {1} |-> TRUE ]], TRUE>>, <<
        [field0 |-> [ indexedArg2 \in {2} |-> FALSE ]], FALSE
      >>, <<[field0 |-> [ indexedArg3 \in {3} |-> TRUE ]], TRUE>>
    >>)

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
Prop ==
  IsFiniteSet({ ((LET (*
      @type: (((Str -> <<Bool>>)) => MODEL);
    *)
    LocalOp13(parameter12) == "default_OF_MODEL"
    IN
    Append(<<>>, "default_OF_MODEL"))),
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">>,
    <<"value1_OF_MODEL", "value2_OF_MODEL">> })
    ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
