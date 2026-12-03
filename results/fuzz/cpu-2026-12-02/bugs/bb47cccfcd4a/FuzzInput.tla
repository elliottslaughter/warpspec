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
  @type: ((Seq(Str), Set(Bool), (Seq(<<Str, Str>>) -> Set(<<Int, Bool, Str>>))) => Seq(<<MODEL, Set(Str)>>));
*)
Op4(parameter1, parameter2, parameter3) ==
  CHOOSE bound5 \in {}:
    CASE (\A q6 \in (LET (*
          @type: (() => Seq(Set(<<Str, Set(MODEL)>>)));
        *)
        LocalOp7 ==
          CASE FALSE
              -> Head((Head((IF (CHOOSE bound8 \in { "value1_OF_MODEL",
                "value2_OF_MODEL" }:
                ~(\E q9 \in {}:
                  (\A q10 \in { (CASE IsFiniteSet({ "",
                        (IF bound8 = bound8
                        THEN IF FALSE
                          <=> (\A q11 \in [
                            <<{"m"}>> EXCEPT
                              ![[
                                terminalArg12 \in
                                  { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                  [field2 |-> 1]
                              ][
                                bound8
                              ][
                                "field2"
                              ]
                                * 46341 ^ (1 % 1)] =
                                { (CASE q9[1] -> parameter1[1]
                                    [] ENABLED FALSE -> IF FALSE THEN "" ELSE ""
                                    [] ENABLED FALSE
                                      -> [
                                        terminalArg13 \in {[field3 |-> {{"1"}}]} |->
                                          ""
                                      ][
                                        [field3 |-> {{"1"}}]
                                      ]
                                    [] 1 < 1 -> ""
                                    [] FALSE \in parameter2
                                      -> [field4 |-> "", field5 |-> {"1"}][
                                        "field4"
                                      ]),
                                  (IF 1 >= 1
                                  THEN ""
                                  ELSE IF FALSE THEN "" ELSE ""),
                                  (IF FALSE
                                  THEN [field6 |-> "",
                                    field7 |->
                                      <<
                                        <<FALSE, FALSE, 1, "default_OF_MODEL">>
                                      >>,
                                    field8 |-> "",
                                    field9 |-> FALSE]
                                  ELSE [field6 |-> "",
                                    field7 |-> <<<<FALSE, FALSE, 1, bound8>>>>,
                                    field8 |-> "",
                                    field9 |-> FALSE])[
                                    "field8"
                                  ] }
                          ][
                            (Head((Head([
                              <<<<<<1>>>>, <<<<2>>>>, <<<<3>>>>>> EXCEPT
                                ![1] = <<<<1>>, <<2>>, <<3>>>>
                            ]))))[
                              1
                            ]
                          ]:
                            1 + 9223372036854775807
                              < Cardinality((IF Head(<<TRUE, FALSE>>)
                                /\ [
                                  terminalArg14 \in
                                    { [
                                        indexedArg15 \in
                                          {<<
                                            [field10 |-> "value1_OF_MODEL",
                                              field11 |-> TRUE]
                                          >>} |->
                                          [field12 |-> "1",
                                            field13 |-> "value1_OF_MODEL",
                                            field14 |-> <<"1">>]
                                      ],
                                      [
                                        indexedArg16 \in
                                          {<<
                                            [field10 |-> "value2_OF_MODEL",
                                              field11 |-> FALSE]
                                          >>} |->
                                          [field12 |-> "2",
                                            field13 |-> "value2_OF_MODEL",
                                            field14 |-> <<"2">>]
                                      ],
                                      [
                                        indexedArg17 \in
                                          {<<
                                            [field10 |-> "value3_OF_MODEL",
                                              field11 |-> TRUE]
                                          >>} |->
                                          [field12 |-> "3",
                                            field13 |-> "value3_OF_MODEL",
                                            field14 |-> <<"3">>]
                                      ] } |->
                                    FALSE
                                ][
                                  [
                                    terminalArg18 \in
                                      { <<
                                          [field10 |-> "value1_OF_MODEL",
                                            field11 |-> TRUE]
                                        >>,
                                        <<
                                          [field10 |-> "value2_OF_MODEL",
                                            field11 |-> FALSE]
                                        >> } |->
                                      [field12 |-> q11,
                                        field13 |-> "default_OF_MODEL",
                                        field14 |-> <<"">>]
                                  ]
                                ]
                                /\ 1 > 1
                              THEN { parameter1,
                                (CHOOSE bound19 \in {<<"1">>}: FALSE),
                                (LET (*
                                  @type: ((Bool) => Seq(Str));
                                *)
                                LocalOp21(parameter20) == <<"1">>
                                IN
                                parameter1) }
                              ELSE { <<"1">>, <<"2">>, <<"3">> })))
                        THEN ""
                        ELSE ""
                        ELSE ""),
                        "",
                        "",
                        "",
                        "",
                        "" })
                        -> ""),
                    "",
                    "" }:
                    FALSE)
                    => FALSE))
                \notin { "value1_OF_MODEL", "value2_OF_MODEL" }
              THEN <<
                [field0 |-> "default_OF_MODEL",
                  field1 |->
                    <<
                      <<<<{<<"1", {"value1_OF_MODEL"}>>}>>>>, <<
                        <<{<<"2", {"value2_OF_MODEL"}>>}>>
                      >>, <<<<{<<"3", {"value3_OF_MODEL"}>>}>>>>
                    >>]
              >>
              ELSE <<
                [field0 |-> "default_OF_MODEL",
                  field1 |->
                    <<
                      <<<<{<<"1", {"value1_OF_MODEL"}>>}>>>>, <<
                        <<{<<"2", {"value2_OF_MODEL"}>>}>>
                      >>, <<<<{<<"3", {"value3_OF_MODEL"}>>}>>>>
                    >>]
              >>)[
                1
              ][
                "field1"
              ])))
        IN
        Head(<<
          {<<"1", {"value1_OF_MODEL"}>>}, {<<"2", {"value2_OF_MODEL"}>>}, {<<
            "3", {"value3_OF_MODEL"}
          >>}
        >>)):
          FALSE)
          \notin { TRUE, FALSE }
        -> FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { (-(-3)
          >= Len(<<
            <<"", "default_OF_MODEL", "", FALSE>>[1], (Head((IF FALSE
              /\ (IF [field18 |->
                  (CASE CHOOSE bound22 \in {
                      filtered23 \in
                        (CHOOSE bound24 \in {
                          filtered25 \in {}:
                            ~(<<1, FALSE, "">>[2])
                        }
                          \ {}:
                          (Append(<<"", <<TRUE, FALSE>>>>[2], (ENABLED ({ (Cardinality({
                              ([field19 |-> <<[field20 |-> 1], 1>>,
                                field21 |-> <<mapped27>>]):
                                mapped26 \in
                                  {{(CASE (IF [field23 |-> 1,
                                      field24 |-> {<<TRUE, 1, "1">>}][
                                      "field23"
                                    ]
                                      >= (IF FALSE THEN 1 ELSE 1)
                                    THEN Head(<<FALSE>>)
                                    ELSE (CASE FALSE -> 1
                                      [] FALSE -> 1
                                      [] OTHER -> 1)
                                      >= <<1>>[1])
                                      <=> (Tail(<<TRUE>>))[(1 - 1)]'
                                      -> IF ENABLED ({{"value1_OF_MODEL"}}
                                        \subseteq {{"value1_OF_MODEL"}})
                                      THEN (CHOOSE bound28 \in {<<
                                        [field25 |-> [field22 |-> TRUE]]
                                      >>}:
                                        FALSE)[
                                        (CHOOSE bound29 \in {1}: FALSE)
                                      ][
                                        "field25"
                                      ]
                                      ELSE CASE CASE FALSE -> 1 >= 1
                                          -> [
                                            terminalArg30 \in
                                              {"value1_OF_MODEL"} |->
                                              <<
                                                [field22 |-> FALSE], [
                                                  terminalArg31 \in
                                                    {"value1_OF_MODEL"} |->
                                                    bound24
                                                ], <<<<1>>>>, <<
                                                  [field26 |-> "value1_OF_MODEL"]
                                                >>
                                              >>
                                          ][
                                            "default_OF_MODEL"
                                          ][
                                            1
                                          ]
                                        [] Head(<<>>)
                                          -> CHOOSE bound32 \in {[field22 |->
                                              FALSE]}:
                                            "default_OF_MODEL"
                                              = "default_OF_MODEL"
                                        [] TRUE
                                          -> <<[field22 |-> FALSE]>>[
                                            [
                                              terminalArg33 \in
                                                {<<
                                                  [field27 |->
                                                      {"value1_OF_MODEL"},
                                                    field28 |-> "1",
                                                    field29 |-> 1], {<<1>>}
                                                >>} |->
                                                1
                                            ][
                                              <<
                                                [field27 |-> {"value1_OF_MODEL"},
                                                  field28 |-> "",
                                                  field29 |-> 1], {<<1>>}
                                              >>
                                            ]
                                          ]
                                        [] OTHER
                                          -> Head((Head(<<
                                            <<[field22 |-> TRUE]>>
                                          >>)))
                                    [] (IF 1 <= 1
                                    THEN <<<<TRUE>>>>[1]
                                    ELSE <<TRUE>>)[
                                      1
                                    ]
                                      => FALSE
                                      -> [field22 |-> FALSE])}},
                                mapped27 \in {"value1_OF_MODEL"}
                            })),
                            1,
                            1 }
                            \subseteq { 1, 2, 3 }))))[
                            1
                          ]):
                        filtered23
                    }:
                      FALSE
                      -> 1)
                    ^ 1
                    <= 1][
                "field18"
              ]
                => FALSE
              THEN FALSE
              ELSE FALSE)
            THEN [field15 |-> <<"1", "2", "3">>,
              field16 |-> <<"1", "2", "3">>,
              field17 |-> { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }]
            ELSE [field15 |-> <<"1", "2", "3">>,
              field16 |-> <<"1", "2", "3">>,
              field17 |-> { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }])[
              "field15"
            ])), "", "", "", ""
          >>)),
        FALSE,
        FALSE }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam34 \in { var0,
        (\A q35 \in { (CHOOSE bound36 \in Head((CASE TRUE
              -> (LET (*
                @type: (() => <<Int, Int>>);
              *)
              LocalOp37 ==
                CHOOSE bound38 \in (IF LET (*
                  @type: (({ field46: Set((MODEL -> Int)), field47: Bool, field48: { field49: { field50: MODEL, field51: MODEL } }, field52: MODEL }) => Set(((MODEL -> MODEL) -> (Int -> Bool))));
                *)
                LocalOp40(parameter39) ==
                  {[
                    [
                      [
                        terminalArg96 \in
                          { [
                              indexedArg97 \in {"value1_OF_MODEL"} |->
                                "value1_OF_MODEL"
                            ],
                            [
                              indexedArg98 \in {"value2_OF_MODEL"} |->
                                "value2_OF_MODEL"
                            ] } |->
                          [ terminalArg99 \in {1} |-> FALSE ]
                      ] EXCEPT
                        ![[
                          terminalArg41 \in
                            { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                            "default_OF_MODEL"
                        ]] =
                          LET (*
                            @type: ((Set({ field53: MODEL }), Seq(Bool)) => (Int -> Bool));
                          *)
                          LocalOp44(parameter42, parameter43) ==
                            IF var0
                            THEN <<>>[
                              ((<<>>[
                                (1 * 1
                                  + (Append((Tail(<<<<1>>, <<2>>>>)), <<
                                    <<1>>, <<2>>
                                  >>[
                                    1
                                  ]))[
                                    (LET (*
                                      @type: ((<<Set(Str)>>, Int) => { field54: MODEL });
                                    *)
                                    LocalOp47(parameter45, parameter46) ==
                                      [field54 |-> "default_OF_MODEL"]
                                    IN
                                    <<1, var0, "">>)[
                                      1
                                    ]
                                  ][
                                    ((LET (*
                                      @type: (() => (MODEL -> Int));
                                    *)
                                    LocalOp48 ==
                                      [
                                        terminalArg49 \in
                                          { "value1_OF_MODEL", "value2_OF_MODEL"
                                          } |->
                                          1
                                      ]
                                    IN
                                    LET (*
                                      @type: ((<<Bool>>, Bool, Int) => (Seq(Int) -> Int));
                                    *)
                                    LocalOp53(parameter50, parameter51, parameter52) ==
                                      [
                                        terminalArg54 \in { <<1>>, <<2>> } |->
                                          parameter52
                                      ]
                                    IN
                                    LET (*
                                      @type: (({ field55: Int, field56: Seq(Set(Str)) }, (((Str -> Set(Str))) => Bool)) => (MODEL -> Int));
                                    *)
                                    LocalOp57(parameter55, parameter56(_)) ==
                                      [
                                        terminalArg58 \in
                                          { "value1_OF_MODEL", "value2_OF_MODEL"
                                          } |->
                                          1
                                      ]
                                    IN
                                    LET (*
                                      @type: ((Str) => Set(Int));
                                    *)
                                    LocalOp60(parameter59) == { 1, 2 }
                                    IN
                                    LET (*
                                      @type: (((MODEL -> Seq(Set(MODEL))), MODEL, ((<<Set(MODEL)>>, { field57: { field58: Str } }) => MODEL)) => Bool);
                                    *)
                                    LocalOp64(parameter61, parameter62, parameter63(_,
                                    _)) ==
                                      FALSE
                                    IN
                                    LET (*
                                      @type: (() => (MODEL -> Int));
                                    *)
                                    LocalOp65 ==
                                      [
                                        terminalArg66 \in
                                          { "value1_OF_MODEL", "value2_OF_MODEL"
                                          } |->
                                          1
                                      ]
                                    IN
                                    [
                                      terminalArg67 \in
                                        { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                        1
                                    ])[
                                      <<"value1_OF_MODEL", "value2_OF_MODEL">>[
                                        1
                                      ]
                                    ]
                                      \div (LET (*
                                        @type: (() => Bool);
                                      *)
                                      LocalOp68 == var0
                                      IN
                                      [field59 |-> 1])[
                                        "field59"
                                      ])
                                  ]
                                    * (-(CHOOSE bound69 \in { [field60 |-> 1][
                                        "field60"
                                      ],
                                      (IF FALSE THEN 1 ELSE 1) }:
                                      (IF var0
                                      THEN parameter43
                                      ELSE <<TRUE, FALSE>>)[
                                        (1 + bound69)
                                      ])))
                              ]
                                % (CASE -([
                                    arg70 \in <<{ {"1"}, {"2"} }>>[1] |->
                                      1 + 1
                                  ][
                                    {(LET (*
                                      @type: (() => Str);
                                    *)
                                    LocalOp71 == ""
                                    IN
                                    "")}
                                  ]
                                    ^ Cardinality((CHOOSE bound72 \in {{ "1",
                                      "2" }}:
                                      parameter39["field47"])))
                                    < (CASE IsFiniteSet((LET (*
                                        @type: (() => { field61: { field62: Set(Bool), field63: MODEL, field64: MODEL }, field65: { field66: Seq(Str), field67: MODEL }, field68: Set(MODEL) });
                                      *)
                                      LocalOp73 ==
                                        [field61 |->
                                            [field62 |-> { TRUE, FALSE },
                                              field63 |-> "default_OF_MODEL",
                                              field64 |-> "default_OF_MODEL"],
                                          field65 |->
                                            [field66 |-> <<"1", "2">>,
                                              field67 |-> "default_OF_MODEL"],
                                          field68 |->
                                            { "value1_OF_MODEL",
                                              "value2_OF_MODEL" }]
                                      IN
                                      LET (*
                                        @type: ((Seq(Seq(Set(Int)))) => Seq(Set(Str)));
                                      *)
                                      LocalOp75(parameter74) == <<{"1"}, {"2"}>>
                                      IN
                                      LET (*
                                        @type: ((<<Set(<<MODEL>>)>>) => Bool);
                                      *)
                                      LocalOp77(parameter76) == FALSE
                                      IN
                                      LET (*
                                        @type: (() => Seq(Set(Str)));
                                      *)
                                      LocalOp78 == <<{"1"}, {"2"}>>
                                      IN
                                      LET (*
                                        @type: ((Int) => <<MODEL>>);
                                      *)
                                      LocalOp80(parameter79) ==
                                        <<"default_OF_MODEL">>
                                      IN
                                      <<{"1"}, {"2"}>>)[
                                        (Len(<<<<TRUE>>, <<FALSE>>>>))
                                      ])
                                        -> [
                                          [
                                            terminalArg82 \in
                                              { [field69 |->
                                                    {[field70 |->
                                                        "value1_OF_MODEL"]}],
                                                [field69 |->
                                                    {[field70 |->
                                                        "value2_OF_MODEL"]}] } |->
                                              [
                                                terminalArg83 \in {"1"} |->
                                                  <<1>>
                                              ]
                                          ] EXCEPT
                                            ![[field69 |->
                                                { [field70 |-> "value1_OF_MODEL"],
                                                  [field70 |-> "value2_OF_MODEL"]
                                                }]] =
                                              [
                                                terminalArg81 \in { "1", "2" } |->
                                                  <<1>>
                                              ]
                                        ][
                                          (Head(<<
                                            [field69 |->
                                                {[field70 |-> "value1_OF_MODEL"]}],
                                            [field69 |->
                                                {[field70 |-> "value2_OF_MODEL"]}]
                                          >>))
                                        ][
                                          <<"1", "2">>[
                                            (Cardinality({ "1", "2" }))
                                          ]
                                        ]
                                      [] ENABLED ((1 >= 1)
                                        \notin { TRUE, FALSE }
                                          \union { TRUE, FALSE })
                                        -> Head([
                                          [field71 |-> <<<<1>>, <<2>>>>][
                                            "field71"
                                          ] EXCEPT
                                            ![1 + 1] = <<<<1>>, <<2>>>>[1]
                                        ])
                                      [] var0 -> <<>>[3]
                                      [] OTHER
                                        -> CHOOSE bound84 \in { [
                                            <<1>> EXCEPT
                                              ![1] = 1
                                          ],
                                          [field72 |-> <<1>>,
                                            field73 |-> "default_OF_MODEL"][
                                            "field72"
                                          ] }:
                                          LET (*
                                            @type: (() => Bool);
                                          *)
                                          LocalOp85 ==
                                            IF var0 THEN FALSE ELSE var0
                                          IN
                                          FALSE \/ var0 \/ FALSE)[
                                      1
                                    ]
                                    -> (1
                                      \div [field74 |->
                                          (1 \div 1)
                                            * (CHOOSE bound86 \in { 1, 2 }: var0)][
                                        "field74"
                                      ])
                                      ^ [
                                        [
                                          <<
                                            [field75 |-> <<1>>,
                                              field76 |->
                                                {<<"value1_OF_MODEL">>}], [field75 |->
                                                <<2>>,
                                              field76 |->
                                                {<<"value2_OF_MODEL">>}]
                                          >> EXCEPT
                                            ![1] =
                                              [field75 |-> <<1>>,
                                                field76 |->
                                                  { <<"value1_OF_MODEL">>,
                                                    <<"value2_OF_MODEL">> }]
                                        ][
                                          (1 ^ 1)
                                        ] EXCEPT
                                          !["field75"] =
                                            (Head(<<
                                              [field77 |-> "value1_OF_MODEL",
                                                field78 |-> <<1>>], [field77 |->
                                                  "value2_OF_MODEL",
                                                field78 |-> <<2>>]
                                            >>))[
                                              "field78"
                                            ]
                                      ][
                                        "field75"
                                      ][
                                        1
                                      ]
                                  [] (LET (*
                                    @type: ((Set(Set(<<Str, MODEL, Int>>)), (Seq(Str) -> <<{ field79: MODEL }, Set(Int)>>)) => Bool);
                                  *)
                                  LocalOp89(parameter87, parameter88) == var0
                                  IN
                                  LET (*
                                    @type: (() => Str);
                                  *)
                                  LocalOp90 ==
                                    <<
                                      [
                                        terminalArg91 \in { 1, 2 } |->
                                          <<"", "">>
                                      ]
                                    >>[
                                      1
                                    ][
                                      (1 + 1)
                                    ][
                                      1
                                    ]
                                  IN
                                  FALSE)
                                    <=> var0
                                    => FALSE
                                    -> 1
                                  [] OTHER -> 1))
                                \div 1
                                + 1)
                            ][
                              ""
                            ]
                            ELSE [ terminalArg92 \in { 1, 2 } |-> var0 ]
                          IN
                          [ terminalArg93 \in { 1, 2 } |-> FALSE ]
                    ] EXCEPT
                      ![[
                        terminalArg94 \in
                          { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                          "default_OF_MODEL"
                      ]] =
                        [ terminalArg95 \in { 1, 2 } |-> var0 ]
                  ]}
                IN
                var0
                THEN [field41 |-> { TRUE, FALSE },
                  field42 |-> <<TRUE, FALSE>>,
                  field43 |-> { <<1, 1>>, <<2, 2>> },
                  field44 |->
                    <<
                      "", "default_OF_MODEL", "", [field37 |-> 1,
                        field38 |-> "",
                        field39 |-> 1], { "value1_OF_MODEL", "value2_OF_MODEL" },
                      [field40 |-> 1]
                    >>,
                  field45 |-> 1]
                ELSE [field41 |-> { TRUE, FALSE },
                  field42 |-> <<TRUE, FALSE>>,
                  field43 |-> { <<1, 1>>, <<2, 2>> },
                  field44 |->
                    <<
                      "", "default_OF_MODEL", "", [field37 |-> 1,
                        field38 |-> "",
                        field39 |-> 1], { "value1_OF_MODEL", "value2_OF_MODEL" },
                      [field40 |-> 1]
                    >>,
                  field45 |-> 1])[
                  "field43"
                ]
                  \intersect { <<1, 1>>, <<2, 2>> }:
                  FALSE
              IN
              <<
                [field36 |->
                    <<
                      {[field34 |->
                          [
                            indexedArg100 \in {"value1_OF_MODEL"} |->
                              [field30 |->
                                  [field31 |-> "value1_OF_MODEL",
                                    field32 |-> "value1_OF_MODEL",
                                    field33 |-> TRUE]]
                          ],
                        field35 |-> TRUE]}
                    >>], [field36 |->
                    <<
                      {[field34 |->
                          [
                            indexedArg101 \in {"value2_OF_MODEL"} |->
                              [field30 |->
                                  [field31 |-> "value2_OF_MODEL",
                                    field32 |-> "value2_OF_MODEL",
                                    field33 |-> FALSE]]
                          ],
                        field35 |-> FALSE]}
                    >>]
              >>)[
                1
              ][
                "field36"
              ])):
            var0)[
            "field34"
          ],
          [
            terminalArg102 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
              [field30 |->
                  [field31 |-> "default_OF_MODEL",
                    field32 |-> "default_OF_MODEL",
                    field33 |-> FALSE]]
          ],
          [
            terminalArg103 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
              [field30 |->
                  [field31 |-> "default_OF_MODEL",
                    field32 |-> "default_OF_MODEL",
                    field33 |-> var0]]
          ],
          [
            terminalArg104 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
              [field30 |->
                  [field31 |-> "default_OF_MODEL",
                    field32 |-> "default_OF_MODEL",
                    field33 |-> FALSE]]
          ] }:
          var0),
        FALSE,
        var0,
        FALSE,
        var0 }:
        \E actionParam105 \in { "1", "2", "3" }:
          step < 5
            /\ var0' \in { TRUE, FALSE }
            /\ step' = step + 1
            /\ actionParam34
            /\ var0
            /\ FALSE)
      \/ (step < 5
        /\ var0'
          = (IF (LET (*
            @type: ((<<<<Int>>, Int, ((Bool -> MODEL) -> Int), Str>>, Int) => Int);
          *)
          LocalOp108(parameter106, parameter107) ==
            (parameter107
              - -((CHOOSE bound109 \in { (Cardinality({ "",
                  (CHOOSE bound110 \in {
                    ([
                      terminalArg122 \in
                        { <<[ indexedArg123 \in {"1"} |-> "1" ]>>,
                          <<[ indexedArg124 \in {"2"} |-> "2" ]>> } |->
                        [field80 |-> <<<<"value1_OF_MODEL">>>>,
                          field81 |-> mapped112]
                    ]):
                      mapped111 \in { (-(-parameter107)), <<<<1>>>>[1][1] },
                      mapped112 \in { "1", "2" },
                      mapped113 \in
                        { [
                            indexedArg116 \in
                              {<<[ indexedArg117 \in {1} |-> 1 ]>>} |->
                              {<<"value1_OF_MODEL">>}
                          ],
                          [
                            indexedArg118 \in
                              {<<[ indexedArg119 \in {2} |-> 2 ]>>} |->
                              {<<"value2_OF_MODEL">>}
                          ] },
                      mapped114 \in { TRUE, FALSE },
                      mapped115 \in
                        { [
                            indexedArg120 \in {<<<<"1", TRUE>>>>} |->
                              [field82 |-> {1}]
                          ],
                          [
                            indexedArg121 \in {<<<<"2", FALSE>>>>} |->
                              [field82 |-> {2}]
                          ] }
                  }
                    \union { [
                        indexedArg125 \in
                          {<<[ indexedArg126 \in {"1"} |-> "1" ]>>} |->
                          [field80 |-> <<<<"value1_OF_MODEL">>>>,
                            field81 |-> "1"]
                      ],
                      [
                        indexedArg127 \in
                          {<<[ indexedArg128 \in {"2"} |-> "2" ]>>} |->
                          [field80 |-> <<<<"value2_OF_MODEL">>>>,
                            field81 |-> "2"]
                      ] }:
                    var0)[
                    <<[ terminalArg129 \in { "1", "2" } |-> "" ]>>
                  ][
                    "field81"
                  ],
                  "",
                  "",
                  "",
                  "" })),
                parameter107,
                1,
                parameter107 }:
                FALSE)
                ^ 1))
              ^ parameter107
          IN
          1)
            > 1
          THEN var0
          ELSE FALSE)
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == var0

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
