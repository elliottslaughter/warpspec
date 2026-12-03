------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(MODEL);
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
Act11 == var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>

(*
  @type: ((((Str, MODEL, Set(Bool)) => Bool)) => Bool);
*)
Act13(actionArg12(_, _, _)) == var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (<<<<<<<<"value1_OF_MODEL">>>>>>, <<<<<<"value2_OF_MODEL">>>>>>>>
        \o <<<<<<<<"value1_OF_MODEL">>>>>>, <<<<<<"value2_OF_MODEL">>>>>>>>)[
        1
      ][
        1
      ][
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (IF IsFiniteSet(((IF (LET (*
            @type: (() => (Set(Bool) -> Bool));
          *)
          LocalOp14 == [ terminalArg15 \in { {TRUE}, {FALSE} } |-> FALSE ]
          IN
          Len(<<"value1_OF_MODEL", "value2_OF_MODEL">>))
            <= 1
          THEN [field2 |-> { [field1 |-> 1], [field1 |-> 2], [field1 |-> 3] }]
          ELSE [field2 |-> { [field1 |-> 1], [field1 |-> 2], [field1 |-> 3] }])[
            "field2"
          ]
            \ { [field1 |-> 1], [field1 |-> 2], [field1 |-> 3] }))
        THEN var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>
        ELSE var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>)
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  ~((IF ~(\E q1 \in { {[field0 |-> TRUE]}, {[field0 |-> FALSE]} }: FALSE)
  THEN [
    terminalArg2 \in
      { [ indexedArg3 \in {"value1_OF_MODEL"} |-> {TRUE} ],
        [ indexedArg4 \in {"value2_OF_MODEL"} |-> {FALSE} ] } |->
      FALSE
  ]
  ELSE [
    terminalArg5 \in
      { [ indexedArg6 \in {"value1_OF_MODEL"} |-> {TRUE} ],
        [ indexedArg7 \in {"value2_OF_MODEL"} |-> {FALSE} ] } |->
      FALSE
  ])
    = [
      terminalArg8 \in
        { [ indexedArg9 \in {"value1_OF_MODEL"} |-> {TRUE} ],
          [ indexedArg10 \in {"value2_OF_MODEL"} |-> {FALSE} ] } |->
        FALSE
    ])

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
