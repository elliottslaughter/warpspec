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
  @type: ((<<Int>>) => Bool);
*)
Act2(actionArg1) ==
  var0'
      \in { (-2147483649
          < (CASE var0 -> <<[field0 |-> 1], [field0 |-> 2], [field0 |-> 3]>>)[1][
            "field0"
          ]),
        var0,
        FALSE,
        var0,
        FALSE }
    \/ var0' = FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in (IF ~(<<
        1, <<
          <<TRUE, FALSE>>, [field1 |-> "default_OF_MODEL", field2 |-> ""], "default_OF_MODEL"
        >>
      >>[
        1
      ]
        > 1)
      THEN { TRUE, FALSE }
      ELSE { TRUE, FALSE })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in {
        filtered4 \in
          {(IF (CHOOSE bound5 \in { [field9 |->
                [field3 |-> <<"default_OF_MODEL", "">>,
                  field4 |-> "",
                  field5 |-> <<"">>,
                  field6 |-> ""],
              field10 |-> [field7 |-> <<"">>],
              field11 |-> 1,
              field12 |->
                [
                  terminalArg6 \in { <<TRUE>>, <<FALSE>> } |->
                    [field8 |-> FALSE]
                ],
              field13 |-> <<1>>],
            [field9 |->
                [field3 |-> <<"default_OF_MODEL", "">>,
                  field4 |-> "",
                  field5 |-> <<"">>,
                  field6 |-> ""],
              field10 |-> [field7 |-> <<"">>],
              field11 |-> 1,
              field12 |->
                [
                  terminalArg7 \in { <<TRUE>>, <<FALSE>> } |->
                    [field8 |-> var0]
                ],
              field13 |-> <<1>>],
            [field9 |->
                [field3 |-> <<"default_OF_MODEL", "">>,
                  field4 |-> "",
                  field5 |-> <<"">>,
                  field6 |-> ""],
              field10 |-> [field7 |-> <<"">>],
              field11 |-> 1,
              field12 |->
                [
                  terminalArg8 \in { <<TRUE>>, <<FALSE>> } |->
                    [field8 |-> FALSE]
                ],
              field13 |-> <<1>>] }:
            var0)[
            "field13"
          ][
            1
          ]
            + 1
            <= 1
          THEN { <<1>>, <<2>>, <<3>> }
          ELSE { <<1>>, <<2>>, <<3>> })}:
          FALSE
      }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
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
