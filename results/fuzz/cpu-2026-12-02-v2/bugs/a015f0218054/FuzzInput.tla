------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: MODEL;
  *)
  var1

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
      \in {(LET (*
        @type: (() => Seq(Set(Int)));
      *)
      LocalOp2 ==
        CASE 1
            <= (IF (LET (*
              @type: (() => Int);
            *)
            LocalOp3 ==
              Cardinality({ (CHOOSE bound4 \in {}: Head(<<TRUE, FALSE>>)),
                [
                  (CHOOSE bound5 \in {[
                    (CASE CASE -1 <= 1
                          -> CASE (IF IsFiniteSet((IF CASE LET (*
                                @type: (() => Bool);
                              *)
                              LocalOp6 ==
                                ~IsFiniteSet({[
                                  [
                                    [
                                      arg52 \in
                                        {(Head(<<
                                          [field25 |-> "1",
                                            field26 |-> <<TRUE>>,
                                            field27 |-> "1"], [field25 |-> "2",
                                            field26 |-> <<FALSE>>,
                                            field27 |-> "2"], [field25 |-> "3",
                                            field26 |-> <<TRUE>>,
                                            field27 |-> "3"]
                                        >>))[
                                          "field27"
                                        ]} |->
                                        arg52
                                    ] EXCEPT
                                      ![CASE CHOOSE bound7 \in [
                                          [field6 |-> { TRUE, FALSE }] EXCEPT
                                            !["field6"] = { TRUE, FALSE }
                                        ][
                                          "field6"
                                        ]:
                                          ~bound7
                                          -> "s"
                                        [] OTHER
                                          -> (CASE FALSE
                                              -> <<
                                                [
                                                  terminalArg8 \in
                                                    { [
                                                        indexedArg9 \in {1} |->
                                                          "1"
                                                      ],
                                                      [
                                                        indexedArg10 \in {2} |->
                                                          "2"
                                                      ],
                                                      [
                                                        indexedArg11 \in {3} |->
                                                          "3"
                                                      ] } |->
                                                    ""
                                                ], [field7 |-> 1]
                                              >>
                                            [] FALSE
                                              -> <<
                                                [
                                                  terminalArg12 \in
                                                    { [
                                                        indexedArg13 \in {1} |->
                                                          "1"
                                                      ],
                                                      [
                                                        indexedArg14 \in {2} |->
                                                          "2"
                                                      ],
                                                      [
                                                        indexedArg15 \in {3} |->
                                                          "3"
                                                      ] } |->
                                                    ""
                                                ], [field7 |-> 1]
                                              >>
                                            [] FALSE
                                              -> <<
                                                [
                                                  terminalArg16 \in
                                                    { [
                                                        indexedArg17 \in {1} |->
                                                          "1"
                                                      ],
                                                      [
                                                        indexedArg18 \in {2} |->
                                                          "2"
                                                      ],
                                                      [
                                                        indexedArg19 \in {3} |->
                                                          "3"
                                                      ] } |->
                                                    ""
                                                ], [field7 |-> 1]
                                              >>)[
                                            1
                                          ][
                                            [
                                              terminalArg20 \in
                                                { <<TRUE>>, <<FALSE>> } |->
                                                [field8 |->
                                                    [
                                                      terminalArg21 \in
                                                        { 1, 2, 3 } |->
                                                        ""
                                                    ]]
                                            ][
                                              <<TRUE, FALSE>>
                                            ][
                                              "field8"
                                            ]
                                          ]] =
                                        (CASE Head(<<
                                            [field12 |->
                                                <<
                                                  [field13 |-> TRUE], [field14 |->
                                                      "value1_OF_MODEL",
                                                    field15 |-> "1",
                                                    field16 |-> 1]
                                                >>,
                                              field17 |-> TRUE,
                                              field18 |-> "1"], [field12 |->
                                                <<
                                                  [field13 |-> FALSE], [field14 |->
                                                      "value2_OF_MODEL",
                                                    field15 |-> "2",
                                                    field16 |-> 2]
                                                >>,
                                              field17 |-> FALSE,
                                              field18 |-> "2"], [field12 |->
                                                <<
                                                  [field13 |-> TRUE], [field14 |->
                                                      "value3_OF_MODEL",
                                                    field15 |-> "3",
                                                    field16 |-> 3]
                                                >>,
                                              field17 |-> TRUE,
                                              field18 |-> "3"]
                                          >>)
                                            = [field19 |->
                                                <<<<TRUE>>, <<FALSE>>>>,
                                              field20 |->
                                                [field12 |->
                                                    <<
                                                      [field13 |-> FALSE], [field14 |->
                                                          "default_OF_MODEL",
                                                        field15 |-> "",
                                                        field16 |-> 1]
                                                    >>,
                                                  field17 |-> FALSE,
                                                  field18 |-> ""],
                                              field21 |->
                                                <<{"1"}, {"2"}, {"3"}>>][
                                              "field20"
                                            ]
                                            -> [
                                              <<
                                                <<
                                                  "", <<
                                                    [field9 |-> FALSE,
                                                      field10 |-> 1,
                                                      field11 |->
                                                        "default_OF_MODEL"], { "value1_OF_MODEL",
                                                      "value2_OF_MODEL" }, "default_OF_MODEL",
                                                    FALSE
                                                  >>
                                                >>
                                              >>[
                                                1
                                              ] EXCEPT
                                                ![1] = "G3Iox3O"
                                            ]
                                          [] <<TRUE, FALSE>>[1]
                                            \notin { TRUE, FALSE }
                                            -> Head([
                                              <<
                                                <<
                                                  "1", <<
                                                    [field9 |-> TRUE,
                                                      field10 |-> 1,
                                                      field11 |->
                                                        "value1_OF_MODEL"], {"value1_OF_MODEL"},
                                                    "value1_OF_MODEL", TRUE
                                                  >>
                                                >>, <<
                                                  "2", <<
                                                    [field9 |-> FALSE,
                                                      field10 |-> 2,
                                                      field11 |->
                                                        "value2_OF_MODEL"], {"value2_OF_MODEL"},
                                                    "value2_OF_MODEL", FALSE
                                                  >>
                                                >>, <<
                                                  "3", <<
                                                    [field9 |-> TRUE,
                                                      field10 |-> 3,
                                                      field11 |->
                                                        "value3_OF_MODEL"], {"value3_OF_MODEL"},
                                                    "value3_OF_MODEL", TRUE
                                                  >>
                                                >>
                                              >> EXCEPT
                                                ![1] =
                                                  <<
                                                    "", <<
                                                      [field9 |-> FALSE,
                                                        field10 |-> 1,
                                                        field11 |->
                                                          "default_OF_MODEL"], {
                                                      "value1_OF_MODEL",
                                                        "value2_OF_MODEL" }, "default_OF_MODEL",
                                                      FALSE
                                                    >>
                                                  >>
                                            ])
                                          [] [field22 |-> FALSE]["field22"]
                                            -> [
                                              (CASE FALSE
                                                  -> <<
                                                    "", <<
                                                      [field9 |-> FALSE,
                                                        field10 |-> 1,
                                                        field11 |->
                                                          "default_OF_MODEL"], {
                                                      "value1_OF_MODEL",
                                                        "value2_OF_MODEL" }, "default_OF_MODEL",
                                                      FALSE
                                                    >>
                                                  >>) EXCEPT
                                                ![1] = <<"1", "2", "3">>[1]
                                            ])[
                                          1
                                        ]
                                  ] EXCEPT
                                    ![LET (*
                                      @type: ((MODEL) => Str);
                                    *)
                                    LocalOp23(parameter22) == ""
                                    IN
                                    <<
                                      (Head(<<"1", "2", "3">>)), (LocalOp23("default_OF_MODEL")),
                                      (CHOOSE bound24 \in { "1", "2", "3" }:
                                        FALSE), "", (IF FALSE THEN "" ELSE ""), <<
                                        ""
                                      >>[
                                        1
                                      ], ""
                                    >>[
                                      ((1 - 1) % (1 - 1))
                                    ]] =
                                      CHOOSE bound25 \in LET (*
                                        @type: ((Int) => Set(Str));
                                      *)
                                      LocalOp27(parameter26) ==
                                        { <<"1", "2", "3">>[parameter26],
                                          (LET (*
                                            @type: (() => Seq(<<<<Str, MODEL>>>>));
                                          *)
                                          LocalOp28 ==
                                            <<
                                              <<<<"1", "value1_OF_MODEL">>>>, <<
                                                <<"2", "value2_OF_MODEL">>
                                              >>, <<<<"3", "value3_OF_MODEL">>>>
                                            >>
                                          IN
                                          ""),
                                          (Head(<<"1", "2", "3">>)),
                                          "4",
                                          (CASE FALSE -> ""),
                                          <<"1", "2", "3">>[1],
                                          <<
                                            FALSE, "", <<
                                              { TRUE, FALSE }, <<"1", "2", "3">>,
                                              [
                                                terminalArg29 \in
                                                  { "value1_OF_MODEL",
                                                    "value2_OF_MODEL" } |->
                                                  "default_OF_MODEL"
                                              ]
                                            >>, "default_OF_MODEL", "default_OF_MODEL",
                                            FALSE, <<FALSE>>
                                          >>[
                                            2
                                          ] }
                                      IN
                                      LET (*
                                        @type: (() => <<{ field23: Set(Int) }>>);
                                      *)
                                      LocalOp30 ==
                                        [
                                          [
                                            terminalArg31 \in { "1", "2", "3" } |->
                                              <<[field23 |-> { 1, 2, 3 }]>>
                                          ][
                                            ""
                                          ] EXCEPT
                                            ![1] = [field23 |-> { 1, 2, 3 }]
                                        ]
                                      IN
                                      CHOOSE bound32 \in CASE FALSE
                                          -> { {"1"}, {"2"}, {"3"} }
                                        [] FALSE -> { {"1"}, {"2"}, {"3"} }
                                        [] FALSE -> { {"1"}, {"2"}, {"3"} }:
                                        FALSE:
                                        (IF FALSE
                                        THEN {{ [
                                            indexedArg33 \in {{TRUE}} |->
                                              "value1_OF_MODEL"
                                          ],
                                          [
                                            indexedArg34 \in {{FALSE}} |->
                                              "value2_OF_MODEL"
                                          ] }}
                                        ELSE { { [
                                              indexedArg35 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg36 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] },
                                          { [
                                              indexedArg37 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg38 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] },
                                          { [
                                              indexedArg39 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg40 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] },
                                          { [
                                              indexedArg41 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg42 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] },
                                          { [
                                              indexedArg43 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg44 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] },
                                          { [
                                              indexedArg45 \in {{TRUE}} |->
                                                "value1_OF_MODEL"
                                            ],
                                            [
                                              indexedArg46 \in {{FALSE}} |->
                                                "value2_OF_MODEL"
                                            ] } })
                                          \subseteq DOMAIN (CHOOSE bound47 \in {
                                          [
                                              indexedArg48 \in
                                                {{[
                                                  indexedArg49 \in {{TRUE}} |->
                                                    "value1_OF_MODEL"
                                                ]}} |->
                                                [field24 |-> TRUE]
                                            ],
                                            [
                                              indexedArg50 \in
                                                {{[
                                                  indexedArg51 \in {{FALSE}} |->
                                                    "value2_OF_MODEL"
                                                ]}} |->
                                                [field24 |-> FALSE]
                                            ] }:
                                            FALSE)
                                ]})
                              IN
                              (LET (*
                                @type: ((Seq(<<Bool>>)) => Seq(Bool));
                              *)
                              LocalOp54(parameter53) ==
                                IF (CASE FALSE
                                    -> (Head(<<
                                      <<
                                        [field28 |->
                                            [ indexedArg55 \in {1} |-> TRUE ]]
                                      >>, <<
                                        [field28 |->
                                            [ indexedArg56 \in {2} |-> FALSE ]]
                                      >>, <<
                                        [field28 |->
                                            [ indexedArg57 \in {3} |-> TRUE ]]
                                      >>
                                    >>[
                                      1
                                    ]))[
                                      "field28"
                                    ]
                                  [] FALSE
                                    -> IF (FALSE => FALSE)
                                      /\ FALSE \in { TRUE, FALSE }
                                    THEN [field29 |->
                                        [
                                          terminalArg58 \in { 1, 2, 3 } |->
                                            [
                                              terminalArg59 \in { 1, 2, 3 } |->
                                                FALSE
                                            ]
                                        ]][
                                      "field29"
                                    ][
                                      (1 + 1)
                                    ]
                                    ELSE IF <<TRUE, FALSE>>[1]
                                    THEN CHOOSE bound60 \in { [
                                        indexedArg61 \in {1} |->
                                          TRUE
                                      ],
                                      [ indexedArg62 \in {2} |-> FALSE ],
                                      [ indexedArg63 \in {3} |-> TRUE ] }:
                                      FALSE
                                    ELSE [
                                      terminalArg64 \in { 1, 2, 3 } |->
                                        FALSE
                                    ])
                                  \notin { [ indexedArg65 \in {1} |-> TRUE ],
                                    [ indexedArg66 \in {2} |-> FALSE ],
                                    [ indexedArg67 \in {3} |-> TRUE ] }
                                THEN <<TRUE, FALSE>>
                                ELSE <<TRUE, FALSE>>
                              IN
                              Head(<<TRUE, FALSE>>))
                                -> FALSE
                            THEN { {[field5 |-> {"1"}]},
                              {[field5 |-> {"2"}]},
                              {[field5 |-> {"3"}]} }
                            ELSE { {[field5 |-> {"1"}]},
                              {[field5 |-> {"2"}]},
                              {[field5 |-> {"3"}]} }))
                            THEN [field3 |-> "", field4 |-> 1]
                            ELSE [field3 |-> "", field4 |-> 1])
                              \in { [field3 |-> "1", field4 |-> 1],
                                [field3 |-> "2", field4 |-> 2],
                                [field3 |-> "3", field4 |-> 3] }
                              <=> FALSE
                              -> FALSE
                            [] OTHER -> FALSE
                        [] FALSE -> FALSE
                        [] OTHER -> FALSE
                        -> [
                          terminalArg68 \in { "1", "2", "3" } |->
                            <<
                              [field0 |-> FALSE, field1 |-> "", field2 |-> 1], "default_OF_MODEL"
                            >>
                        ]
                      [] FALSE
                        -> [
                          terminalArg69 \in { "1", "2", "3" } |->
                            <<
                              [field0 |-> FALSE, field1 |-> "", field2 |-> 1], "default_OF_MODEL"
                            >>
                        ]
                      [] OTHER
                        -> [
                          terminalArg70 \in { "1", "2", "3" } |->
                            <<
                              [field0 |-> FALSE, field1 |-> "", field2 |-> 1], "default_OF_MODEL"
                            >>
                        ]) EXCEPT
                      ![""] =
                        <<
                          [field0 |-> FALSE, field1 |-> "", field2 |-> 1], "default_OF_MODEL"
                        >>
                  ]}:
                    FALSE) EXCEPT
                    ![""] =
                      <<
                        [field0 |-> FALSE, field1 |-> "", field2 |-> 1], "default_OF_MODEL"
                      >>
                ] })
            IN
            1)
              >= 1
            THEN 1
            ELSE 1)
              + 1
            -> <<{1}, {2}, {3}>>
          [] FALSE -> <<{1}, {2}, {3}>>
          [] OTHER -> <<{1}, {2}, {3}>>
      IN
      LET (*
        @type: ((Int) => MODEL);
      *)
      LocalOp72(parameter71) == "default_OF_MODEL"
      IN
      LET (*@type: ((Str) => Int); *) LocalOp74(parameter73) == 1 IN
      "default_OF_MODEL")}
    /\ var1 = "default_OF_MODEL"
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam75 \in <<>>[1]:
        \E actionParam76 \in { (actionParam75
            >= (CHOOSE bound77 \in { (Head((IF ENABLED (CASE IF \A q78 \in {[field31 |->
                    <<<<TRUE, FALSE>>>>][
                  "field31"
                ]}:
                  (IF Cardinality({ var1,
                    (SubSeq((<<>>
                      \o ((IF (Head(<<
                        <<<<<<"value1_OF_MODEL", {"value1_OF_MODEL"}, 1>>>>>>
                      >>))[
                        1
                      ]
                        = [
                          [field42 |-> FALSE,
                            field43 |-> q78,
                            field44 |-> <<<<"1">>>>,
                            field45 |-> <<<<var0, {"value1_OF_MODEL"}, 1>>>>][
                            "field45"
                          ] EXCEPT
                            ![1] =
                              [field46 |->
                                  <<var1, {"value1_OF_MODEL"}, actionParam75>>][
                                "field46"
                              ]
                        ]
                      THEN (LET (*
                        @type: (() => Set(Bool));
                      *)
                      LocalOp79 == {TRUE}
                      IN
                      [field47 |->
                          <<
                            <<
                              [field38 |->
                                  [field34 |-> 1,
                                    field35 |-> FALSE,
                                    field36 |-> {"1"},
                                    field37 |-> <<1>>],
                                field39 |-> <<{"value1_OF_MODEL"}>>,
                                field40 |-> "",
                                field41 |->
                                  <<<<TRUE, TRUE, "value1_OF_MODEL">>>>]
                            >>
                          >>])[
                        "field47"
                      ][
                        1
                      ]
                      ELSE CHOOSE bound80 \in [
                        terminalArg81 \in {TRUE} |->
                          [
                            terminalArg82 \in {"1"} |->
                              {<<
                                [field38 |->
                                    [field34 |-> 1,
                                      field35 |-> TRUE,
                                      field36 |-> {"1"},
                                      field37 |-> <<1>>],
                                  field39 |-> <<{"value1_OF_MODEL"}>>,
                                  field40 |-> "1",
                                  field41 |->
                                    <<<<TRUE, TRUE, "value1_OF_MODEL">>>>]
                              >>}
                          ]
                      ][
                        FALSE
                      ][
                        (CASE FALSE -> "" [] FALSE -> "" [] OTHER -> "")
                      ]:
                        (CASE FALSE -> <<FALSE>> [] FALSE -> <<FALSE>>)[1])[
                        1
                      ]')[
                        "field41"
                      ]), (Len((IF IsFiniteSet({[
                      (IF FALSE => FALSE
                      THEN [
                        terminalArg83 \in {1} |->
                          [
                            terminalArg84 \in
                              {[field50 |-> [ indexedArg85 \in {1} |-> TRUE ]]} |->
                              FALSE
                          ]
                      ][
                        actionParam75
                      ]
                      ELSE <<
                        [
                          indexedArg86 \in
                            {[field50 |-> [ indexedArg87 \in {1} |-> TRUE ]]} |->
                            TRUE
                        ]
                      >>[
                        1
                      ]) EXCEPT
                        ![(IF FALSE
                        THEN [field50 |-> [ terminalArg88 \in {1} |-> FALSE ]]
                        ELSE [field50 |-> [ terminalArg89 \in {1} |-> FALSE ]])'] =
                          Head(<<1>>) >= actionParam75
                    ]})
                    THEN ((CASE actionParam75 < 1
                        -> Tail(<<
                          <<
                            [field48 |-> [field49 |-> 1]], <<TRUE>>, <<{"1"}>>, [
                              indexedArg90 \in {1} |->
                                TRUE
                            ]
                          >>
                        >>))
                      \o ([field51 |->
                          <<
                            <<
                              [field48 |-> [field49 |-> 1]], <<TRUE>>, <<{"1"}>>,
                              [ indexedArg91 \in {1} |-> TRUE ]
                            >>
                          >>][
                        "field51"
                      ]
                        \o (IF FALSE
                        THEN <<
                          <<
                            [field48 |-> [field49 |-> 1]], <<TRUE>>, <<{"1"}>>, [
                              indexedArg92 \in {1} |->
                                TRUE
                            ]
                          >>
                        >>
                        ELSE <<
                          <<
                            [field48 |-> [field49 |-> 1]], <<TRUE>>, <<{"1"}>>, [
                              indexedArg93 \in {1} |->
                                TRUE
                            ]
                          >>
                        >>)))[
                      (CHOOSE bound94 \in {}:
                        Head(<<1>>)
                          <= (LET (*
                            @type: ((((Set({ field52: MODEL }), Bool) => { field53: <<MODEL, MODEL>>, field54: Seq(Bool), field55: Int }), Seq((<<MODEL>> -> Set(Int))), Str) => Int);
                          *)
                          LocalOp98(parameter95(_, _), parameter96, parameter97) ==
                            actionParam75
                          IN
                          LET (*@type: (() => Int); *) LocalOp99 == 1 IN bound94))
                    ]'
                    ELSE IF (CASE {[
                        indexedArg100 \in {"value1_OF_MODEL"} |->
                          {TRUE}
                      ]}
                        \subseteq {[
                          indexedArg101 \in {"value1_OF_MODEL"} |->
                            {TRUE}
                        ]}
                        -> 1 + actionParam75
                      [] FALSE => FALSE -> <<1>>[1])
                      % (Head(<<<<1>>>>))[1]
                      > (LET (*
                        @type: (() => Seq(Str));
                      *)
                      LocalOp102 ==
                        <<<<TRUE>>, <<"value1_OF_MODEL">>, <<"1">>>>[3]
                          \o (IF FALSE THEN <<"1">> ELSE <<"1">>)
                      IN
                      Head(<<>>))
                    THEN ((CHOOSE bound103 \in {
                      filtered104 \in
                        {<<
                          <<
                            [field48 |-> [field49 |-> 1]], <<TRUE>>, <<{"1"}>>, [
                              indexedArg105 \in {1} |->
                                TRUE
                            ]
                          >>
                        >>}:
                        FALSE
                    }:
                      ~FALSE)')[
                      1
                    ]
                    ELSE <<
                      [field48 |->
                          [field49 |->
                              Len(<<
                                [
                                  indexedArg106 \in {{"1"}} |->
                                    <<[ indexedArg107 \in {1} |-> "1" ], 1, 1>>
                                ]
                              >>)]], (Head((Tail((<<<<TRUE>>>> \o <<<<TRUE>>>>))))),
                      (LET (*
                        @type: ((MODEL) => Str);
                      *)
                      LocalOp109(parameter108) ==
                        (<<"1">> \o <<"1">>)[(Len(<<1>>))]
                      IN
                      CHOOSE bound110 \in {<<{"1"}>>}': IsFiniteSet({1})), <<
                        [
                          terminalArg111 \in {[field56 |-> <<"1">>]} |->
                            [ terminalArg112 \in {1} |-> FALSE ]
                        ][
                          [field56 |-> <<"1">>]
                        ]
                      >>[
                        ((-actionParam75) \div (1 + actionParam75))
                      ]
                    >>)[
                      3
                    ])), ((actionParam75 - actionParam75) ^ Head(<<<<1>>>>[1]))))[
                      actionParam75
                    ][
                      3
                    ],
                    "default_OF_MODEL" })
                    < 1
                  THEN [field32 |-> var0, field33 |-> <<"1", "2", "3">>]
                  ELSE [field32 |-> var1, field33 |-> <<"1", "2", "3">>])[
                    "field32"
                  ]
                    \notin { "value1_OF_MODEL", "value2_OF_MODEL" }
                THEN FALSE
                ELSE FALSE
                  -> FALSE)
                <=> FALSE
              THEN <<
                <<<<[field30 |-> 1]>>>>, <<<<[field30 |-> 2]>>>>, <<
                  <<[field30 |-> 3]>>
                >>
              >>
              ELSE <<
                <<<<[field30 |-> 1]>>>>, <<<<[field30 |-> 2]>>>>, <<
                  <<[field30 |-> 3]>>
                >>
              >>))),
              <<<<[field30 |-> 1]>>, <<[field30 |-> 2]>>, <<[field30 |-> 3]>>>>,
              <<<<[field30 |-> 1]>>, <<[field30 |-> 2]>>, <<[field30 |-> 3]>>>>,
              <<<<[field30 |-> 1]>>, <<[field30 |-> 2]>>, <<[field30 |-> 3]>>>>,
              <<<<[field30 |-> 1]>>, <<[field30 |-> 2]>>, <<[field30 |-> 3]>>>>,
              <<<<[field30 |-> 1]>>, <<[field30 |-> 2]>>, <<[field30 |-> 3]>>>> }:
              FALSE)[
              actionParam75
            ][
              1
            ][
              "field30"
            ]),
          FALSE,
          FALSE }:
          step < 5
            /\ var0' = "default_OF_MODEL"
            /\ var1' \in { "value1_OF_MODEL", "value2_OF_MODEL" }
            /\ step' = step + 1)
      \/ (step < 5
        /\ ((var0'
              \in { (Head((SubSeq((CHOOSE bound113 \in [
                  <<
                    {<<[ indexedArg114 \in {1} |-> "value1_OF_MODEL" ]>>}, {<<
                      [ indexedArg115 \in {2} |-> "value2_OF_MODEL" ]
                    >>}, {<<[ indexedArg116 \in {3} |-> "value3_OF_MODEL" ]>>}
                  >> EXCEPT
                    ![(LET (*
                      @type: ((Seq(((Bool -> Bool) -> <<Str, Bool, Str, MODEL, Bool, Str, MODEL, MODEL>>))) => Seq(Int));
                    *)
                    LocalOp118(parameter117) ==
                      (LET (*
                        @type: (() => <<Seq(Int)>>);
                      *)
                      LocalOp119 ==
                        IF [field57 |-> "",
                          field58 |-> [field59 |-> 1]["field59"]]
                          = [
                            [
                              (CASE ENABLED (UNCHANGED ((IF Head(<<>>)
                                    > Cardinality({ (Tail(<<var0>>)),
                                      [
                                        <<
                                          <<
                                            "value1_OF_MODEL", "value2_OF_MODEL"
                                          >>
                                        >>[
                                          1
                                        ] EXCEPT
                                          ![(Head((IF var0 = var1
                                          THEN CHOOSE bound120 \in { <<
                                              <<
                                                [
                                                  indexedArg121 \in
                                                    {[
                                                      indexedArg122 \in {TRUE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg123 \in
                                                                {1} |->
                                                                "1"
                                                            ],
                                                          field61 |-> {1}]
                                                    ]} |->
                                                    1
                                                ]
                                              >>
                                            >>,
                                            <<
                                              <<
                                                [
                                                  indexedArg124 \in
                                                    {[
                                                      indexedArg125 \in {FALSE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg126 \in
                                                                {2} |->
                                                                "2"
                                                            ],
                                                          field61 |-> {2}]
                                                    ]} |->
                                                    2
                                                ]
                                              >>
                                            >> }:
                                            FALSE
                                          ELSE Head(<<
                                            <<
                                              <<
                                                [
                                                  indexedArg127 \in
                                                    {[
                                                      indexedArg128 \in {TRUE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg129 \in
                                                                {1} |->
                                                                "1"
                                                            ],
                                                          field61 |-> {1}]
                                                    ]} |->
                                                    1
                                                ]
                                              >>
                                            >>, <<
                                              <<
                                                [
                                                  indexedArg130 \in
                                                    {[
                                                      indexedArg131 \in {FALSE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg132 \in
                                                                {2} |->
                                                                "2"
                                                            ],
                                                          field61 |-> {2}]
                                                    ]} |->
                                                    2
                                                ]
                                              >>
                                            >>
                                          >>))))[
                                            <<
                                              <<
                                                1, FALSE, "default_OF_MODEL", {<<
                                                  "1"
                                                >>}
                                              >>[
                                                1
                                              ], (1 \div 1)
                                            >>[
                                              ((CASE FALSE -> 1
                                                [] FALSE -> 1
                                                [] FALSE -> 1
                                                [] OTHER -> 1)
                                                ^ (CASE FALSE -> 1 [] OTHER -> 1))
                                            ]
                                          ][
                                            (Head(((LET (*
                                              @type: (() => Int);
                                            *)
                                            LocalOp139 == 1
                                            IN
                                            SubSeq(<<
                                              <<
                                                [
                                                  indexedArg133 \in
                                                    {<<
                                                      <<"value1_OF_MODEL">>, "value1_OF_MODEL"
                                                    >>} |->
                                                    [
                                                      indexedArg134 \in {TRUE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg135 \in
                                                                {1} |->
                                                                "1"
                                                            ],
                                                          field61 |-> {1}]
                                                    ]
                                                ]
                                              >>, <<
                                                [
                                                  indexedArg136 \in
                                                    {<<
                                                      <<"value2_OF_MODEL">>, "value2_OF_MODEL"
                                                    >>} |->
                                                    [
                                                      indexedArg137 \in {FALSE} |->
                                                        [field60 |->
                                                            [
                                                              indexedArg138 \in
                                                                {2} |->
                                                                "2"
                                                            ],
                                                          field61 |-> {2}]
                                                    ]
                                                ]
                                              >>
                                            >>[
                                              1
                                            ], (1 * 1), (LET (*
                                              @type: ((Int) => Int);
                                            *)
                                            LocalOp141(parameter140) == 1
                                            IN
                                            1))))))[
                                              (LET (*
                                                @type: ((Int) => Seq(MODEL));
                                              *)
                                              LocalOp143(parameter142) ==
                                                CASE FALSE
                                                    -> Append(<<
                                                      "value1_OF_MODEL", "value2_OF_MODEL"
                                                    >>, var0)
                                              IN
                                              LET (*
                                                @type: ((Set(<<{ field62: MODEL, field63: Bool, field64: MODEL }, (Str -> Str), MODEL, Int, MODEL, Seq(Str), { field65: MODEL, field66: Str }>>), MODEL, Int) => <<Seq(MODEL), MODEL>>);
                                              *)
                                              LocalOp147(parameter144, parameter145,
                                              parameter146) ==
                                                <<
                                                  <<
                                                    <<
                                                      <<"value1_OF_MODEL">>, "value1_OF_MODEL"
                                                    >>, <<
                                                      <<"value2_OF_MODEL">>, "value2_OF_MODEL"
                                                    >>
                                                  >>
                                                >>[
                                                  1
                                                ][
                                                  [
                                                    terminalArg148 \in
                                                      { <<<<"1">>>>, <<<<"2">>>>
                                                      } |->
                                                      parameter146
                                                  ][
                                                    <<<<"1">>, <<"2">>>>
                                                  ]
                                                ]
                                              IN
                                              LET (*
                                                @type: (() => Int);
                                              *)
                                              LocalOp149 ==
                                                [
                                                  terminalArg150 \in
                                                    { "value1_OF_MODEL",
                                                      "value2_OF_MODEL" } |->
                                                    1
                                                ][
                                                  var1
                                                ]
                                              IN
                                              LET (*
                                                @type: ((Bool) => (MODEL -> { field67: <<MODEL>> }));
                                              *)
                                              LocalOp152(parameter151) ==
                                                CHOOSE bound153 \in { [
                                                    indexedArg154 \in
                                                      {"value1_OF_MODEL"} |->
                                                      [field67 |->
                                                          <<"value1_OF_MODEL">>]
                                                  ],
                                                  [
                                                    indexedArg155 \in
                                                      {"value2_OF_MODEL"} |->
                                                      [field67 |->
                                                          <<"value2_OF_MODEL">>]
                                                  ] }:
                                                  parameter151
                                              IN
                                              LET (*
                                                @type: ((Str, Set(Int), Set(Seq({ field68: Bool })), (Str -> { field69: { field70: Str } }), Int) => Bool);
                                              *)
                                              LocalOp161(parameter156, parameter157,
                                              parameter158, parameter159, parameter160) ==
                                                CHOOSE bound162 \in { TRUE,
                                                  FALSE }:
                                                  FALSE
                                              IN
                                              [
                                                terminalArg163 \in { 1, 2 } |->
                                                  <<
                                                    <<"value1_OF_MODEL">>, "default_OF_MODEL"
                                                  >>
                                              ][
                                                1
                                              ])
                                            ]
                                          ]] =
                                            CHOOSE bound164 \in IF Len(<<>>)
                                              >= (IF ~FALSE
                                              THEN 1 % 1
                                              ELSE Len(<<
                                                "value1_OF_MODEL", "value2_OF_MODEL"
                                              >>))
                                            THEN {}
                                            ELSE { <<
                                                <<
                                                  [
                                                    terminalArg165 \in
                                                      {"value1_OF_MODEL"} |->
                                                      var0
                                                  ], var1
                                                >>, [
                                                  terminalArg166 \in
                                                    {{<<
                                                      "value1_OF_MODEL", [field71 |->
                                                          "1"]
                                                    >>}} |->
                                                    "default_OF_MODEL"
                                                ], FALSE
                                              >>[
                                                2
                                              ][
                                                {<<var0, [field71 |-> ""]>>}
                                              ],
                                              var1 }:
                                              [
                                                [
                                                  terminalArg167 \in
                                                    { {1}, {2} } |->
                                                    1
                                                ] EXCEPT
                                                  ![{ 1, 2 }] = 1
                                              ][
                                                (DOMAIN (<<
                                                  <<"value1_OF_MODEL">>, <<
                                                    "value2_OF_MODEL"
                                                  >>
                                                >>))
                                              ]
                                                \div [field73 |->
                                                    [field72 |-> 1]][
                                                  "field73"
                                                ][
                                                  "field72"
                                                ]
                                                >= (CASE (IF FALSE THEN 1 ELSE 1)
                                                    >= 1 \div 1
                                                    -> Head(<<1, 2>>)
                                                      - Head(<<1, 2>>))
                                      ],
                                      <<>>[
                                        (Head((CHOOSE bound168 \in (LET (*
                                          @type: ((MODEL, Set({ field74: Seq(Int), field75: <<MODEL, MODEL>> })) => Seq(Set(Seq(Int))));
                                        *)
                                        LocalOp171(parameter169, parameter170) ==
                                          <<{<<1>>}, {<<2>>}>>
                                        IN
                                        <<{<<1>>}, {<<2>>}>>)[
                                          (CASE FALSE -> 1)
                                        ]:
                                          FALSE /\ Head(<<TRUE, FALSE>>)))
                                          % [
                                            <<
                                              { TRUE, FALSE }, FALSE, [
                                                terminalArg172 \in
                                                  { <<1>>, <<2>> } |->
                                                  <<1>>
                                              ]
                                            >> EXCEPT
                                              ![3] =
                                                [
                                                  terminalArg173 \in
                                                    { <<1>>, <<2>> } |->
                                                    <<1>>
                                                ]
                                          ][
                                            3
                                          ][
                                            (IF FALSE
                                            THEN [field76 |-> <<1>>]
                                            ELSE [field76 |-> <<1>>])[
                                              "field76"
                                            ]
                                          ][
                                            1
                                          ])
                                      ],
                                      (CASE {}
                                          \subseteq { (CASE FALSE
                                                -> [
                                                  terminalArg174 \in
                                                    {[
                                                      indexedArg175 \in
                                                        {[
                                                          indexedArg176 \in
                                                            {[
                                                              indexedArg177 \in
                                                                {1} |->
                                                                "1"
                                                            ]} |->
                                                            [
                                                              indexedArg178 \in
                                                                {TRUE} |->
                                                                "value1_OF_MODEL"
                                                            ]
                                                        ]} |->
                                                        [field77 |->
                                                            "value1_OF_MODEL"]
                                                    ]} |->
                                                    [
                                                      terminalArg179 \in
                                                        {<<<<"1">>>>} |->
                                                        ""
                                                    ]
                                                ])[
                                              <<
                                                [
                                                  indexedArg180 \in
                                                    {[
                                                      indexedArg181 \in
                                                        {[
                                                          indexedArg182 \in {1} |->
                                                            "1"
                                                        ]} |->
                                                        [
                                                          indexedArg183 \in
                                                            {TRUE} |->
                                                            "value1_OF_MODEL"
                                                        ]
                                                    ]} |->
                                                    [field77 |->
                                                        "value1_OF_MODEL"]
                                                ]
                                              >>[
                                                1
                                              ]
                                            ],
                                            [ arg184 \in {<<<<"1">>>>} |-> "" ] }
                                            \intersect { [
                                                indexedArg185 \in {<<<<"1">>>>} |->
                                                  "1"
                                              ],
                                              [
                                                indexedArg186 \in {<<<<"2">>>>} |->
                                                  "2"
                                              ] }
                                          -> <<
                                            "value1_OF_MODEL", "value2_OF_MODEL"
                                          >>) })
                                  THEN <<"1", "2", "3">>
                                  ELSE <<"1", "2", "3">>)[
                                    1
                                  ]))
                                  -> [field57 |-> "", field58 |-> 1]) EXCEPT
                                !["field58"] = 1
                            ] EXCEPT
                              !["field57"] = ""
                          ]
                        THEN <<<<1, 2, 3>>>>
                        ELSE <<<<1, 2, 3>>>>
                      IN
                      LET (*
                        @type: (() => <<Seq(Int)>>);
                      *)
                      LocalOp187 == <<<<1, 2, 3>>>>
                      IN
                      <<<<1, 2, 3>>>>)[
                        1
                      ]
                    IN
                    Head(<<1, 2, 3>>))] =
                      { <<[ indexedArg188 \in {1} |-> "value1_OF_MODEL" ]>>,
                        <<[ indexedArg189 \in {2} |-> "value2_OF_MODEL" ]>>,
                        <<[ indexedArg190 \in {3} |-> "value3_OF_MODEL" ]>> }
                ][
                  1
                ]:
                  FALSE), 1, 1))))[
                  1
                ],
                var1,
                "default_OF_MODEL",
                var0,
                var1,
                "default_OF_MODEL" }
                \intersect { "value1_OF_MODEL", "value2_OF_MODEL" }
            /\ var1' \in { "value1_OF_MODEL", "value2_OF_MODEL" })
          \/ (var0' \in { "value1_OF_MODEL", "value2_OF_MODEL" }
            /\ UNCHANGED var1))
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv == Cardinality(BOOLEAN) < step

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
