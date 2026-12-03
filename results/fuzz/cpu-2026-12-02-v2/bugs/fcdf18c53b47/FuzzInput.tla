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
      = Cardinality({ <<
          (CASE {}
              \subseteq {
                filtered1 \in
                  {<<<<{ TRUE, FALSE }, { <<1>>, <<2>>, <<3>> }>>>>[1]}:
                  FALSE
              }
              -> <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, [field0 |-> 1], 1>>)[
            2
          ], <<1, 2, 3>>
        >>,
        <<[field0 |-> 1], <<1, 2, 3>>>>,
        <<[field0 |-> 1], <<1, 2, 3>>>>,
        <<[field0 |-> 1], <<1, 2, 3>>>> })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in {}:
        \E actionParam3 \in { (Append((LET (*
            @type: ((MODEL, MODEL, ((Set(Seq(Str)), <<<<Str>>, Int, Str>>) => <<Set(Str)>>), Int) => Int);
          *)
          LocalOp8(parameter4, parameter5, parameter6(_, _), parameter7) ==
            (IF -var0
              < (Append(<<>>, (IF CHOOSE bound9 \in {
                filtered10 \in
                  {
                    (mapped11):
                      mapped11 \in
                        { (var0 < parameter7),
                          ((CASE [
                              <<
                                [
                                  terminalArg12 \in { "1", "2", "3" } |->
                                    [
                                      terminalArg13 \in {"value1_OF_MODEL"} |->
                                        FALSE
                                    ]
                                ]
                              >>[
                                1
                              ][
                                ""
                              ] EXCEPT
                                ![parameter4] = FALSE
                            ][
                              parameter5
                            ]
                              -> <<
                                <<<<1, TRUE>>, {"value1_OF_MODEL"}>>, <<
                                  <<2, FALSE>>, {"value2_OF_MODEL"}
                                >>, <<<<3, TRUE>>, {"value3_OF_MODEL"}>>
                              >>)
                            \in { <<<<<<1, TRUE>>, {"value1_OF_MODEL"}>>>>,
                              <<<<<<2, FALSE>>, {"value2_OF_MODEL"}>>>>,
                              <<<<<<3, TRUE>>, {"value3_OF_MODEL"}>>>> }),
                          FALSE,
                          FALSE,
                          FALSE,
                          FALSE }
                  }
                    \ { TRUE, FALSE }:
                  FALSE
              }:
                bound9
              THEN parameter7
              ELSE var0)))[
                1
              ]
            THEN parameter7
            ELSE var0)
              - 1
          IN
          <<<<{"value1_OF_MODEL"}>>, <<{"value2_OF_MODEL"}>>>>)[
            var0
          ], { "value1_OF_MODEL", "value2_OF_MODEL" })),
          <<{"value1_OF_MODEL"}, {"value2_OF_MODEL"}>>,
          <<{"value1_OF_MODEL"}, {"value2_OF_MODEL"}>> }
          \union { <<{"value1_OF_MODEL"}>>, <<{"value2_OF_MODEL"}>> }:
          step < 5 /\ var0' = 1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
  []((LET (*
    @type: ((((<<Int, Seq(Bool)>>) => Str), ((Str, Bool) => { field1: <<MODEL, Str, MODEL, Bool, MODEL, MODEL>> }), Int, Bool) => (<<<<Int, Set(Bool)>>, (Bool -> (Bool -> Bool)), Int, <<MODEL>>, Set(<<Str>>), Set(Int)>> -> (Bool -> Str)));
  *)
  LocalOp18(parameter14(_), parameter15(_, _), parameter16, parameter17) ==
    [
      terminalArg19 \in
        { <<
            <<1, {TRUE}>>, [
              indexedArg20 \in {TRUE} |->
                [ indexedArg21 \in {TRUE} |-> TRUE ]
            ], 1, <<"value1_OF_MODEL">>, {<<"1">>}, {1}
          >>,
          <<
            <<2, {FALSE}>>, [
              indexedArg22 \in {FALSE} |->
                [ indexedArg23 \in {FALSE} |-> FALSE ]
            ], 2, <<"value2_OF_MODEL">>, {<<"2">>}, {2}
          >>,
          <<
            <<3, {TRUE}>>, [
              indexedArg24 \in {TRUE} |->
                [ indexedArg25 \in {TRUE} |-> TRUE ]
            ], 3, <<"value3_OF_MODEL">>, {<<"3">>}, {3}
          >> } |->
        [ terminalArg26 \in { TRUE, FALSE } |-> "" ]
    ]
  IN
  [
    terminalArg27 \in
      { <<
          <<1, {TRUE}>>, [
            indexedArg28 \in {TRUE} |->
              [ indexedArg29 \in {TRUE} |-> TRUE ]
          ], 1, <<"value1_OF_MODEL">>, {<<"1">>}, {1}
        >>,
        <<
          <<2, {FALSE}>>, [
            indexedArg30 \in {FALSE} |->
              [ indexedArg31 \in {FALSE} |-> FALSE ]
          ], 2, <<"value2_OF_MODEL">>, {<<"2">>}, {2}
        >>,
        <<
          <<3, {TRUE}>>, [
            indexedArg32 \in {TRUE} |->
              [ indexedArg33 \in {TRUE} |-> TRUE ]
          ], 3, <<"value3_OF_MODEL">>, {<<"3">>}, {3}
        >> } |->
      [ terminalArg34 \in { TRUE, FALSE } |-> "" ]
  ])[
    <<
      <<1, { TRUE, FALSE }>>, [
        terminalArg35 \in { TRUE, FALSE } |->
          [ terminalArg36 \in { TRUE, FALSE } |-> FALSE ]
      ], var0, <<"default_OF_MODEL">>, { <<"1">>, <<"2">>, <<"3">> }, { 1, 2, 3 }
    >>
  ][
    FALSE
  ]
    \in { "1", "2", "3" })

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
