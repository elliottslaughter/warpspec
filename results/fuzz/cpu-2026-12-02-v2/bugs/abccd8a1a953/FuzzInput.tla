------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Int);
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
Act1 ==
  var0'
    = (CHOOSE bound2 \in {
      (var0):
        mapped3 \in
          { (Head([
              [
                (Append((Head((Tail(<<>>)))), (Head(<<
                  <<<<<<"value1_OF_MODEL">>>>>>, <<<<<<"value2_OF_MODEL">>>>>>
                >>[
                  (CHOOSE bound5 \in {}:
                    \A q6 \in {(Head((Head(<<
                      (CHOOSE bound7 \in { <<
                          (CHOOSE bound8 \in {[field0 |->
                              <<
                                [
                                  [field2 |->
                                      <<
                                        [
                                          indexedArg9 \in {"value1_OF_MODEL"} |->
                                            <<
                                              <<
                                                [
                                                  indexedArg10 \in
                                                    {[
                                                      indexedArg11 \in
                                                        {"value1_OF_MODEL"} |->
                                                        "1"
                                                    ]} |->
                                                    [
                                                      indexedArg12 \in {TRUE} |->
                                                        "value1_OF_MODEL"
                                                    ]
                                                ]
                                              >>
                                            >>
                                        ]
                                      >>][
                                    "field2"
                                  ][
                                    (1 - 1)
                                  ][
                                    (CASE [
                                        terminalArg13 \in {{<<1, {TRUE}>>}} |->
                                          FALSE
                                      ][
                                        {<<1, {TRUE}>>}
                                      ]
                                        -> LET (*
                                          @type: ((Str, MODEL, (MODEL -> { field3: Seq(Int), field4: Set(MODEL) }), Str, MODEL, Set(MODEL)) => Str);
                                        *)
                                        LocalOp20(parameter14, parameter15, parameter16,
                                        parameter17, parameter18, parameter19) ==
                                          parameter14
                                        IN
                                        LET (*
                                          @type: (() => Str);
                                        *)
                                        LocalOp21 == ""
                                        IN
                                        "default_OF_MODEL")
                                  ][
                                    1
                                  ] EXCEPT
                                    ![1] =
                                      CHOOSE bound22 \in DOMAIN Head((<<
                                        [
                                          indexedArg23 \in
                                            {[
                                              indexedArg24 \in
                                                {[
                                                  indexedArg25 \in
                                                    {"value1_OF_MODEL"} |->
                                                    "1"
                                                ]} |->
                                                [
                                                  indexedArg26 \in {TRUE} |->
                                                    "value1_OF_MODEL"
                                                ]
                                            ]} |->
                                            "1"
                                        ]
                                      >>
                                        \o <<
                                          [
                                            indexedArg27 \in
                                              {[
                                                indexedArg28 \in
                                                  {[
                                                    indexedArg29 \in
                                                      {"value1_OF_MODEL"} |->
                                                      "1"
                                                  ]} |->
                                                  [
                                                    indexedArg30 \in {TRUE} |->
                                                      "value1_OF_MODEL"
                                                  ]
                                              ]} |->
                                              "1"
                                          ]
                                        >>)):
                                        LET (*
                                          @type: (({ field5: Seq(Seq(Bool)) }, Seq(({ field6: Str } -> Seq(Str))), Str) => Bool);
                                        *)
                                        LocalOp34(parameter31, parameter32, parameter33) ==
                                          (LET (*
                                            @type: (((((<<Str, Bool>> -> Bool), Bool) => Bool)) => <<Bool>>);
                                          *)
                                          LocalOp36(parameter35(_, _)) ==
                                            <<FALSE>>
                                          IN
                                          LET (*
                                            @type: (({ field7: <<Int, Seq(Bool), Int, <<Str>>>> }) => <<Bool>>);
                                          *)
                                          LocalOp38(parameter37) == <<FALSE>>
                                          IN
                                          <<FALSE>>)[
                                            1
                                          ]
                                        IN
                                        FALSE
                                ]
                              >>,
                            field1 |-> FALSE]}:
                            FALSE)[
                            "field0"
                          ]
                        >>,
                        <<
                          <<
                            <<
                              [
                                indexedArg39 \in
                                  {[
                                    indexedArg40 \in {"value1_OF_MODEL"} |->
                                      "1"
                                  ]} |->
                                  [
                                    indexedArg41 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ]
                            >>
                          >>
                        >>,
                        <<
                          <<
                            <<
                              [
                                indexedArg42 \in
                                  {[
                                    indexedArg43 \in {"value1_OF_MODEL"} |->
                                      "1"
                                  ]} |->
                                  [
                                    indexedArg44 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ]
                            >>
                          >>
                        >>,
                        <<
                          <<
                            <<
                              [
                                indexedArg45 \in
                                  {[
                                    indexedArg46 \in {"value1_OF_MODEL"} |->
                                      "1"
                                  ]} |->
                                  [
                                    indexedArg47 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ]
                            >>
                          >>
                        >>,
                        <<
                          <<
                            <<
                              [
                                indexedArg48 \in
                                  {[
                                    indexedArg49 \in {"value1_OF_MODEL"} |->
                                      "1"
                                  ]} |->
                                  [
                                    indexedArg50 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ]
                            >>
                          >>
                        >>,
                        <<
                          <<
                            <<
                              [
                                indexedArg51 \in
                                  {[
                                    indexedArg52 \in {"value1_OF_MODEL"} |->
                                      "1"
                                  ]} |->
                                  [
                                    indexedArg53 \in {TRUE} |->
                                      "value1_OF_MODEL"
                                  ]
                              ]
                            >>
                          >>
                        >> }:
                        FALSE)[
                        1
                      ], <<
                        <<
                          [
                            indexedArg54 \in
                              {[ indexedArg55 \in {"value1_OF_MODEL"} |-> "1" ]} |->
                              [ indexedArg56 \in {TRUE} |-> "value1_OF_MODEL" ]
                          ]
                        >>, <<
                          [
                            indexedArg57 \in
                              {[ indexedArg58 \in {"value2_OF_MODEL"} |-> "2" ]} |->
                              [ indexedArg59 \in {FALSE} |-> "value2_OF_MODEL" ]
                          ]
                        >>, <<
                          [
                            indexedArg60 \in
                              {[ indexedArg61 \in {"value3_OF_MODEL"} |-> "3" ]} |->
                              [ indexedArg62 \in {TRUE} |-> "value3_OF_MODEL" ]
                          ]
                        >>
                      >>
                    >>))))}:
                      FALSE)[
                    "default_OF_MODEL"
                  ]
                ][
                  1
                ])))) EXCEPT
                  ![1] = <<"default_OF_MODEL">>
              ] EXCEPT
                ![1] = <<"default_OF_MODEL">>
            ])),
            <<"default_OF_MODEL">>,
            <<"default_OF_MODEL">>,
            <<"default_OF_MODEL">>,
            <<"default_OF_MODEL">> },
        mapped4 \in { 1, 2, 3 }
    }
      \intersect { <<1>>, <<2>>, <<3>> }:
      FALSE)

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [
          (IF (LET (*
            @type: (((((Set(MODEL) -> Bool), Int) => Set(<<Bool, Str, MODEL, Int>>)), Int) => Int);
          *)
          LocalOp65(parameter63(_, _), parameter64) ==
            (Len([
              [
                (Tail(<<
                  <<[ indexedArg66 \in {1} |-> 1 ]>>, <<
                    [ indexedArg67 \in {2} |-> 2 ]
                  >>, <<[ indexedArg68 \in {3} |-> 3 ]>>
                >>))[
                  (IF CASE (Head([
                      [
                        arg69 \in
                          LET (*
                            @type: (() => Set(Str));
                          *)
                          LocalOp70 ==
                            Head((LET (*
                              @type: ((MODEL, <<Str, MODEL, { field13: Bool }>>) => (<<{ field11: Bool }, Seq((Str -> MODEL)), Set(Seq(Bool)), ({ field12: Bool } -> MODEL), MODEL>> -> <<(Bool -> (Bool -> Int)), Seq(Set(Str))>>));
                            *)
                            LocalOp73(parameter71, parameter72) ==
                              [
                                [
                                  terminalArg74 \in
                                    { <<
                                        [field11 |-> TRUE], <<
                                          [
                                            indexedArg75 \in {"1"} |->
                                              "value1_OF_MODEL"
                                          ]
                                        >>, {<<TRUE>>}, [
                                          indexedArg76 \in {[field12 |-> TRUE]} |->
                                            "value1_OF_MODEL"
                                        ], "value1_OF_MODEL"
                                      >>,
                                      <<
                                        [field11 |-> FALSE], <<
                                          [
                                            indexedArg77 \in {"2"} |->
                                              "value2_OF_MODEL"
                                          ]
                                        >>, {<<FALSE>>}, [
                                          indexedArg78 \in {[field12 |-> FALSE]} |->
                                            "value2_OF_MODEL"
                                        ], "value2_OF_MODEL"
                                      >>,
                                      <<
                                        [field11 |-> TRUE], <<
                                          [
                                            indexedArg79 \in {"3"} |->
                                              "value3_OF_MODEL"
                                          ]
                                        >>, {<<TRUE>>}, [
                                          indexedArg80 \in {[field12 |-> TRUE]} |->
                                            "value3_OF_MODEL"
                                        ], "value3_OF_MODEL"
                                      >> } |->
                                    <<
                                      [
                                        terminalArg81 \in { TRUE, FALSE } |->
                                          [
                                            terminalArg82 \in { TRUE, FALSE } |->
                                              parameter64
                                          ]
                                      ], <<{"1"}, {"2"}, {"3"}>>
                                    >>
                                ] EXCEPT
                                  ![<<
                                    [field11 |-> FALSE], <<
                                      [
                                        indexedArg83 \in {"1"} |->
                                          "value1_OF_MODEL"
                                      ], [
                                        indexedArg84 \in {"2"} |->
                                          "value2_OF_MODEL"
                                      ], [
                                        indexedArg85 \in {"3"} |->
                                          "value3_OF_MODEL"
                                      ]
                                    >>, { <<TRUE>>, <<FALSE>> }, [
                                      terminalArg86 \in
                                        { [field12 |-> TRUE],
                                          [field12 |-> FALSE] } |->
                                        parameter71
                                    ], "default_OF_MODEL"
                                  >>] =
                                    <<
                                      [
                                        terminalArg87 \in { TRUE, FALSE } |->
                                          [
                                            terminalArg88 \in { TRUE, FALSE } |->
                                              1
                                          ]
                                      ], <<{"1"}, {"2"}, {"3"}>>
                                    >>
                              ]
                            IN
                            [
                              terminalArg89 \in
                                { <<
                                    [field11 |-> TRUE], <<
                                      [
                                        indexedArg90 \in {"1"} |->
                                          "value1_OF_MODEL"
                                      ]
                                    >>, {<<TRUE>>}, [
                                      indexedArg91 \in {[field12 |-> TRUE]} |->
                                        "value1_OF_MODEL"
                                    ], "value1_OF_MODEL"
                                  >>,
                                  <<
                                    [field11 |-> FALSE], <<
                                      [
                                        indexedArg92 \in {"2"} |->
                                          "value2_OF_MODEL"
                                      ]
                                    >>, {<<FALSE>>}, [
                                      indexedArg93 \in {[field12 |-> FALSE]} |->
                                        "value2_OF_MODEL"
                                    ], "value2_OF_MODEL"
                                  >>,
                                  <<
                                    [field11 |-> TRUE], <<
                                      [
                                        indexedArg94 \in {"3"} |->
                                          "value3_OF_MODEL"
                                      ]
                                    >>, {<<TRUE>>}, [
                                      indexedArg95 \in {[field12 |-> TRUE]} |->
                                        "value3_OF_MODEL"
                                    ], "value3_OF_MODEL"
                                  >> } |->
                                <<
                                  [
                                    terminalArg96 \in { TRUE, FALSE } |->
                                      [
                                        terminalArg97 \in { TRUE, FALSE } |->
                                          parameter64
                                      ]
                                  ], <<{"1"}, {"2"}, {"3"}>>
                                >>
                            ])[
                              <<
                                [field11 |-> FALSE], <<
                                  [
                                    indexedArg98 \in {"1"} |->
                                      "value1_OF_MODEL"
                                  ], [
                                    indexedArg99 \in {"2"} |->
                                      "value2_OF_MODEL"
                                  ], [
                                    indexedArg100 \in {"3"} |->
                                      "value3_OF_MODEL"
                                  ]
                                >>, { <<TRUE>>, <<FALSE>> }, [
                                  terminalArg101 \in
                                    { [field12 |-> TRUE], [field12 |-> FALSE] } |->
                                    "default_OF_MODEL"
                                ], "default_OF_MODEL"
                              >>
                            ][
                              2
                            ])
                              \union { "1", "2", "3" }
                          IN
                          { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} } |->
                          <<
                            <<
                              TRUE, <<TRUE>>, [field8 |-> "value1_OF_MODEL",
                                field9 |-> "value1_OF_MODEL",
                                field10 |-> "1"], {"value1_OF_MODEL"}
                            >>, <<
                              FALSE, <<FALSE>>, [field8 |-> "value2_OF_MODEL",
                                field9 |-> "value2_OF_MODEL",
                                field10 |-> "2"], {"value2_OF_MODEL"}
                            >>, <<
                              TRUE, <<TRUE>>, [field8 |-> "value3_OF_MODEL",
                                field9 |-> "value3_OF_MODEL",
                                field10 |-> "3"], {"value3_OF_MODEL"}
                            >>
                          >>
                      ] EXCEPT
                        ![{ "value1_OF_MODEL", "value2_OF_MODEL" }] =
                          <<
                            <<
                              TRUE, <<TRUE>>, [field8 |-> "value1_OF_MODEL",
                                field9 |-> "value1_OF_MODEL",
                                field10 |-> "1"], {"value1_OF_MODEL"}
                            >>, <<
                              FALSE, <<FALSE>>, [field8 |-> "value2_OF_MODEL",
                                field9 |-> "value2_OF_MODEL",
                                field10 |-> "2"], {"value2_OF_MODEL"}
                            >>, <<
                              TRUE, <<TRUE>>, [field8 |-> "value3_OF_MODEL",
                                field9 |-> "value3_OF_MODEL",
                                field10 |-> "3"], {"value3_OF_MODEL"}
                            >>
                          >>
                    ][
                      { "value1_OF_MODEL", "value2_OF_MODEL" }
                    ]))[
                      1
                    ]
                      -> FALSE
                  THEN 1
                  ELSE parameter64)
                ] EXCEPT
                  ![1] = [ terminalArg102 \in { 1, 2, 3 } |-> parameter64 ]
              ] EXCEPT
                ![1] = [ terminalArg103 \in { 1, 2, 3 } |-> parameter64 ]
            ])
              % 1)
              % parameter64
          IN
          1)
            >= 1
          THEN <<1, 2, 3>>
          ELSE <<1, 2, 3>>) EXCEPT
            ![1] = 1
        ],
        <<1, 2, 3>>,
        <<1, 2, 3>>,
        <<1, 2, 3>> }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam104 \in IF IsFiniteSet({
        ("default_OF_MODEL"):
          mapped105 \in { 1, 2, 3 }
      })
      THEN {}
      ELSE { {1}, {2}, {3} }:
        \E actionParam106 \in CASE [field14 |->
              -Len((IF IF CASE (CASE FALSE
                    -> <<[field17 |-> 1], [field17 |-> 2], [field17 |-> 3]>>[
                      (IF \E q107 \in { {(Head((Head((Head((Tail(<<
                          <<
                            <<
                              {[ indexedArg108 \in {1} |-> "value1_OF_MODEL" ]}
                            >>
                          >>, <<
                            <<
                              {[ indexedArg109 \in {2} |-> "value2_OF_MODEL" ]}
                            >>
                          >>, <<
                            <<
                              {[ indexedArg110 \in {3} |-> "value3_OF_MODEL" ]}
                            >>
                          >>
                        >>))))))))},
                        ({ { (Tail((Append([
                              (CASE IF (CASE FALSE -> <<1, FALSE>>
                                  [] OTHER -> <<1, FALSE>>)[
                                  2
                                ]
                                THEN (CHOOSE bound111 \in {"value1_OF_MODEL"}:
                                  FALSE)
                                  \in {"default_OF_MODEL"}
                                ELSE TRUE
                                  -> [
                                    (Head([
                                      <<
                                        <<
                                          <<
                                            <<
                                              [field18 |->
                                                  <<
                                                    [
                                                      indexedArg112 \in {1} |->
                                                        "value1_OF_MODEL"
                                                    ]
                                                  >>]
                                            >>
                                          >>
                                        >>
                                      >> EXCEPT
                                        ![1] =
                                          <<
                                            <<
                                              <<
                                                [field18 |->
                                                    <<
                                                      [
                                                        indexedArg113 \in {1} |->
                                                          "value1_OF_MODEL"
                                                      ]
                                                    >>]
                                              >>
                                            >>
                                          >>
                                    ])) EXCEPT
                                      ![1] =
                                        <<
                                          <<
                                            <<
                                              [field18 |->
                                                  <<
                                                    [
                                                      indexedArg114 \in {1} |->
                                                        "value1_OF_MODEL"
                                                    ]
                                                  >>]
                                            >>
                                          >>
                                        >>[
                                          1
                                        ]
                                  ]) EXCEPT
                                ![1] =
                                  SubSeq((Head([
                                    terminalArg115 \in
                                      {[
                                        indexedArg116 \in {{"1"}} |->
                                          "value1_OF_MODEL"
                                      ]} |->
                                      <<
                                        <<
                                          <<
                                            <<
                                              [field18 |->
                                                  <<
                                                    [
                                                      indexedArg117 \in {1} |->
                                                        "value1_OF_MODEL"
                                                    ]
                                                  >>]
                                            >>
                                          >>
                                        >>
                                      >>
                                  ][
                                    [
                                      terminalArg118 \in {{"1"}} |->
                                        "default_OF_MODEL"
                                    ]
                                  ]))[
                                    (IF FALSE => FALSE THEN 1 ^ 1 ELSE <<1>>[1])
                                  ], (-2147483648), (Head((var0 \o <<<<1>>>>[1]))))
                            ][
                              1
                            ], <<
                              [field18 |->
                                  <<
                                    [
                                      indexedArg119 \in {1} |->
                                        "value1_OF_MODEL"
                                    ]
                                  >>]
                            >>))))[
                              0
                            ][
                              (Cardinality((IF FALSE
                              THEN {(SubSeq([
                                (IF \E q120 \in {""}: 1 <= <<1>>[1]
                                THEN (CHOOSE bound121 \in {<<
                                  <<"value1_OF_MODEL">>
                                >>}
                                  \union {<<<<"value1_OF_MODEL">>>>}:
                                  LET (*
                                    @type: ((Seq(Set(MODEL)), <<Set(Str), Int, { field19: Int, field20: { field21: MODEL }, field22: Bool }, (Bool -> Bool)>>) => Set(((Int -> Bool) -> MODEL)));
                                  *)
                                  LocalOp124(parameter122, parameter123) ==
                                    {[
                                      indexedArg125 \in
                                        {[ indexedArg126 \in {1} |-> TRUE ]} |->
                                        "value1_OF_MODEL"
                                    ]}
                                  IN
                                  FALSE)[
                                  ([field23 |-> 1,
                                    field24 |-> "default_OF_MODEL",
                                    field25 |-> 1,
                                    field26 |->
                                      [
                                        terminalArg127 \in {"value1_OF_MODEL"} |->
                                          1
                                      ]][
                                    "field25"
                                  ]
                                    % Cardinality({[
                                      indexedArg128 \in {"value1_OF_MODEL"} |->
                                        [ indexedArg129 \in {{"1"}} |-> <<1>> ]
                                    ]}))
                                ]
                                ELSE (LET (*
                                  @type: (({ field38: Int, field39: Bool }, ((Bool, Seq(Bool)) => { field40: Set(Str) }), { field41: Set(Bool) }) => Int);
                                *)
                                LocalOp135(parameter132, parameter133(_, _), parameter134) ==
                                  1
                                IN
                                SubSeq((CASE FALSE -> <<<<"value1_OF_MODEL">>>>)[
                                  (1 + 1)
                                ], (CHOOSE bound130 \in {[field30 |->
                                    <<"1", "value1_OF_MODEL">>,
                                  field31 |->
                                    [
                                      indexedArg131 \in {{1}} |->
                                        [field27 |-> "1", field28 |-> "1"]
                                    ],
                                  field32 |-> [field29 |-> <<1>>],
                                  field33 |-> "value1_OF_MODEL",
                                  field34 |-> TRUE,
                                  field35 |-> 1,
                                  field36 |-> "value1_OF_MODEL",
                                  field37 |-> TRUE]}:
                                  FALSE)[
                                  "field35"
                                ], 1))) EXCEPT
                                  ![1] = "default_OF_MODEL"
                              ], 1, 1))}
                              ELSE {<<"value1_OF_MODEL">>})))
                            ][
                              "field18"
                            ][
                              1
                            ],
                            [ terminalArg136 \in {1} |-> "default_OF_MODEL" ],
                            [ terminalArg137 \in {1} |-> "default_OF_MODEL" ],
                            [ terminalArg138 \in {1} |-> "default_OF_MODEL" ],
                            [ terminalArg139 \in {1} |-> "default_OF_MODEL" ] },
                          { [ indexedArg140 \in {1} |-> "value1_OF_MODEL" ],
                            [ indexedArg141 \in {2} |-> "value2_OF_MODEL" ],
                            [ indexedArg142 \in {3} |-> "value3_OF_MODEL" ] },
                          { [ indexedArg143 \in {1} |-> "value1_OF_MODEL" ],
                            [ indexedArg144 \in {2} |-> "value2_OF_MODEL" ],
                            [ indexedArg145 \in {3} |-> "value3_OF_MODEL" ] } }
                          \intersect { {[
                              indexedArg146 \in {1} |->
                                "value1_OF_MODEL"
                            ]},
                            {[ indexedArg147 \in {2} |-> "value2_OF_MODEL" ]},
                            {[ indexedArg148 \in {3} |-> "value3_OF_MODEL" ]} }),
                        { {[ indexedArg149 \in {1} |-> "value1_OF_MODEL" ]},
                          {[ indexedArg150 \in {2} |-> "value2_OF_MODEL" ]},
                          {[ indexedArg151 \in {3} |-> "value3_OF_MODEL" ]} },
                        { {[ indexedArg152 \in {1} |-> "value1_OF_MODEL" ]},
                          {[ indexedArg153 \in {2} |-> "value2_OF_MODEL" ]},
                          {[ indexedArg154 \in {3} |-> "value3_OF_MODEL" ]} } }
                        \ { {{[ indexedArg155 \in {1} |-> "value1_OF_MODEL" ]}},
                          {{[ indexedArg156 \in {2} |-> "value2_OF_MODEL" ]}},
                          {{[ indexedArg157 \in {3} |-> "value3_OF_MODEL" ]}} }:
                        FALSE
                      THEN 1
                      ELSE 1)
                    ])[
                  "field17"
                ]
                  = 1
                  -> FALSE
              THEN FALSE
              ELSE FALSE
              THEN <<"value1_OF_MODEL", "value2_OF_MODEL">>
              ELSE <<"value1_OF_MODEL", "value2_OF_MODEL">>)),
            field15 |-> FALSE,
            field16 |->
              <<
                [ indexedArg158 \in {TRUE} |-> "value1_OF_MODEL" ], [
                  indexedArg159 \in {FALSE} |->
                    "value2_OF_MODEL"
                ]
              >>][
            "field15"
          ]
            -> { [ indexedArg160 \in {"value1_OF_MODEL"} |-> "1" ],
              [ indexedArg161 \in {"value2_OF_MODEL"} |-> "2" ],
              [ indexedArg162 \in {"value3_OF_MODEL"} |-> "3" ] }:
          step < 5 /\ var0' = <<1, 2, 3>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == 0 <= -(-6)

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
