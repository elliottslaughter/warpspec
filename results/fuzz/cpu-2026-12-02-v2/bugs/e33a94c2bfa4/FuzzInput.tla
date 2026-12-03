------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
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
      = (Head((IF (LET (*
        @type: (() => MODEL);
      *)
      LocalOp8 == "default_OF_MODEL"
      IN
      "default_OF_MODEL")
        = "default_OF_MODEL"
      THEN <<
        [field3 |-> "1", field4 |-> "value1_OF_MODEL"], [field3 |-> "2",
          field4 |-> "value2_OF_MODEL"], [field3 |-> "3",
          field4 |-> "value3_OF_MODEL"]
      >>
      ELSE <<
        [field3 |-> "1", field4 |-> "value1_OF_MODEL"], [field3 |-> "2",
          field4 |-> "value2_OF_MODEL"], [field3 |-> "3",
          field4 |-> "value3_OF_MODEL"]
      >>)))[
        "field3"
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in <<
            <<[ terminalArg9 \in { "1", "2", "3" } |-> { "1", "2", "3" } ]>>, FALSE,
            <<
              <<1, 2, 3>>, [
                terminalArg10 \in { "1", "2", "3" } |->
                  "default_OF_MODEL"
              ], FALSE, [field5 |-> "default_OF_MODEL"], "default_OF_MODEL", [field6 |->
                  1,
                field7 |-> "default_OF_MODEL",
                field8 |-> 1,
                field9 |-> FALSE]
            >>
          >>[
            1
          ][
            1
          ][
            var0
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [
    arg1 \in
      {
        filtered2 \in
          { (LET (*
              @type: ((Int) => MODEL);
            *)
            LocalOp4(parameter3) == "default_OF_MODEL"
            IN
            "default_OF_MODEL"),
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL" }:
          FALSE
      } |->
      [field0 |-> [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ],
        field1 |-> [field2 |-> FALSE]]
  ]
    = [
      terminalArg6 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
        [field0 |-> [ terminalArg7 \in { TRUE, FALSE } |-> FALSE ],
          field1 |-> [field2 |-> FALSE]]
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
  (<>([](<>TRUE))
    ~> ((\A q11 \in DOMAIN (LET (*
      @type: (() => (MODEL -> Bool));
    *)
    LocalOp12 ==
      IF FALSE
      THEN [
        terminalArg13 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
          FALSE
      ]
      ELSE [
        terminalArg14 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
          FALSE
      ]
    IN
    [ terminalArg15 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |-> FALSE ]):
      FALSE)
      ~> FALSE))
    ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
