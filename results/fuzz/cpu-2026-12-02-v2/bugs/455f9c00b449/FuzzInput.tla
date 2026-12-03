------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> { field1: Str }), field2: Bool };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str, Seq(Str)) => Set(Str));
*)
Op3(parameter1, parameter2) == {(IF FALSE THEN parameter1 ELSE "")}

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [field11 |->
          <<
            {[field0 |-> [ indexedArg5 \in {TRUE} |-> [field1 |-> "1"] ],
              field2 |-> TRUE]}, {[field0 |->
                [ indexedArg6 \in {FALSE} |-> [field1 |-> "2"] ],
              field2 |-> FALSE]}, {[field0 |->
                [ indexedArg7 \in {TRUE} |-> [field1 |-> "3"] ],
              field2 |-> TRUE]}
          >>,
        field12 |-> "",
        field13 |-> <<{TRUE}, {FALSE}>>][
        "field11"
      ][
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam8 \in { (IF FALSE
        THEN [
          (CHOOSE bound9 \in {(LET (*
            @type: ((Seq(MODEL)) => { field14: MODEL, field15: Int, field16: Seq(Str) });
          *)
          LocalOp11(parameter10) ==
            [field14 |-> "default_OF_MODEL",
              field15 |-> 1,
              field16 |-> <<"1", "2", "3">>]
          IN
          [field14 |-> "default_OF_MODEL",
            field15 |-> 1,
            field16 |-> <<"1", "2", "3">>])}:
            FALSE)[
            "field16"
          ] EXCEPT
            ![1] = ""
        ]
        ELSE <<"1", "2", "3">>)[
          1
        ],
        "",
        "" }
        \union { "1", "2", "3" }:
        step < 5
          /\ var0'
            = [field0 |->
                [
                  terminalArg12 \in { TRUE, FALSE } |->
                    [field1 |-> actionParam8]
                ],
              field2 |-> FALSE]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [field9 |-> var0,
    field10 |->
      [field3 |-> "",
        field4 |-> [ terminalArg4 \in { 1, 2, 3 } |-> "default_OF_MODEL" ],
        field5 |-> "default_OF_MODEL",
        field6 |-> "default_OF_MODEL",
        field7 |-> step,
        field8 |-> <<"1", "2", "3">>]][
    "field9"
  ][
    "field2"
  ]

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
  []Head(<<
    ({}
      \subseteq (LET (*
        @type: ((Int, (Bool -> MODEL)) => Seq(Set(Bool)));
      *)
      LocalOp15(parameter13, parameter14) == <<{TRUE}, {FALSE}>>
      IN
      Head(<<{TRUE}, {FALSE}>>))), FALSE, FALSE, FALSE
  >>)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
