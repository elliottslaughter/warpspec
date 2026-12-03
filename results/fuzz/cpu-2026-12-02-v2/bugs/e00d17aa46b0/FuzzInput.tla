------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Seq(Str) -> Set(Set(Int)));
  *)
  var0

VARIABLE
  (*
    @type: Set((<<MODEL, Str>> -> Bool));
  *)
  var1

VARIABLE
  (*
    @type: Set(Str);
  *)
  var2

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool, Set(Int)) => Bool);
*)
Act5(actionArg3, actionArg4) == var2' = { "1", "2", "3" } /\ UNCHANGED var1

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = [
        [
          terminalArg21 \in { <<"1">>, <<"2">>, <<"3">> } |->
            { {1}, {2}, {3} }
        ] EXCEPT
          ![LET (*
            @type: (() => Seq(Int));
          *)
          LocalOp6 == (Head((Head(<<>>))))["field0"]
          IN
          LET (*
            @type: ((Int) => (MODEL -> MODEL));
          *)
          LocalOp8(parameter7) ==
            IF \E q9 \in { <<
                (Head(<<
                  [field1 |->
                      [
                        indexedArg10 \in {"value1_OF_MODEL"} |->
                          "value1_OF_MODEL"
                      ],
                    field2 |-> 1], [field1 |->
                      [
                        indexedArg11 \in {"value2_OF_MODEL"} |->
                          "value2_OF_MODEL"
                      ],
                    field2 |-> 2], [field1 |->
                      [
                        indexedArg12 \in {"value3_OF_MODEL"} |->
                          "value3_OF_MODEL"
                      ],
                    field2 |-> 3]
                >>))
              >>,
              <<
                [field1 |->
                    [
                      terminalArg13 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> parameter7]
              >>,
              <<
                [field1 |->
                    [
                      terminalArg14 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> 1]
              >>,
              <<
                [field1 |->
                    [
                      terminalArg15 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> parameter7]
              >>,
              <<
                [field1 |->
                    [
                      terminalArg16 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> 1]
              >>,
              <<
                [field1 |->
                    [
                      terminalArg17 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> parameter7]
              >>,
              <<
                [field1 |->
                    [
                      terminalArg18 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                        "default_OF_MODEL"
                    ],
                  field2 |-> 1]
              >> }:
              FALSE
            THEN [
              terminalArg19 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                "default_OF_MODEL"
            ]
            ELSE [
              terminalArg20 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                "default_OF_MODEL"
            ]
          IN
          <<"1", "2", "3">>] =
            { {1}, {2}, {3} }
      ]
    /\ var1
      = { [ indexedArg22 \in {<<"value1_OF_MODEL", "1">>} |-> TRUE ],
        [ indexedArg23 \in {<<"value2_OF_MODEL", "2">>} |-> FALSE ],
        [ indexedArg24 \in {<<"value3_OF_MODEL", "3">>} |-> TRUE ] }
    /\ var2 = { "1", "2", "3" }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam25 \in { ((LET (*
          @type: (() => { field3: <<Set(Bool), (MODEL -> Bool)>>, field4: Bool });
        *)
        LocalOp26 ==
          Head(<<
            [field3 |->
                <<{TRUE}, [ indexedArg27 \in {"value1_OF_MODEL"} |-> TRUE ]>>,
              field4 |-> TRUE], [field3 |->
                <<{FALSE}, [ indexedArg28 \in {"value2_OF_MODEL"} |-> FALSE ]>>,
              field4 |-> FALSE]
          >>)
        IN
        LET (*
          @type: ((Seq(MODEL)) => { field3: <<Set(Bool), (MODEL -> Bool)>>, field4: Bool });
        *)
        LocalOp30(parameter29) ==
          Head(<<
            (CASE ENABLED Head((Head((LET (*
                @type: ((Bool, Str) => Str);
              *)
              LocalOp33(parameter31, parameter32) == parameter32
              IN
              Head((<<>>
                \o <<
                  <<
                    <<
                      <<
                        <<
                          [field6 |-> TRUE,
                            field7 |-> 1,
                            field8 |-> "value1_OF_MODEL"]
                        >>, <<[field5 |-> <<TRUE>>]>>, <<<<TRUE>>>>
                      >>
                    >>
                  >>, <<
                    <<
                      <<
                        <<
                          [field6 |-> FALSE,
                            field7 |-> 2,
                            field8 |-> "value2_OF_MODEL"]
                        >>, <<[field5 |-> <<FALSE>>]>>, <<<<FALSE>>>>
                      >>
                    >>
                  >>, <<
                    <<
                      <<
                        <<
                          [field6 |-> TRUE,
                            field7 |-> 3,
                            field8 |-> "value3_OF_MODEL"]
                        >>, <<[field5 |-> <<TRUE>>]>>, <<<<TRUE>>>>
                      >>
                    >>
                  >>
                >>)))[
                1
              ][
                1
              ][
                2
              ])')[
                "field5"
              ])
                -> [
                  (IF \E q34 \in DOMAIN ([
                    terminalArg35 \in
                      { [field11 |-> "1"], [field11 |-> "2"], [field11 |-> "3"] } |->
                      1
                  ]):
                    FALSE
                  THEN [field9 |->
                      [field3 |->
                          <<
                            { TRUE, FALSE }, [
                              terminalArg36 \in
                                { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                FALSE
                            ]
                          >>,
                        field4 |-> FALSE],
                    field10 |-> FALSE]
                  ELSE [field9 |->
                      [field3 |->
                          <<
                            { TRUE, FALSE }, [
                              terminalArg37 \in
                                { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                FALSE
                            ]
                          >>,
                        field4 |-> FALSE],
                    field10 |-> FALSE])[
                    "field9"
                  ] EXCEPT
                    !["field4"] = FALSE
                ])
          >>)
        IN
        [field3 |->
            <<
              { TRUE, FALSE }, [
                terminalArg38 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                  FALSE
              ]
            >>,
          field4 |-> FALSE])[
          "field4"
        ]
          => FALSE),
        FALSE }
        \intersect { TRUE, FALSE }:
        step < 5
          /\ var0'
            = [
              terminalArg39 \in { <<"1">>, <<"2">>, <<"3">> } |->
                { {1}, {2}, {3} }
            ]
          /\ UNCHANGED (<<var1, var2>>)
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, var2, step>>)

(*
  @type: (() => Bool);
*)
Inv == ~Head(<<TRUE, FALSE>>)

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, var2, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
