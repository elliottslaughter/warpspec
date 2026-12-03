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
  @type: (({ field0: Bool, field1: <<(Bool -> Int)>> }) => Seq(Seq(Set(Bool))));
*)
Op2(parameter1) ==
  [
    <<<<{TRUE}>>, <<{FALSE}>>>> EXCEPT
      ![Head((CASE ENABLED (CHOOSE bound3 \in [field2 |-> { TRUE, FALSE }][
          "field2"
        ]:
          bound3)
          -> <<1, 2, 3>>))] =
        <<{TRUE}, {FALSE}>>
  ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (IF LET (*
        @type: (() => Bool);
      *)
      LocalOp11 ==
        IF ENABLED Head((CASE IsFiniteSet({ <<TRUE>>, <<FALSE>> })
            -> <<TRUE, FALSE>>))
        THEN FALSE
        ELSE FALSE
      IN
      FALSE
      THEN <<
        FALSE, { [field6 |-> "1", field7 |-> 1],
          [field6 |-> "2", field7 |-> 2],
          [field6 |-> "3", field7 |-> 3] }
      >>
      ELSE <<
        FALSE, { [field6 |-> "1", field7 |-> 1],
          [field6 |-> "2", field7 |-> 2],
          [field6 |-> "3", field7 |-> 3] }
      >>)[
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam12 \in { [
          arg13 \in
            { "model14_OF_MODEL",
              "model15_OF_MODEL",
              (CASE LET (*
                  @type: (() => MODEL);
                *)
                LocalOp16 ==
                  CASE var0
                      \/ (IF CHOOSE bound17 \in {var0}:
                        (ENABLED var0)
                          = (Head((CHOOSE bound18 \in {(<<
                            <<<<1>>>>, {<<TRUE>>}
                          >>[
                            1
                          ][
                            1
                          ]
                            \o <<1>>)}
                            \union {<<1>>}:
                            FALSE))
                            <= 1)
                      THEN 1
                      ELSE 1)
                        * 1
                        > 1
                      -> "default_OF_MODEL"
                IN
                FALSE
                  -> "default_OF_MODEL"),
              "default_OF_MODEL",
              "default_OF_MODEL",
              "default_OF_MODEL",
              "default_OF_MODEL" } |->
            arg13
        ][
          "default_OF_MODEL"
        ],
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL" }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*
    @type: ((Bool, { field3: Str, field4: <<Set(Int)>> }, Str, ((Str, Str, ({ field5: Int } -> Bool)) => <<MODEL, Set(Int), Set(Int)>>), (Int -> (Str -> Str)), Bool) => Int);
  *)
  LocalOp10(parameter4, parameter5, parameter6, parameter7(_, _, _), parameter8,
  parameter9) ==
    step
  IN
  1)
    <= step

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
  <>([
    [
      (LET (*
        @type: (() => { field12: <<<<Str, Bool, Set({ field10: Bool, field11: Bool, field8: Bool, field9: Str }), Str, Int, Seq(<<MODEL>>), Seq(Bool)>>>> });
      *)
      LocalOp19 ==
        [field12 |->
            <<
              <<
                "", FALSE, { [field8 |-> TRUE,
                    field9 |-> "1",
                    field10 |-> TRUE,
                    field11 |-> TRUE],
                  [field8 |-> FALSE,
                    field9 |-> "2",
                    field10 |-> FALSE,
                    field11 |-> FALSE],
                  [field8 |-> TRUE,
                    field9 |-> "3",
                    field10 |-> TRUE,
                    field11 |-> TRUE] }, "", 1, <<
                  <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>
                >>, <<TRUE, FALSE>>
              >>
            >>]
      IN
      [field12 |->
          <<
            <<
              "", var0, { [field8 |-> TRUE,
                  field9 |-> "1",
                  field10 |-> TRUE,
                  field11 |-> TRUE],
                [field8 |-> FALSE,
                  field9 |-> "2",
                  field10 |-> FALSE,
                  field11 |-> FALSE],
                [field8 |-> TRUE,
                  field9 |-> "3",
                  field10 |-> TRUE,
                  field11 |-> TRUE] }, "", step, <<
                <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>
              >>, <<TRUE, FALSE>>
            >>
          >>])[
        "field12"
      ][
        1
      ] EXCEPT
        ![5] = 1
    ] EXCEPT
      ![6] = <<<<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>>>
  ][
    2
  ])

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
