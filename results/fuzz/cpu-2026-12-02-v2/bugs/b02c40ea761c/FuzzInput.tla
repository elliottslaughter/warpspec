------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq({ field0: Bool, field1: MODEL }));
*)
Op1 ==
  IF 2
    % [
      [ terminalArg5 \in { {1}, {2}, {3} } |-> 1 ] EXCEPT
        ![{ (<<
            <<
              [ indexedArg2 \in {{[field2 |-> <<1>>, field3 |-> TRUE]}} |-> 1 ]
            >>, <<
              [ indexedArg3 \in {{[field2 |-> <<2>>, field3 |-> FALSE]}} |-> 2 ]
            >>, <<
              [ indexedArg4 \in {{[field2 |-> <<3>>, field3 |-> TRUE]}} |-> 3 ]
            >>
          >>[
            1
          ][
            1
          ][
            { [field2 |-> <<1>>, field3 |-> TRUE],
              [field2 |-> <<2>>, field3 |-> FALSE],
              [field2 |-> <<3>>, field3 |-> TRUE] }
          ]
            % 1),
          1,
          1 }] =
          1
    ][
      { 1, 2, 3 }
    ]
      \div 1
    < 1
    => FALSE
  THEN <<
    [field0 |-> TRUE, field1 |-> "value1_OF_MODEL"], [field0 |-> FALSE,
      field1 |-> "value2_OF_MODEL"]
  >>
  ELSE <<
    [field0 |-> TRUE, field1 |-> "value1_OF_MODEL"], [field0 |-> FALSE,
      field1 |-> "value2_OF_MODEL"]
  >>

(*
  @type: ((MODEL, ((Bool) => Bool)) => Bool);
*)
Act8(actionArg6, actionArg7(_)) ==
  var0'
    \in (IF [
      [field4 |-> [field0 |-> FALSE, field1 |-> actionArg6]]["field4"] EXCEPT
        !["field0"] =
          IF 1
            <= Len((SubSeq([
              [
                arg9 \in
                  { ((LET (*
                      @type: (() => Int);
                    *)
                    LocalOp10 ==
                      (LET (*
                        @type: ((((Seq(Bool), <<Bool>>) => Bool)) => Seq(Int));
                      *)
                      LocalOp12(parameter11(_, _)) == <<1, 2, 3>>
                      IN
                      <<1, 2, 3>>)[
                        1
                      ]
                        \div 1
                        - 1
                    IN
                    Head(<<TRUE, FALSE>>))),
                    FALSE,
                    FALSE,
                    FALSE,
                    FALSE,
                    FALSE } |->
                  <<<<<<TRUE>>>>, <<<<FALSE>>>>>>
              ] EXCEPT
                ![FALSE] = <<<<<<TRUE>>>>, <<<<FALSE>>>>>>
            ][
              FALSE
            ], 1, 1))[
              1
            ])
          THEN FALSE
          ELSE FALSE
    ][
      "field0"
    ]
    THEN { "value1_OF_MODEL", "value2_OF_MODEL" }
    ELSE { "value1_OF_MODEL", "value2_OF_MODEL" })

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*
        @type: (() => MODEL);
      *)
      LocalOp13 ==
        LET (*
          @type: (() => { field5: Int });
        *)
        LocalOp14 ==
          IF <<<<"default_OF_MODEL">>, FALSE, FALSE>>[3]
          THEN CHOOSE bound15 \in {(LET (*
            @type: ((Seq(Seq((MODEL -> Str)))) => Bool);
          *)
          LocalOp17(parameter16) == 1 + 1 < 1
          IN
          <<[field5 |-> 1], [field5 |-> 2], [field5 |-> 3]>>)[
            1
          ]}:
            FALSE
          ELSE [field5 |-> 1]
        IN
        "default_OF_MODEL"
      IN
      "default_OF_MODEL")
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (var0' = "model18_OF_MODEL"
          \/ var0'
            = [
              [
                (CASE CASE <<>>[
                      (Head((CASE IsFiniteSet({ [field6 |->
                              CASE ~FALSE
                                  -> LET (*
                                    @type: (() => <<Int, <<(Int -> Str)>>, Bool, <<MODEL, <<Bool>>, Set(Str)>>, (Set(Str) -> MODEL)>>);
                                  *)
                                  LocalOp19 ==
                                    <<
                                      1, <<
                                        [ terminalArg20 \in { 1, 2, 3 } |-> "" ]
                                      >>, FALSE, <<
                                        "default_OF_MODEL", <<FALSE>>, { "1",
                                          "2",
                                          "3" }
                                      >>, [
                                        terminalArg21 \in
                                          { {"1"}, {"2"}, {"3"} } |->
                                          var0
                                      ]
                                    >>
                                  IN
                                  LET (*
                                    @type: (() => <<MODEL>>);
                                  *)
                                  LocalOp22 ==
                                    [
                                      arg23 \in
                                        { <<
                                            (CASE Len([
                                                terminalArg24 \in {{<<"1">>}} |->
                                                  <<TRUE>>
                                              ][
                                                {<<"1">>}
                                              ])
                                                >= 1
                                                -> "")
                                          >>,
                                          <<"1">>,
                                          <<"1">>,
                                          <<"1">>,
                                          <<"1">>,
                                          <<"1">> } |->
                                        <<"default_OF_MODEL">>
                                    ][
                                      <<"1", "2", "3">>
                                    ]
                                  IN
                                  <<var0>>],
                          [field6 |-> <<"default_OF_MODEL">>],
                          [field6 |-> <<var0>>],
                          [field6 |-> <<"default_OF_MODEL">>],
                          [field6 |-> <<var0>>],
                          [field6 |-> <<"default_OF_MODEL">>] })
                          -> <<1, 2, 3>>)))
                    ][
                      1
                    ]
                      >= 1
                      <=> FALSE
                      -> FALSE
                    -> [
                      terminalArg25 \in { 1, 2, 3 } |->
                        <<"value1_OF_MODEL", "value2_OF_MODEL">>
                    ])[
                  1
                ] EXCEPT
                  ![1] = var0
              ] EXCEPT
                ![1] = "default_OF_MODEL"
            ][
              1
            ])
        /\ step' = step + 1))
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
