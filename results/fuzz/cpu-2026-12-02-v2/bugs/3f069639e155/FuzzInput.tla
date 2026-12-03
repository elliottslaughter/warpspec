------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: <<((Bool -> Str) -> Bool)>>;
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
Act2 ==
  var1'
    = (LET (*
      @type: (() => Bool);
    *)
    LocalOp3 ==
      (LET (*@type: (() => Bool); *) LocalOp4 == var0 IN
        LET (*
          @type: ((((Set(MODEL), <<{ field0: Str, field1: Int, field2: Str, field3: Str }>>, (Bool -> <<Bool>>), Bool, { field4: Bool }) => <<Str>>), Bool, MODEL, Set({ field5: Bool }), (Bool -> Seq(Seq(Str))), MODEL) => <<Seq(Set(Int))>>);
        *)
        LocalOp11(parameter5(_, _, _, _, _), parameter6, parameter7, parameter8,
        parameter9, parameter10) ==
          (Head(<<
            (CHOOSE bound12 \in (LET (*
              @type: ((Int) => { field16: Seq(Seq(Int)), field17: Set(Seq(<<Seq(Set(Int))>>)), field18: Seq({ field6: Int }), field19: { field14: Bool, field15: Seq(Str), field7: Set(Bool), field8: { field10: Str, field11: Str, field12: Int, field13: Bool, field9: Bool } }, field20: Bool });
            *)
            LocalOp14(parameter13) ==
              (Head((IF ~(\E q15 \in { (LET (*
                  @type: (((Str -> Set(MODEL))) => Str);
                *)
                LocalOp17(parameter16) ==
                  <<
                    (CASE (IF LocalOp4
                      THEN (IF (CASE LocalOp4
                          -> Tail(<<
                            [field4 |-> parameter6]["field4"], var0, ([
                              terminalArg18 \in {"value1_OF_MODEL"} |->
                                var0
                            ]
                              \in {[
                                indexedArg19 \in {"value1_OF_MODEL"} |->
                                  TRUE
                              ]})
                          >>)
                        [] OTHER
                          -> (CASE parameter6
                              -> <<
                                [field22 |-> <<TRUE>>], [field22 |-> <<FALSE>>]
                              >>[
                                parameter13
                              ]
                            [] OTHER -> [field22 |-> <<TRUE, FALSE>>])[
                            "field22"
                          ])[
                        [ terminalArg20 \in { "1", "2", "3" } |-> 1 ][
                          (CHOOSE bound21 \in { <<"">>, <<"">> }: FALSE)[1]
                        ]
                      ]
                      THEN [
                        var1 EXCEPT
                          ![1] =
                            [
                              (Head(<<
                                [field24 |-> <<{"1"}, "1", [field23 |-> TRUE]>>,
                                  field25 |->
                                    <<
                                      [
                                        indexedArg22 \in
                                          {[ indexedArg23 \in {TRUE} |-> "1" ]} |->
                                          TRUE
                                      ]
                                    >>], [field24 |->
                                    <<{"2"}, "2", [field23 |-> FALSE]>>,
                                  field25 |->
                                    <<
                                      [
                                        indexedArg24 \in
                                          {[ indexedArg25 \in {FALSE} |-> "2" ]} |->
                                          FALSE
                                      ]
                                    >>], [field24 |->
                                    <<{"3"}, "3", [field23 |-> TRUE]>>,
                                  field25 |->
                                    <<
                                      [
                                        indexedArg26 \in
                                          {[ indexedArg27 \in {TRUE} |-> "3" ]} |->
                                          TRUE
                                      ]
                                    >>]
                              >>)) EXCEPT
                                !["field24"] =
                                  <<
                                    { "1", "2", "3" }, "", [field23 |->
                                        parameter6]
                                  >>
                            ][
                              "field25"
                            ][
                              1
                            ]
                      ]
                      ELSE IF var0
                      THEN Head([
                        [field26 |->
                            { [ indexedArg31 \in {TRUE} |-> TRUE ],
                              [ indexedArg32 \in {FALSE} |-> FALSE ] },
                          field27 |->
                            [ terminalArg33 \in { 1, 2, 3 } |-> parameter7 ],
                          field28 |->
                            [
                              terminalArg34 \in { "1", "2", "3" } |->
                                <<
                                  <<
                                    [
                                      indexedArg35 \in
                                        {[ indexedArg36 \in {TRUE} |-> "1" ]} |->
                                        TRUE
                                    ]
                                  >>
                                >>
                            ]][
                          "field28"
                        ] EXCEPT
                          ![LET (*@type: (() => Str); *) LocalOp28 == "" IN ""] =
                            <<
                              var1, <<
                                [
                                  terminalArg29 \in
                                    {[ indexedArg30 \in {TRUE} |-> "1" ]} |->
                                    var0
                                ]
                              >>, var1
                            >>
                      ][
                        (CHOOSE bound37 \in { "", "", "" }: LocalOp4)
                      ])
                      ELSE var1)[
                        1
                      ]
                      ELSE [
                        arg38 \in
                          ({ (IF parameter6
                            THEN IF FALSE
                            THEN <<
                              [ terminalArg39 \in {{"1"}} |-> parameter6 ], <<
                                <<"value1_OF_MODEL">>
                              >>, [ terminalArg40 \in {TRUE} |-> "" ]
                            >>
                            ELSE <<
                              [ terminalArg41 \in {{"1"}} |-> var0 ], <<
                                <<"value1_OF_MODEL">>
                              >>, [ terminalArg42 \in {TRUE} |-> "" ]
                            >>
                            ELSE <<
                              <<
                                [ indexedArg43 \in {{"1"}} |-> TRUE ], <<
                                  <<"value1_OF_MODEL">>
                                >>, [ indexedArg44 \in {TRUE} |-> "1" ]
                              >>
                            >>[
                              parameter13
                            ])[
                              3
                            ],
                            [
                              arg45 \in {(\E q46 \in {{1}}: FALSE)} |->
                                CHOOSE bound47 \in [field29 |-> {"1"}][
                                  "field29"
                                ]:
                                  [field30 |-> <<bound47>>, field31 |-> ""]
                                    = [field30 |-> <<bound47>>, field31 |-> ""]
                            ] }
                            \ {
                              filtered48 \in
                                { (LET (*
                                    @type: (() => (Bool -> Str));
                                  *)
                                  LocalOp49 == [ arg50 \in {TRUE} |-> "" ]
                                  IN
                                  Head(<<[ indexedArg51 \in {TRUE} |-> "1" ]>>)),
                                  <<<<[ indexedArg52 \in {TRUE} |-> "1" ]>>>>[1][
                                    (-1)
                                  ],
                                  [
                                    <<[ indexedArg53 \in {TRUE} |-> "1" ]>> EXCEPT
                                      ![parameter13] =
                                        [ terminalArg54 \in {TRUE} |-> "" ]
                                  ][
                                    <<1>>[1]
                                  ] }:
                                parameter6
                            })
                            \union (CHOOSE bound55 \in IF \A q56 \in { [field32 |->
                                  [
                                    indexedArg57 \in {<<1>>} |->
                                      [
                                        indexedArg58 \in {"value1_OF_MODEL"} |->
                                          1
                                      ]
                                  ]],
                              [field32 |->
                                  [
                                    indexedArg59 \in {<<2>>} |->
                                      [
                                        indexedArg60 \in {"value2_OF_MODEL"} |->
                                          2
                                      ]
                                  ]],
                              [field32 |->
                                  [
                                    indexedArg61 \in {<<3>>} |->
                                      [
                                        indexedArg62 \in {"value3_OF_MODEL"} |->
                                          3
                                      ]
                                  ]] }:
                              parameter6
                            THEN {{[field33 |->
                                [ terminalArg63 \in { TRUE, FALSE } |-> "" ]][
                              "field33"
                            ]}}
                            ELSE UNION ({
                              filtered64 \in
                                { {{[ indexedArg65 \in {TRUE} |-> "1" ]}},
                                  {{[ indexedArg66 \in {TRUE} |-> "1" ]}} }:
                                ~parameter6
                            }):
                              var0) |->
                          <<
                            (CASE ENABLED (<<var0>>_(<<TRUE>>))
                                -> [
                                  arg67 \in {arg38} |->
                                    IsFiniteSet({<<"1">>})
                                ]
                              [] OTHER
                                -> (LET (*
                                  @type: (() => <<((Bool -> Str) -> Bool)>>);
                                *)
                                LocalOp68 ==
                                  <<
                                    [
                                      terminalArg69 \in
                                        {[ indexedArg70 \in {TRUE} |-> "1" ]} |->
                                        FALSE
                                    ]
                                  >>
                                IN
                                LET (*
                                  @type: (() => <<((Bool -> Str) -> Bool)>>);
                                *)
                                LocalOp71 == var1
                                IN
                                <<
                                  [
                                    terminalArg72 \in
                                      {[ indexedArg73 \in {TRUE} |-> "1" ]} |->
                                      parameter6
                                  ]
                                >>)[
                                  1
                                ]), (Head(<<
                              <<
                                [field34 |->
                                    [
                                      indexedArg74 \in
                                        {[ indexedArg75 \in {TRUE} |-> "1" ]} |->
                                        TRUE
                                    ]]
                              >>, <<{"value1_OF_MODEL"}>>
                            >>[
                              1
                            ]))[
                              "field34"
                            ]
                          >>[
                            (IF var0
                            THEN [field35 |->
                                [
                                  terminalArg76 \in { <<TRUE>>, <<FALSE>> } |->
                                    <<var0>>
                                ],
                              field36 |->
                                [
                                  terminalArg77 \in
                                    { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                    parameter13
                                ]][
                              "field36"
                            ][
                              parameter10
                            ]
                              \div 1
                            ELSE parameter13)
                          ][
                            [ terminalArg78 \in { TRUE, FALSE } |-> "" ]
                          ]
                      ])[
                        [ terminalArg79 \in { TRUE, FALSE } |-> "" ]
                      ]
                        -> <<"">>
                      [] OTHER -> <<"">>)[
                      1
                    ]
                  >>[
                    1
                  ]
                IN
                [
                  terminalArg80 \in { 1, 2, 3 } |->
                    <<
                      <<
                        {[ indexedArg81 \in {TRUE} |-> "value1_OF_MODEL" ]}, <<
                          <<"1">>, "default_OF_MODEL", <<"1">>, {"value1_OF_MODEL"}
                        >>, 1, <<parameter7>>, parameter13, <<<<TRUE>>>>, <<
                          [field21 |-> "1"]
                        >>, parameter10
                      >>
                    >>
                ])[
                  1
                ][
                  1
                ],
                <<
                  { [ indexedArg82 \in {TRUE} |-> "value1_OF_MODEL" ],
                    [ indexedArg83 \in {FALSE} |-> "value2_OF_MODEL" ] }, <<
                    <<"1", "2", "3">>, "default_OF_MODEL", <<"1", "2", "3">>, { "value1_OF_MODEL",
                      "value2_OF_MODEL" }
                  >>, parameter13, <<parameter7>>, 1, <<<<TRUE>>, <<FALSE>>>>, <<
                    [field21 |-> "1"], [field21 |-> "2"], [field21 |-> "3"]
                  >>, parameter10
                >>,
                <<
                  { [ indexedArg84 \in {TRUE} |-> "value1_OF_MODEL" ],
                    [ indexedArg85 \in {FALSE} |-> "value2_OF_MODEL" ] }, <<
                    <<"1", "2", "3">>, "default_OF_MODEL", <<"1", "2", "3">>, { "value1_OF_MODEL",
                      "value2_OF_MODEL" }
                  >>, parameter13, <<parameter7>>, 1, <<<<TRUE>>, <<FALSE>>>>, <<
                    [field21 |-> "1"], [field21 |-> "2"], [field21 |-> "3"]
                  >>, parameter10
                >>,
                <<
                  { [ indexedArg86 \in {TRUE} |-> "value1_OF_MODEL" ],
                    [ indexedArg87 \in {FALSE} |-> "value2_OF_MODEL" ] }, <<
                    <<"1", "2", "3">>, "default_OF_MODEL", <<"1", "2", "3">>, { "value1_OF_MODEL",
                      "value2_OF_MODEL" }
                  >>, parameter13, <<parameter7>>, 1, <<<<TRUE>>, <<FALSE>>>>, <<
                    [field21 |-> "1"], [field21 |-> "2"], [field21 |-> "3"]
                  >>, parameter10
                >> }:
                FALSE)
              THEN <<
                <<
                  [field16 |-> <<<<1>>>>,
                    field17 |-> {<<<<<<{1}>>>>>>},
                    field18 |-> <<[field6 |-> 1]>>,
                    field19 |->
                      [field7 |-> {TRUE},
                        field8 |->
                          [field9 |-> TRUE,
                            field10 |-> "1",
                            field11 |-> "1",
                            field12 |-> 1,
                            field13 |-> TRUE],
                        field14 |-> TRUE,
                        field15 |-> <<"1">>],
                    field20 |-> TRUE]
                >>, <<
                  [field16 |-> <<<<2>>>>,
                    field17 |-> {<<<<<<{2}>>>>>>},
                    field18 |-> <<[field6 |-> 2]>>,
                    field19 |->
                      [field7 |-> {FALSE},
                        field8 |->
                          [field9 |-> FALSE,
                            field10 |-> "2",
                            field11 |-> "2",
                            field12 |-> 2,
                            field13 |-> FALSE],
                        field14 |-> FALSE,
                        field15 |-> <<"2">>],
                    field20 |-> FALSE]
                >>, <<
                  [field16 |-> <<<<3>>>>,
                    field17 |-> {<<<<<<{3}>>>>>>},
                    field18 |-> <<[field6 |-> 3]>>,
                    field19 |->
                      [field7 |-> {TRUE},
                        field8 |->
                          [field9 |-> TRUE,
                            field10 |-> "3",
                            field11 |-> "3",
                            field12 |-> 3,
                            field13 |-> TRUE],
                        field14 |-> TRUE,
                        field15 |-> <<"3">>],
                    field20 |-> TRUE]
                >>
              >>
              ELSE <<
                <<
                  [field16 |-> <<<<1>>>>,
                    field17 |-> {<<<<<<{1}>>>>>>},
                    field18 |-> <<[field6 |-> 1]>>,
                    field19 |->
                      [field7 |-> {TRUE},
                        field8 |->
                          [field9 |-> TRUE,
                            field10 |-> "1",
                            field11 |-> "1",
                            field12 |-> 1,
                            field13 |-> TRUE],
                        field14 |-> TRUE,
                        field15 |-> <<"1">>],
                    field20 |-> TRUE]
                >>, <<
                  [field16 |-> <<<<2>>>>,
                    field17 |-> {<<<<<<{2}>>>>>>},
                    field18 |-> <<[field6 |-> 2]>>,
                    field19 |->
                      [field7 |-> {FALSE},
                        field8 |->
                          [field9 |-> FALSE,
                            field10 |-> "2",
                            field11 |-> "2",
                            field12 |-> 2,
                            field13 |-> FALSE],
                        field14 |-> FALSE,
                        field15 |-> <<"2">>],
                    field20 |-> FALSE]
                >>, <<
                  [field16 |-> <<<<3>>>>,
                    field17 |-> {<<<<<<{3}>>>>>>},
                    field18 |-> <<[field6 |-> 3]>>,
                    field19 |->
                      [field7 |-> {TRUE},
                        field8 |->
                          [field9 |-> TRUE,
                            field10 |-> "3",
                            field11 |-> "3",
                            field12 |-> 3,
                            field13 |-> TRUE],
                        field14 |-> TRUE,
                        field15 |-> <<"3">>],
                    field20 |-> TRUE]
                >>
              >>)))[
                1
              ]
            IN
            [field16 |-> <<<<1>>, <<2>>, <<3>>>>,
              field17 |-> { <<<<<<{1}>>>>>>, <<<<<<{2}>>>>>>, <<<<<<{3}>>>>>> },
              field18 |-> <<[field6 |-> 1], [field6 |-> 2], [field6 |-> 3]>>,
              field19 |->
                [field7 |-> { TRUE, FALSE },
                  field8 |->
                    [field9 |-> parameter6,
                      field10 |-> "",
                      field11 |-> "",
                      field12 |-> 1,
                      field13 |-> var0],
                  field14 |-> FALSE,
                  field15 |-> <<"1", "2", "3">>],
              field20 |-> parameter6])[
              "field17"
            ]:
              var0), <<<<<<{1}>>>>, <<<<{2}>>>>, <<<<{3}>>>>>>, <<
              <<<<{1}>>>>, <<<<{2}>>>>, <<<<{3}>>>>
            >>, <<<<<<{1}>>>>, <<<<{2}>>>>, <<<<{3}>>>>>>, <<
              <<<<{1}>>>>, <<<<{2}>>>>, <<<<{3}>>>>
            >>
          >>))[
            1
          ]
        IN
        LET (*@type: (() => Bool); *) LocalOp88 == var0 IN
        LET (*
          @type: (() => Set(<<{ field37: Str }>>));
        *)
        LocalOp89 ==
          { <<[field37 |-> "1"]>>, <<[field37 |-> "2"]>>, <<[field37 |-> "3"]>> }
        IN
        LET (*
          @type: ((Bool) => Bool);
        *)
        LocalOp91(parameter90) == parameter90
        IN
        var0)
    IN
    LET (*
      @type: (({ field38: Str, field39: Seq(Int) }, MODEL) => <<MODEL>>);
    *)
    LocalOp94(parameter92, parameter93) == <<parameter93>>
    IN
    LET (*
      @type: ((((Str, Set(<<Str, Bool>>), ((MODEL -> Str) -> MODEL)) => Seq(Int)), Bool) => (Str -> Set(Set(MODEL))));
    *)
    LocalOp97(parameter95(_, _, _), parameter96) ==
      [
        terminalArg98 \in { "1", "2", "3" } |->
          { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} }
      ]
    IN
    var1)

(*
  @type: (({ field40: MODEL, field41: { field42: Set(MODEL), field43: Str, field44: Bool }, field45: Int }, Int, Seq(Str)) => Bool);
*)
Act102(actionArg99, actionArg100, actionArg101) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*
        @type: (() => Bool);
      *)
      LocalOp103 ==
        (IF Head((CHOOSE bound104 \in {}:
          (LET (*
            @type: ((((MODEL) => Bool)) => Set(Set(Int)));
          *)
          LocalOp106(parameter105(_)) ==
            { (IF CHOOSE bound107 \in {
                (FALSE):
                  mapped108 \in
                    { ((CASE (IF CASE (LET (*
                            @type: (() => ({ field46: Set(Str), field47: ({ field48: Str } -> Set(Str)) } -> Bool));
                          *)
                          LocalOp109 ==
                            Head([field52 |->
                                <<
                                  [
                                    indexedArg110 \in
                                      {[field46 |-> {"1"},
                                        field47 |->
                                          [
                                            indexedArg111 \in
                                              {[field48 |-> "1"]} |->
                                              {"1"}
                                          ]]} |->
                                      TRUE
                                  ], [
                                    indexedArg112 \in
                                      {[field46 |-> {"2"},
                                        field47 |->
                                          [
                                            indexedArg113 \in
                                              {[field48 |-> "2"]} |->
                                              {"2"}
                                          ]]} |->
                                      FALSE
                                  ], [
                                    indexedArg114 \in
                                      {[field46 |-> {"3"},
                                        field47 |->
                                          [
                                            indexedArg115 \in
                                              {[field48 |-> "3"]} |->
                                              {"3"}
                                          ]]} |->
                                      TRUE
                                  ]
                                >>,
                              field53 |->
                                [field49 |-> { "1", "2", "3" },
                                  field50 |-> "default_OF_MODEL",
                                  field51 |-> <<"1", "2", "3">>]][
                              "field52"
                            ])
                          IN
                          CASE CHOOSE bound116 \in UNION DOMAIN ([
                              [
                                [
                                  [
                                    [
                                      terminalArg153 \in { {TRUE}, {FALSE} } |->
                                        { TRUE, FALSE }
                                    ] EXCEPT
                                      ![{ [
                                          [
                                            (CHOOSE bound117 \in (LET (*
                                              @type: ((((Bool) => MODEL)) => Bool);
                                            *)
                                            LocalOp119(parameter118(_)) == FALSE
                                            IN
                                            LET (*
                                              @type: ((Seq(Seq(Int)), MODEL) => Set(Set((Bool -> Int))));
                                            *)
                                            LocalOp122(parameter120, parameter121) ==
                                              {{[
                                                indexedArg123 \in {TRUE} |->
                                                  1
                                              ]}}
                                            IN
                                            [
                                              terminalArg124 \in {TRUE} |->
                                                {[
                                                  indexedArg125 \in {1} |->
                                                    TRUE
                                                ]}
                                            ])[
                                              (IF FALSE THEN FALSE ELSE FALSE)
                                            ]:
                                              (CASE FALSE -> "" [] OTHER -> "")
                                                \notin {
                                                  (""):
                                                    mapped126 \in
                                                      {[field54 |->
                                                          [field55 |->
                                                              <<
                                                                "value1_OF_MODEL"
                                                              >>],
                                                        field56 |->
                                                          [
                                                            indexedArg127 \in
                                                              {TRUE} |->
                                                              [field57 |-> TRUE]
                                                          ]]}
                                                }) EXCEPT
                                              ![CASE [field58 |->
                                                    [
                                                      terminalArg128 \in
                                                        {<<"1">>} |->
                                                        FALSE
                                                    ]][
                                                  "field58"
                                                ][
                                                  <<<<"1">>>>[1]
                                                ]
                                                  -> Cardinality((CHOOSE bound129 \in
                                                  {{<<
                                                    [
                                                      indexedArg130 \in {"1"} |->
                                                        {TRUE}
                                                    ]
                                                  >>}}:
                                                    FALSE))] =
                                                (CASE FALSE -> 1
                                                  [] FALSE -> 1
                                                  [] OTHER -> 1)
                                                  \div [field59 |-> 1][
                                                    "field59"
                                                  ]
                                                  <= (1 + 1) + (1 % 1)
                                          ] EXCEPT
                                            ![(Head((IF FALSE
                                            THEN <<
                                              [field60 |-> 1,
                                                field61 |->
                                                  <<
                                                    [
                                                      indexedArg131 \in {1} |->
                                                        1
                                                    ]
                                                  >>]
                                            >>
                                            ELSE <<
                                              [field60 |-> 1,
                                                field61 |->
                                                  <<
                                                    [
                                                      indexedArg132 \in {1} |->
                                                        1
                                                    ]
                                                  >>]
                                            >>)))[
                                              "field60"
                                            ]
                                              + (LET (*
                                                @type: (() => Seq((Seq(Int) -> <<Bool, Bool, MODEL>>)));
                                              *)
                                              LocalOp133 ==
                                                CASE 1 > 1
                                                    -> [field62 |->
                                                        <<
                                                          [
                                                            indexedArg134 \in
                                                              {TRUE} |->
                                                              "value1_OF_MODEL"
                                                          ]
                                                        >>,
                                                      field63 |->
                                                        "default_OF_MODEL",
                                                      field64 |->
                                                        <<
                                                          [
                                                            indexedArg135 \in
                                                              {<<1>>} |->
                                                              <<
                                                                TRUE, TRUE, "value1_OF_MODEL"
                                                              >>
                                                          ]
                                                        >>][
                                                      "field64"
                                                    ]
                                              IN
                                              [
                                                terminalArg136 \in
                                                  {<<<<TRUE>>>>} |->
                                                  [field65 |->
                                                      "default_OF_MODEL",
                                                    field66 |-> <<"">>,
                                                    field67 |->
                                                      <<
                                                        {1}, "default_OF_MODEL"
                                                      >>,
                                                    field68 |-> 1]
                                              ][
                                                <<bound104>>
                                              ][
                                                "field68"
                                              ])] =
                                              {
                                                filtered137 \in
                                                  {"default_OF_MODEL"}
                                                    \ {"default_OF_MODEL"}:
                                                  FALSE <=> "" = ""
                                              }
                                                \subseteq {
                                                  filtered138 \in
                                                    {(CHOOSE bound139 \in {"value1_OF_MODEL"}:
                                                      FALSE)}:
                                                    ~(<<
                                                      FALSE, "default_OF_MODEL"
                                                    >>[
                                                      1
                                                    ])
                                                }
                                        ][
                                          [
                                            [ arg140 \in {1} |-> arg140 ] EXCEPT
                                              ![(LET (*
                                                @type: (((Set(Bool) -> Str)) => (Int -> (Set(<<Bool, Seq(Str), <<Bool>>>>) -> Int)));
                                              *)
                                              LocalOp142(parameter141) ==
                                                [
                                                  terminalArg143 \in {1} |->
                                                    [
                                                      terminalArg144 \in
                                                        {{<<
                                                          TRUE, <<"1">>, <<
                                                            TRUE
                                                          >>
                                                        >>}} |->
                                                        1
                                                    ]
                                                ]
                                              IN
                                              [
                                                terminalArg145 \in {1} |->
                                                  [
                                                    terminalArg146 \in
                                                      {{<<
                                                        TRUE, <<"1">>, <<TRUE>>
                                                      >>}} |->
                                                      1
                                                  ]
                                              ])[
                                                4
                                              ][
                                                (CHOOSE bound147 \in {{<<
                                                  TRUE, <<"1">>, <<TRUE>>
                                                >>}}:
                                                  [field69 |-> "",
                                                    field70 |->
                                                      "default_OF_MODEL"]
                                                    /= [field69 |-> "",
                                                      field70 |->
                                                        "default_OF_MODEL"])
                                              ]] =
                                                Head((SubSeq([field71 |-> <<1>>][
                                                  "field71"
                                                ], (-1), 1)))
                                          ][
                                            ((IF <<FALSE>>[1]
                                            THEN Append(<<1>>, 1)
                                            ELSE CASE FALSE -> <<1>>
                                              [] OTHER -> <<1>>)[
                                              (1 % Len(<<"1">>))
                                            ]
                                              % -((CHOOSE bound148 \in {1}:
                                                FALSE)
                                                * <<1>>[1]))
                                          ]
                                        ],
                                        ((IF bound104[1]
                                          <=> (CASE FALSE
                                              -> [field74 |-> {{"1"}},
                                                field75 |-> "default_OF_MODEL",
                                                field76 |-> <<FALSE>>,
                                                field77 |-> "",
                                                field78 |-> "",
                                                field79 |-> <<{1}>>,
                                                field80 |->
                                                  [field72 |-> {"1"},
                                                    field73 |-> {"1"}]]
                                            [] OTHER
                                              -> [field74 |-> {{"1"}},
                                                field75 |-> "default_OF_MODEL",
                                                field76 |-> <<FALSE>>,
                                                field77 |-> "",
                                                field78 |-> "",
                                                field79 |-> <<{1}>>,
                                                field80 |->
                                                  [field72 |-> {"1"},
                                                    field73 |-> {"1"}]])[
                                            "field76"
                                          ][
                                            1
                                          ]
                                        THEN Len((CASE 1 > 1
                                            -> <<"value1_OF_MODEL">>
                                              \o <<"value1_OF_MODEL">>
                                          [] OTHER
                                            -> Head(<<<<"value1_OF_MODEL">>>>)))
                                          \div (CASE IsFiniteSet([
                                              terminalArg149 \in
                                                {[field81 |->
                                                    [
                                                      indexedArg150 \in {<<1>>} |->
                                                        "value1_OF_MODEL"
                                                    ]]} |->
                                                {1}
                                            ][
                                              [field81 |->
                                                  [
                                                    terminalArg151 \in {<<1>>} |->
                                                      "default_OF_MODEL"
                                                  ]]
                                            ])
                                              -> CHOOSE bound152 \in {1}
                                                \intersect {1}:
                                                bound152 >= 1
                                            [] FALSE -> 1
                                            [] OTHER -> 1)
                                        ELSE 1)
                                          > 1),
                                        FALSE,
                                        FALSE,
                                        FALSE,
                                        FALSE,
                                        FALSE }] =
                                        { TRUE, FALSE }
                                  ] EXCEPT
                                    ![{ TRUE, FALSE }] = { TRUE, FALSE }
                                ] EXCEPT
                                  ![{ TRUE, FALSE }] = { TRUE, FALSE }
                              ] EXCEPT
                                ![{ TRUE, FALSE }] = { TRUE, FALSE }
                            ]):
                              FALSE
                              -> [
                                terminalArg154 \in
                                  { [field46 |-> {"1"},
                                      field47 |->
                                        [
                                          indexedArg155 \in {[field48 |-> "1"]} |->
                                            {"1"}
                                        ]],
                                    [field46 |-> {"2"},
                                      field47 |->
                                        [
                                          indexedArg156 \in {[field48 |-> "2"]} |->
                                            {"2"}
                                        ]],
                                    [field46 |-> {"3"},
                                      field47 |->
                                        [
                                          indexedArg157 \in {[field48 |-> "3"]} |->
                                            {"3"}
                                        ]] } |->
                                  FALSE
                              ]
                            [] OTHER
                              -> [
                                terminalArg158 \in
                                  { [field46 |-> {"1"},
                                      field47 |->
                                        [
                                          indexedArg159 \in {[field48 |-> "1"]} |->
                                            {"1"}
                                        ]],
                                    [field46 |-> {"2"},
                                      field47 |->
                                        [
                                          indexedArg160 \in {[field48 |-> "2"]} |->
                                            {"2"}
                                        ]],
                                    [field46 |-> {"3"},
                                      field47 |->
                                        [
                                          indexedArg161 \in {[field48 |-> "3"]} |->
                                            {"3"}
                                        ]] } |->
                                  FALSE
                              ])[
                            [field46 |-> { "1", "2", "3" },
                              field47 |->
                                [
                                  terminalArg162 \in
                                    { [field48 |-> "1"],
                                      [field48 |-> "2"],
                                      [field48 |-> "3"] } |->
                                    { "1", "2" }
                                ]]
                          ]
                            -> FALSE
                          [] OTHER -> FALSE
                        THEN <<
                          <<
                            FALSE, "default_OF_MODEL", "", <<
                              "default_OF_MODEL"
                            >>
                          >>, <<1, <<FALSE>>, FALSE, "">>, FALSE, ""
                        >>
                        ELSE <<
                          <<
                            FALSE, "default_OF_MODEL", "", <<
                              "default_OF_MODEL"
                            >>
                          >>, <<1, <<FALSE>>, FALSE, "">>, FALSE, ""
                        >>)[
                          3
                        ]
                          -> <<1>>
                        [] OTHER -> <<1>>)[
                        1
                      ]
                        - 1),
                      1 }
              }:
                bound107
              THEN { 1, 2, 3 }
              ELSE { 1, 2, 3 }),
              { 1, 2, 3 },
              { 1, 2, 3 },
              { 1, 2, 3 } }
          IN
          LET (*
            @type: ((MODEL) => <<MODEL, Bool>>);
          *)
          LocalOp164(parameter163) == <<parameter163, FALSE>>
          IN
          1)
            < 1))
        THEN 1
        ELSE 1)
          <= 1
      IN
      FALSE)
    /\ var1
      = <<
        [
          terminalArg165 \in
            { [ indexedArg166 \in {TRUE} |-> "1" ],
              [ indexedArg167 \in {FALSE} |-> "2" ],
              [ indexedArg168 \in {TRUE} |-> "3" ] } |->
            FALSE
        ]
      >>
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in UNION ({ <<{ TRUE, FALSE }>>[1],
            (Head((Append((CASE Head((Tail((Append(((CASE var0
                  -> CASE (CASE var0
                        -> (LET (*
                          @type: (() => Bool);
                        *)
                        LocalOp169 == Head(<<"">>) = <<"">>[1]
                        IN
                        LET (*
                          @type: ((Set(Bool), ({ field82: Int } -> (Str -> Str)), MODEL) => Set(<<<<MODEL, MODEL>>, Int, { field83: Str, field84: Str, field85: Str }>>));
                        *)
                        LocalOp173(parameter170, parameter171, parameter172) ==
                          LET (*
                            @type: (() => Set(<<{ field86: Bool }>>));
                          *)
                          LocalOp174 ==
                            {(Head((CASE (CASE (IF CHOOSE bound175 \in parameter170:
                                  (CASE var0 -> 1 [] FALSE -> 1)
                                    - (IF bound175 THEN 1 ELSE 1)
                                    >= (IF [field89 |->
                                        <<
                                          [field90 |-> "default_OF_MODEL",
                                            field91 |-> ""], [
                                            terminalArg176 \in { "1", "2", "3" } |->
                                              ""
                                          ], "", ""
                                        >>,
                                      field92 |-> parameter170]
                                      = [field89 |->
                                          <<
                                            [field90 |-> parameter172,
                                              field91 |-> ""], [
                                              terminalArg177 \in
                                                { "1", "2", "3" } |->
                                                ""
                                            ], "", ""
                                          >>,
                                        field92 |-> { TRUE, FALSE }]
                                    THEN CHOOSE bound178 \in { 1, 2, 3 }: var0
                                    ELSE 1 * 1)
                                THEN (CHOOSE bound179 \in CHOOSE bound180 \in [
                                  terminalArg181 \in
                                    { [field97 |-> {"value1_OF_MODEL"},
                                        field98 |-> "value1_OF_MODEL",
                                        field99 |->
                                          <<
                                            1, [
                                              indexedArg182 \in
                                                {"value1_OF_MODEL"} |->
                                                "value1_OF_MODEL"
                                            ], <<1, "value1_OF_MODEL", 1>>, 1
                                          >>],
                                      [field97 |-> {"value2_OF_MODEL"},
                                        field98 |-> "value2_OF_MODEL",
                                        field99 |->
                                          <<
                                            2, [
                                              indexedArg183 \in
                                                {"value2_OF_MODEL"} |->
                                                "value2_OF_MODEL"
                                            ], <<2, "value2_OF_MODEL", 2>>, 2
                                          >>],
                                      [field97 |-> {"value3_OF_MODEL"},
                                        field98 |-> "value3_OF_MODEL",
                                        field99 |->
                                          <<
                                            3, [
                                              indexedArg184 \in
                                                {"value3_OF_MODEL"} |->
                                                "value3_OF_MODEL"
                                            ], <<3, "value3_OF_MODEL", 3>>, 3
                                          >>] } |->
                                    { {[field93 |-> TRUE,
                                        field94 |-> <<<<TRUE>>, 1>>,
                                        field95 |->
                                          <<
                                            [field87 |-> "value1_OF_MODEL",
                                              field88 |-> 1]
                                          >>,
                                        field96 |-> {"1"}]},
                                      {[field93 |-> FALSE,
                                        field94 |-> <<<<FALSE>>, 2>>,
                                        field95 |->
                                          <<
                                            [field87 |-> "value2_OF_MODEL",
                                              field88 |-> 2]
                                          >>,
                                        field96 |-> {"2"}]},
                                      {[field93 |-> TRUE,
                                        field94 |-> <<<<TRUE>>, 3>>,
                                        field95 |->
                                          <<
                                            [field87 |-> "value3_OF_MODEL",
                                              field88 |-> 3]
                                          >>,
                                        field96 |-> {"3"}]} }
                                ][
                                  [field97 |->
                                      { "value1_OF_MODEL", "value2_OF_MODEL" },
                                    field98 |-> "default_OF_MODEL",
                                    field99 |->
                                      <<
                                        1, [
                                          terminalArg185 \in
                                            { "value1_OF_MODEL",
                                              "value2_OF_MODEL" } |->
                                            parameter172
                                        ], <<1, "default_OF_MODEL", 1>>, 1
                                      >>]
                                ]:
                                  var0:
                                  1 * 1
                                    <= [
                                      terminalArg186 \in
                                        { [
                                            indexedArg187 \in
                                              {[
                                                indexedArg188 \in
                                                  {[
                                                    indexedArg189 \in {"1"} |->
                                                      TRUE
                                                  ]} |->
                                                  <<"1">>
                                              ]} |->
                                              "value1_OF_MODEL"
                                          ],
                                          [
                                            indexedArg190 \in
                                              {[
                                                indexedArg191 \in
                                                  {[
                                                    indexedArg192 \in {"2"} |->
                                                      FALSE
                                                  ]} |->
                                                  <<"2">>
                                              ]} |->
                                              "value2_OF_MODEL"
                                          ],
                                          [
                                            indexedArg193 \in
                                              {[
                                                indexedArg194 \in
                                                  {[
                                                    indexedArg195 \in {"3"} |->
                                                      TRUE
                                                  ]} |->
                                                  <<"3">>
                                              ]} |->
                                              "value3_OF_MODEL"
                                          ] } |->
                                        1
                                    ][
                                      [
                                        terminalArg196 \in
                                          { [
                                              indexedArg197 \in
                                                {[
                                                  indexedArg198 \in {"1"} |->
                                                    TRUE
                                                ]} |->
                                                <<"1">>
                                            ],
                                            [
                                              indexedArg199 \in
                                                {[
                                                  indexedArg200 \in {"2"} |->
                                                    FALSE
                                                ]} |->
                                                <<"2">>
                                            ],
                                            [
                                              indexedArg201 \in
                                                {[
                                                  indexedArg202 \in {"3"} |->
                                                    TRUE
                                                ]} |->
                                                <<"3">>
                                            ] } |->
                                          parameter172
                                      ]
                                    ])[
                                  "field95"
                                ]
                                ELSE <<
                                  (Head((Append(<<
                                    <<
                                      [field87 |-> "value1_OF_MODEL",
                                        field88 |-> 1]
                                    >>, <<
                                      [field87 |-> "value2_OF_MODEL",
                                        field88 |-> 2]
                                    >>, <<
                                      [field87 |-> "value3_OF_MODEL",
                                        field88 |-> 3]
                                    >>
                                  >>[
                                    1
                                  ], (CASE FALSE
                                      -> [field87 |-> "default_OF_MODEL",
                                        field88 |-> 1]
                                    [] var0
                                      -> [field87 |-> parameter172,
                                        field88 |-> 1]))))), [field87 |->
                                      parameter172,
                                    field88 |->
                                      Len([ <<"1", "2", "3">> EXCEPT ![1] = "" ])],
                                  (CASE (CHOOSE bound203 \in { 1, 2, 3 }: FALSE)
                                      > Head(<<1, 2, 3>>)
                                      -> [
                                        [
                                          [field87 |-> "default_OF_MODEL",
                                            field88 |-> 1] EXCEPT
                                            !["field87"] = parameter172
                                        ] EXCEPT
                                          !["field87"] = "model204_OF_MODEL"
                                      ]
                                    [] OTHER
                                      -> <<
                                        [field100 |->
                                            [field87 |-> "value1_OF_MODEL",
                                              field88 |-> 1]], [field100 |->
                                            [field87 |-> "value2_OF_MODEL",
                                              field88 |-> 2]], [field100 |->
                                            [field87 |-> "value3_OF_MODEL",
                                              field88 |-> 3]]
                                      >>[
                                        1
                                      ][
                                        "field100"
                                      ]), (CHOOSE bound205 \in { [
                                      terminalArg206 \in {TRUE} |->
                                        [field87 |-> "default_OF_MODEL",
                                          field88 |-> 1]
                                    ][
                                      var0
                                    ],
                                    (Head(<<
                                      [field87 |-> "value1_OF_MODEL",
                                        field88 |-> 1]
                                    >>)),
                                    (IF FALSE
                                    THEN [field87 |-> parameter172,
                                      field88 |-> 1]
                                    ELSE [field87 |-> "default_OF_MODEL",
                                      field88 |-> 1]),
                                    [
                                      [field87 |-> parameter172, field88 |-> 1] EXCEPT
                                        !["field87"] = "default_OF_MODEL"
                                    ],
                                    (CASE var0
                                        -> [field87 |-> parameter172,
                                          field88 |-> 1]
                                      [] FALSE
                                        -> [field87 |-> "default_OF_MODEL",
                                          field88 |-> 1]
                                      [] var0
                                        -> [field87 |-> parameter172,
                                          field88 |-> 1]
                                      [] OTHER
                                        -> [field87 |-> "default_OF_MODEL",
                                          field88 |-> 1]) }:
                                    var0)
                                >>)
                                  \o (LET (*
                                    @type: (() => Bool);
                                  *)
                                  LocalOp207 == TRUE
                                  IN
                                  <<>>[((-1) ^ 21324 - ((1 % 1) - 1))])
                                  \in {[
                                    (Append((Head(<<
                                      [field101 |->
                                          <<
                                            [field87 |-> "value1_OF_MODEL",
                                              field88 |-> 1]
                                          >>], [field101 |->
                                          <<
                                            [field87 |-> "value2_OF_MODEL",
                                              field88 |-> 2]
                                          >>], [field101 |->
                                          <<
                                            [field87 |-> "value3_OF_MODEL",
                                              field88 |-> 3]
                                          >>]
                                    >>))[
                                      "field101"
                                    ], (Head(<<
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1]
                                      >>, <<
                                        [field87 |-> "value2_OF_MODEL",
                                          field88 |-> 2]
                                      >>, <<
                                        [field87 |-> "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>
                                    >>[
                                      1
                                    ])))) EXCEPT
                                      ![CASE 1 <= 1 -> (1 + 1) - (1 + 1)] =
                                        [field87 |-> parameter172,
                                          field88 |-> 1]
                                  ]}
                                    \union ((IF var0
                                    THEN IF LocalOp169
                                    THEN { [
                                        <<
                                          [field87 |-> "value1_OF_MODEL",
                                            field88 |-> 1], [field87 |->
                                              "value2_OF_MODEL",
                                            field88 |-> 2], [field87 |->
                                              "value3_OF_MODEL",
                                            field88 |-> 3]
                                        >> EXCEPT
                                          ![1] =
                                            [field87 |-> "default_OF_MODEL",
                                              field88 |-> 1]
                                      ],
                                      <<
                                        [field87 |-> parameter172,
                                          field88 |-> 1], [field87 |->
                                            "default_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            parameter172,
                                          field88 |-> 1]
                                      >>,
                                      (<<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>
                                        \o <<
                                          [field87 |-> "value1_OF_MODEL",
                                            field88 |-> 1], [field87 |->
                                              "value2_OF_MODEL",
                                            field88 |-> 2], [field87 |->
                                              "value3_OF_MODEL",
                                            field88 |-> 3]
                                        >>),
                                      <<
                                        <<
                                          [field87 |-> "value1_OF_MODEL",
                                            field88 |-> 1]
                                        >>, <<
                                          [field87 |-> "value2_OF_MODEL",
                                            field88 |-> 2]
                                        >>, <<
                                          [field87 |-> "value3_OF_MODEL",
                                            field88 |-> 3]
                                        >>
                                      >>[
                                        1
                                      ],
                                      (Tail(<<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>)),
                                      <<>> }
                                    ELSE IF FALSE => var0
                                    THEN { <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >> }
                                    ELSE { <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >>,
                                      <<
                                        [field87 |-> "value1_OF_MODEL",
                                          field88 |-> 1], [field87 |->
                                            "value2_OF_MODEL",
                                          field88 |-> 2], [field87 |->
                                            "value3_OF_MODEL",
                                          field88 |-> 3]
                                      >> }
                                    ELSE (CASE var0
                                        -> <<
                                          [
                                            terminalArg208 \in
                                              { <<"value1_OF_MODEL", 1, TRUE>>,
                                                <<"value2_OF_MODEL", 2, FALSE>>,
                                                <<"value3_OF_MODEL", 3, TRUE>> } |->
                                              <<FALSE>>
                                          ], [field102 |->
                                              { <<
                                                  [field87 |-> "value1_OF_MODEL",
                                                    field88 |-> 1]
                                                >>,
                                                <<
                                                  [field87 |-> "value2_OF_MODEL",
                                                    field88 |-> 2]
                                                >>,
                                                <<
                                                  [field87 |-> "value3_OF_MODEL",
                                                    field88 |-> 3]
                                                >> }], 1, 1
                                        >>[
                                          2
                                        ]
                                      [] OTHER
                                        -> [field102 |->
                                            { <<
                                                [field87 |-> "value1_OF_MODEL",
                                                  field88 |-> 1]
                                              >>,
                                              <<
                                                [field87 |-> "value2_OF_MODEL",
                                                  field88 |-> 2]
                                              >>,
                                              <<
                                                [field87 |-> "value3_OF_MODEL",
                                                  field88 |-> 3]
                                              >> }])[
                                      "field102"
                                    ])
                                      \ { <<
                                          [field87 |-> "value1_OF_MODEL",
                                            field88 |-> 1]
                                        >>,
                                        <<
                                          [field87 |-> "value2_OF_MODEL",
                                            field88 |-> 2]
                                        >>,
                                        <<
                                          [field87 |-> "value3_OF_MODEL",
                                            field88 |-> 3]
                                        >> })
                                  -> var0
                                [] OTHER -> FALSE)
                                <=> var0
                                -> <<
                                  <<[field86 |-> TRUE]>>, <<
                                    [field86 |-> FALSE]
                                  >>
                                >>
                              [] FALSE
                                -> <<
                                  <<[field86 |-> TRUE]>>, <<
                                    [field86 |-> FALSE]
                                  >>
                                >>
                              [] OTHER
                                -> <<
                                  <<[field86 |-> TRUE]>>, <<
                                    [field86 |-> FALSE]
                                  >>
                                >>)))}
                          IN
                          { <<
                              <<"value1_OF_MODEL", "value1_OF_MODEL">>, 1, [field83 |->
                                  "1",
                                field84 |-> "1",
                                field85 |-> "1"]
                            >>,
                            <<
                              <<"value2_OF_MODEL", "value2_OF_MODEL">>, 2, [field83 |->
                                  "2",
                                field84 |-> "2",
                                field85 |-> "2"]
                            >>,
                            <<
                              <<"value3_OF_MODEL", "value3_OF_MODEL">>, 3, [field83 |->
                                  "3",
                                field84 |-> "3",
                                field85 |-> "3"]
                            >> }
                        IN
                        [
                          terminalArg209 \in { 1, 2, 3 } |->
                            [
                              terminalArg210 \in
                                { [
                                    indexedArg211 \in {"1"} |->
                                      [
                                        indexedArg212 \in {TRUE} |->
                                          "value1_OF_MODEL"
                                      ]
                                  ],
                                  [
                                    indexedArg213 \in {"2"} |->
                                      [
                                        indexedArg214 \in {FALSE} |->
                                          "value2_OF_MODEL"
                                      ]
                                  ],
                                  [
                                    indexedArg215 \in {"3"} |->
                                      [
                                        indexedArg216 \in {TRUE} |->
                                          "value3_OF_MODEL"
                                      ]
                                  ] } |->
                                [
                                  terminalArg217 \in
                                    { <<
                                        [
                                          indexedArg218 \in {"1"} |->
                                            <<"1", TRUE>>
                                        ], "value1_OF_MODEL"
                                      >>,
                                      <<
                                        [
                                          indexedArg219 \in {"2"} |->
                                            <<"2", FALSE>>
                                        ], "value2_OF_MODEL"
                                      >> } |->
                                    <<
                                      1, [
                                        terminalArg220 \in {{"value1_OF_MODEL"}} |->
                                          <<"1">>
                                      ], 1
                                    >>
                                ]
                            ]
                        ])[
                          1
                        ]
                      [] var0
                        -> [
                          terminalArg221 \in
                            { [
                                indexedArg222 \in {"1"} |->
                                  [
                                    indexedArg223 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ],
                              [
                                indexedArg224 \in {"2"} |->
                                  [
                                    indexedArg225 \in {FALSE} |->
                                      "value2_OF_MODEL"
                                  ]
                              ],
                              [
                                indexedArg226 \in {"3"} |->
                                  [
                                    indexedArg227 \in {TRUE} |->
                                      "value3_OF_MODEL"
                                  ]
                              ] } |->
                            [
                              terminalArg228 \in
                                { <<
                                    [
                                      indexedArg229 \in {"1"} |->
                                        <<"1", TRUE>>
                                    ], "value1_OF_MODEL"
                                  >>,
                                  <<
                                    [
                                      indexedArg230 \in {"2"} |->
                                        <<"2", FALSE>>
                                    ], "value2_OF_MODEL"
                                  >>,
                                  <<
                                    [
                                      indexedArg231 \in {"3"} |->
                                        <<"3", TRUE>>
                                    ], "value3_OF_MODEL"
                                  >> } |->
                                <<
                                  1, [
                                    terminalArg232 \in
                                      { {"value1_OF_MODEL"}, {"value2_OF_MODEL"}
                                      } |->
                                      <<"1">>
                                  ], 1
                                >>
                            ]
                        ]
                      [] OTHER
                        -> [
                          terminalArg233 \in
                            { [
                                indexedArg234 \in {"1"} |->
                                  [
                                    indexedArg235 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ],
                              [
                                indexedArg236 \in {"2"} |->
                                  [
                                    indexedArg237 \in {FALSE} |->
                                      "value2_OF_MODEL"
                                  ]
                              ],
                              [
                                indexedArg238 \in {"3"} |->
                                  [
                                    indexedArg239 \in {TRUE} |->
                                      "value3_OF_MODEL"
                                  ]
                              ] } |->
                            [
                              terminalArg240 \in
                                { <<
                                    [
                                      indexedArg241 \in {"1"} |->
                                        <<"1", TRUE>>
                                    ], "value1_OF_MODEL"
                                  >>,
                                  <<
                                    [
                                      indexedArg242 \in {"2"} |->
                                        <<"2", FALSE>>
                                    ], "value2_OF_MODEL"
                                  >>,
                                  <<
                                    [
                                      indexedArg243 \in {"3"} |->
                                        <<"3", TRUE>>
                                    ], "value3_OF_MODEL"
                                  >> } |->
                                <<
                                  1, [
                                    terminalArg244 \in
                                      { {"value1_OF_MODEL"}, {"value2_OF_MODEL"}
                                      } |->
                                      <<"1">>
                                  ], 1
                                >>
                            ]
                        ])[
                      [
                        terminalArg245 \in { "1", "2", "3" } |->
                          [
                            terminalArg246 \in { TRUE, FALSE } |->
                              "default_OF_MODEL"
                          ]
                      ]
                    ][
                      <<
                        [
                          terminalArg247 \in { "1", "2", "3" } |->
                            <<"", FALSE>>
                        ], "default_OF_MODEL"
                      >>
                    ][
                      1
                    ]
                      < 1
                      -> <<TRUE, FALSE>>
                    [] var0 -> <<TRUE, FALSE>>
                [] FALSE -> <<TRUE, FALSE>>
                [] var0 -> <<TRUE, FALSE>>
                [] FALSE -> <<TRUE, FALSE>>
                [] var0 -> <<TRUE, FALSE>>
                [] FALSE -> <<TRUE, FALSE>>
                [] var0 -> <<TRUE, FALSE>>
                [] FALSE -> <<TRUE, FALSE>>)
                \o <<TRUE, FALSE>>), var0)))))
                -> <<{TRUE}, {FALSE}>>
              [] FALSE -> <<{TRUE}, {FALSE}>>
              [] var0 -> <<{TRUE}, {FALSE}>>
              [] OTHER -> <<{TRUE}, {FALSE}>>), { TRUE, FALSE })))),
            { TRUE, FALSE } })
        /\ var1'
          = <<
            [
              terminalArg248 \in
                { [ indexedArg249 \in {TRUE} |-> "1" ],
                  [ indexedArg250 \in {FALSE} |-> "2" ],
                  [ indexedArg251 \in {TRUE} |-> "3" ] } |->
                FALSE
            ]
          >>
        /\ step' = step + 1
        /\ var0))
    \/ UNCHANGED (<<var0, var1, step>>)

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
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  <>(LET (*
    @type: ((Seq(<<Seq(Bool)>>), Set(Str)) => Bool);
  *)
  LocalOp254(parameter252, parameter253) ==
    Head(<<
      (LET (*
        @type: ((((<<<<Int, Bool>>, Bool, (Str -> Str)>>, (Bool -> Int), Seq(<<Bool>>), Int, Str) => Int), MODEL) => Int);
      *)
      LocalOp257(parameter255(_, _, _, _, _), parameter256) ==
        parameter255((IF "model258_OF_MODEL" /= parameter256
        THEN [
          (CHOOSE bound259 \in { (IF var0
              \/ (step
                \div (step
                  * (-((step
                    ^ Head((CASE (LET (*
                        @type: ((<<(Bool -> <<Str, Bool>>)>>) => <<Int, { field105: Str }>>);
                      *)
                      LocalOp261(parameter260) ==
                        [field107 |-> [field106 |-> <<step, [field105 |-> ""]>>]][
                          "field107"
                        ][
                          "field106"
                        ]
                      IN
                      LET (*
                        @type: ((Set(Int)) => Seq(Str));
                      *)
                      LocalOp263(parameter262) ==
                        (<<<<"1">>, <<"2">>, <<"3">>>>
                          \o <<<<"1">>, <<"2">>, <<"3">>>>)[
                          (Len(<<"value1_OF_MODEL", "value2_OF_MODEL">>))
                        ]
                      IN
                      LET (*
                        @type: ((Set(Int), Bool) => Seq((Bool -> Int)));
                      *)
                      LocalOp266(parameter264, parameter265) ==
                        <<
                          [ indexedArg267 \in {TRUE} |-> 1 ], [
                            indexedArg268 \in {FALSE} |->
                              2
                          ], [ indexedArg269 \in {TRUE} |-> 3 ]
                        >>
                          \o <<
                            <<[ indexedArg270 \in {TRUE} |-> 1 ]>>, <<
                              [ indexedArg271 \in {FALSE} |-> 2 ]
                            >>, <<[ indexedArg272 \in {TRUE} |-> 3 ]>>
                          >>[
                            1
                          ]
                      IN
                      LocalOp263(Nat))[
                        step
                      ]
                        /= (LET (*@type: (() => Bool); *) LocalOp273 == var0 IN
                        (CASE FALSE
                            -> [
                              terminalArg274 \in { TRUE, FALSE } |->
                                <<
                                  "", <<[field108 |-> ""], <<"">>>>, var0, "", [field109 |->
                                      "default_OF_MODEL",
                                    field110 |-> FALSE,
                                    field111 |-> 1,
                                    field112 |-> <<"">>,
                                    field113 |->
                                      [
                                        terminalArg275 \in { 1, 2, 3 } |->
                                          parameter256
                                      ],
                                    field114 |-> [field115 |-> step]]
                                >>
                            ]
                          [] var0
                            -> [
                              terminalArg276 \in { TRUE, FALSE } |->
                                <<
                                  "", <<[field108 |-> ""], <<"">>>>, FALSE, "", [field109 |->
                                      "default_OF_MODEL",
                                    field110 |-> var0,
                                    field111 |-> 1,
                                    field112 |-> <<"">>,
                                    field113 |->
                                      [
                                        terminalArg277 \in { 1, 2, 3 } |->
                                          parameter256
                                      ],
                                    field114 |-> [field115 |-> step]]
                                >>
                            ]
                          [] OTHER
                            -> [
                              terminalArg278 \in { TRUE, FALSE } |->
                                <<
                                  "", <<[field108 |-> ""], <<"">>>>, FALSE, "", [field109 |->
                                      "default_OF_MODEL",
                                    field110 |-> var0,
                                    field111 |-> 1,
                                    field112 |-> <<"">>,
                                    field113 |->
                                      [
                                        terminalArg279 \in { 1, 2, 3 } |->
                                          parameter256
                                      ],
                                    field114 |-> [field115 |-> step]]
                                >>
                            ])[
                          (1 <= step)
                        ][
                          4
                        ])
                        <=> ({
                          filtered280 \in
                            {
                              (<<
                                [field116 |-> "value1_OF_MODEL"], [field116 |->
                                    "value2_OF_MODEL"]
                              >>):
                                mapped281 \in {FALSE}
                            }:
                            CASE CHOOSE bound282 \in { TRUE, FALSE }: FALSE
                                -> { TRUE, FALSE } \subseteq { TRUE, FALSE }
                              [] OTHER -> "" /= ""
                        }
                          \subseteq [field117 |-> 1,
                            field118 |->
                              [
                                terminalArg283 \in { 1, 2, 3 } |->
                                  [
                                    terminalArg284 \in
                                      { [ indexedArg285 \in {"1"} |-> <<TRUE>> ],
                                        [
                                          indexedArg286 \in {"2"} |->
                                            <<FALSE>>
                                        ],
                                        [ indexedArg287 \in {"3"} |-> <<TRUE>> ]
                                      } |->
                                      {<<[field116 |-> "value1_OF_MODEL"]>>}
                                  ]
                              ]][
                            "field118"
                          ][
                            (-step)
                          ][
                            ((LET (*
                              @type: ((Int) => MODEL);
                            *)
                            LocalOp289(parameter288) == "default_OF_MODEL"
                            IN
                            Head((LET (*
                              @type: ((((Bool) => Set((MODEL -> Str)))) => Seq((Str -> <<Bool>>)));
                            *)
                            LocalOp291(parameter290(_)) ==
                              <<
                                [ indexedArg292 \in {"1"} |-> <<TRUE>> ], [
                                  indexedArg293 \in {"2"} |->
                                    <<FALSE>>
                                ], [ indexedArg294 \in {"3"} |-> <<TRUE>> ]
                              >>
                            IN
                            LET (*
                              @type: (() => Seq((Str -> <<Bool>>)));
                            *)
                            LocalOp295 ==
                              <<
                                [ indexedArg296 \in {"1"} |-> <<TRUE>> ], [
                                  indexedArg297 \in {"2"} |->
                                    <<FALSE>>
                                ], [ indexedArg298 \in {"3"} |-> <<TRUE>> ]
                              >>
                            IN
                            LET (*
                              @type: (() => Seq((Str -> <<Bool>>)));
                            *)
                            LocalOp299 ==
                              <<
                                [ indexedArg300 \in {"1"} |-> <<TRUE>> ], [
                                  indexedArg301 \in {"2"} |->
                                    <<FALSE>>
                                ], [ indexedArg302 \in {"3"} |-> <<TRUE>> ]
                              >>
                            IN
                            LET (*@type: (() => Str); *) LocalOp303 == "" IN
                            <<
                              [ indexedArg304 \in {"1"} |-> <<TRUE>> ], [
                                indexedArg305 \in {"2"} |->
                                  <<FALSE>>
                              ], [ indexedArg306 \in {"3"} |-> <<TRUE>> ]
                            >>))))
                          ]
                          => var0)
                        -> (IF TRUE
                        THEN (LET (*
                          @type: (() => Seq(Seq(<<Bool>>)));
                        *)
                        LocalOp307 ==
                          [
                            [
                              <<<<<<TRUE>>>>, <<<<FALSE>>>>>> EXCEPT
                                ![1] = <<<<TRUE>>, <<FALSE>>>>
                            ] EXCEPT
                              ![step] =
                                [
                                  terminalArg308 \in { TRUE, FALSE } |->
                                    <<<<TRUE>>, <<FALSE>>>>
                                ][
                                  FALSE
                                ]
                          ]
                        IN
                        CASE var0
                            -> LET (*
                              @type: (() => Bool);
                            *)
                            LocalOp309 == var0
                            IN
                            LET (*@type: (() => Bool); *) LocalOp310 == FALSE IN
                            LET (*
                              @type: (() => (Set({ field120: Seq(Bool) }) -> { field119: { field104: Seq(Int) } }));
                            *)
                            LocalOp311 ==
                              [
                                terminalArg312 \in
                                  { {[field120 |-> <<TRUE>>]},
                                    {[field120 |-> <<FALSE>>]} } |->
                                  [field119 |-> [field104 |-> <<1, 2, 3>>]]
                              ]
                            IN
                            [
                              terminalArg313 \in
                                { {[field120 |-> <<TRUE>>]},
                                  {[field120 |-> <<FALSE>>]} } |->
                                [field119 |-> [field104 |-> <<1, 2, 3>>]]
                            ]
                          [] var0
                            -> Head(<<
                              [
                                indexedArg314 \in {{[field120 |-> <<TRUE>>]}} |->
                                  [field119 |-> [field104 |-> <<1>>]]
                              ], [
                                indexedArg315 \in {{[field120 |-> <<FALSE>>]}} |->
                                  [field119 |-> [field104 |-> <<2>>]]
                              ], [
                                indexedArg316 \in {{[field120 |-> <<TRUE>>]}} |->
                                  [field119 |-> [field104 |-> <<3>>]]
                              ]
                            >>))[
                          {
                            filtered317 \in
                              {
                                ([
                                  terminalArg319 \in
                                    { <<"value1_OF_MODEL">>,
                                      <<"value2_OF_MODEL">> } |->
                                    [field120 |-> <<TRUE, FALSE>>]
                                ][
                                  <<"value1_OF_MODEL", "value2_OF_MODEL">>
                                ]):
                                  mapped318 \in {}
                              }:
                              var0
                          }
                        ]
                        ELSE [field119 |-> [field104 |-> <<1, 2, 3>>]])[
                          "field119"
                        ]
                      [] parameter255((CASE var0 /= var0 => 1 - step >= step
                          -> (Head([field121 |-> <<1, 2, 3>>,
                            field122 |->
                              <<
                                [
                                  indexedArg320 \in {TRUE} |->
                                    <<
                                      <<1, TRUE>>, TRUE, [
                                        indexedArg321 \in {"1"} |->
                                          "1"
                                      ]
                                    >>
                                ], [
                                  indexedArg322 \in {FALSE} |->
                                    <<
                                      <<2, FALSE>>, FALSE, [
                                        indexedArg323 \in {"2"} |->
                                          "2"
                                      ]
                                    >>
                                ], [
                                  indexedArg324 \in {TRUE} |->
                                    <<
                                      <<3, TRUE>>, TRUE, [
                                        indexedArg325 \in {"3"} |->
                                          "3"
                                      ]
                                    >>
                                ]
                              >>][
                            "field122"
                          ]))[
                            ((CHOOSE bound326 \in parameter253: FALSE)
                              \in { "", "", "" })
                          ]
                        [] step
                          < (1 + step)
                            ^ (CASE var0 -> 1 [] FALSE -> step [] OTHER -> 1)
                          -> [
                            terminalArg327 \in
                              { <<[field123 |-> [field124 |-> TRUE]]>>,
                                <<[field123 |-> [field124 |-> FALSE]]>> } |->
                              <<
                                <<step, var0>>, FALSE, [
                                  terminalArg328 \in { "1", "2", "3" } |->
                                    ""
                                ]
                              >>
                          ][
                            (Append(<<[field123 |-> [field124 |-> var0]]>>, <<
                              [field123 |-> [field124 |-> TRUE]], [field123 |->
                                  [field124 |-> FALSE]]
                            >>[
                              1
                            ]))
                          ]
                        [] var0
                          -> (<<
                            <<
                              <<
                                <<1, TRUE>>, TRUE, [
                                  indexedArg329 \in {"1"} |->
                                    "1"
                                ]
                              >>, <<1>>
                            >>, <<
                              <<
                                <<2, FALSE>>, FALSE, [
                                  indexedArg330 \in {"2"} |->
                                    "2"
                                ]
                              >>, <<2>>
                            >>, <<
                              <<
                                <<3, TRUE>>, TRUE, [
                                  indexedArg331 \in {"3"} |->
                                    "3"
                                ]
                              >>, <<3>>
                            >>
                          >>
                            \o <<
                              <<
                                <<
                                  <<1, TRUE>>, TRUE, [
                                    indexedArg332 \in {"1"} |->
                                      "1"
                                  ]
                                >>, <<1>>
                              >>, <<
                                <<
                                  <<2, FALSE>>, FALSE, [
                                    indexedArg333 \in {"2"} |->
                                      "2"
                                  ]
                                >>, <<2>>
                              >>, <<
                                <<
                                  <<3, TRUE>>, TRUE, [
                                    indexedArg334 \in {"3"} |->
                                      "3"
                                  ]
                                >>, <<3>>
                              >>
                            >>)[
                            (-step)
                          ][
                            1
                          ]
                        [] OTHER
                          -> <<
                            (IF 1 < step
                            THEN [
                              terminalArg335 \in { 1, 2, 3 } |->
                                <<1, FALSE>>
                            ][
                              step
                            ]
                            ELSE <<<<1, TRUE>>, <<2, FALSE>>, <<3, TRUE>>>>[1]),
                            (Head(<<TRUE, FALSE>>)), [
                              terminalArg336 \in { "1", "2", "3" } |->
                                ""
                            ]
                          >>), [ terminalArg337 \in { TRUE, FALSE } |-> step ], <<
                        <<TRUE>>, <<FALSE>>
                      >>, 1, "")
                        >= step
                        -> [field104 |-> <<1, 2, 3>>]
                      [] var0 -> [field104 |-> <<1, 2, 3>>])[
                      "field104"
                    ]))
                    ^ 1)))
                >= step
                <=> FALSE)
            THEN [field103 |->
                <<
                  <<<<1, TRUE>>, TRUE, [ indexedArg338 \in {"1"} |-> "1" ]>>, <<
                    <<2, FALSE>>, FALSE, [ indexedArg339 \in {"2"} |-> "2" ]
                  >>, <<<<3, TRUE>>, TRUE, [ indexedArg340 \in {"3"} |-> "3" ]>>
                >>]
            ELSE [field103 |->
                <<
                  <<<<1, TRUE>>, TRUE, [ indexedArg341 \in {"1"} |-> "1" ]>>, <<
                    <<2, FALSE>>, FALSE, [ indexedArg342 \in {"2"} |-> "2" ]
                  >>, <<<<3, TRUE>>, TRUE, [ indexedArg343 \in {"3"} |-> "3" ]>>
                >>])[
              "field103"
            ],
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg344 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg345 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg346 \in {"3"} |-> "3" ]>>
            >>,
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg347 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg348 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg349 \in {"3"} |-> "3" ]>>
            >>,
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg350 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg351 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg352 \in {"3"} |-> "3" ]>>
            >>,
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg353 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg354 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg355 \in {"3"} |-> "3" ]>>
            >>,
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg356 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg357 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg358 \in {"3"} |-> "3" ]>>
            >>,
            <<
              <<<<1, TRUE>>, TRUE, [ indexedArg359 \in {"1"} |-> "1" ]>>, <<
                <<2, FALSE>>, FALSE, [ indexedArg360 \in {"2"} |-> "2" ]
              >>, <<<<3, TRUE>>, TRUE, [ indexedArg361 \in {"3"} |-> "3" ]>>
            >> }:
            var0)[
            1
          ] EXCEPT
            ![3] = [ terminalArg362 \in { "1", "2", "3" } |-> "" ]
        ]
        ELSE <<
          <<step, FALSE>>, var0, [ terminalArg363 \in { "1", "2", "3" } |-> "" ]
        >>), [ terminalArg364 \in { TRUE, FALSE } |-> 1 ], <<
          <<TRUE>>, <<FALSE>>
        >>, step, "")
      IN
      LET (*
        @type: (() => (Int -> Seq(Bool)));
      *)
      LocalOp365 == [ terminalArg366 \in { 1, 2, 3 } |-> <<TRUE, FALSE>> ]
      IN
      LET (*
        @type: (((Str -> Set(Int)), <<MODEL, Set(Bool), Bool, { field125: Int, field126: MODEL }, <<Seq(Str), Str, MODEL>>, MODEL, Str, MODEL>>) => (Int -> Seq(Bool)));
      *)
      LocalOp369(parameter367, parameter368) ==
        [ terminalArg370 \in { 1, 2, 3 } |-> <<TRUE, FALSE>> ]
      IN
      LET (*
        @type: ((Int, Int) => (Int -> Seq(Bool)));
      *)
      LocalOp373(parameter371, parameter372) ==
        [ terminalArg374 \in { 1, 2, 3 } |-> <<TRUE, FALSE>> ]
      IN
      LET (*
        @type: (((Int -> <<Int, Bool>>), Str) => Int);
      *)
      LocalOp377(parameter375, parameter376) == 1
      IN
      LET (*
        @type: ((Bool, ((Set(Bool), (<<Int>> -> Str)) => (Str -> Set(Bool))), Int) => (Int -> Seq(Bool)));
      *)
      LocalOp381(parameter378, parameter379(_, _), parameter380) ==
        [ terminalArg382 \in { 1, 2, 3 } |-> <<TRUE, FALSE>> ]
      IN
      [ terminalArg383 \in { 1, 2, 3 } |-> <<TRUE, FALSE>> ])
    >>[
      1
    ][
      step
    ])
  IN
  FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
