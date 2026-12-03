------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: (Int -> Int);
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
      = (IF [
        [
          terminalArg2 \in
            { [field2 |-> "value1_OF_MODEL"], [field2 |-> "value2_OF_MODEL"] } |->
            1
        ] EXCEPT
          ![[field2 |-> "default_OF_MODEL"]] = 1
      ]
        = [
          terminalArg3 \in
            { [field2 |-> "value1_OF_MODEL"], [field2 |-> "value2_OF_MODEL"] } |->
            1
        ]
      THEN "default_OF_MODEL"
      ELSE "default_OF_MODEL")
    /\ var1 = [ terminalArg4 \in { 1, 2, 3 } |-> 1 ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { <<
          <<
            [field3 |-> { 1, 2, 3 }], "", [
              terminalArg6 \in { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} } |->
                <<1, 2, 3>>
            ]
          >>
        >>[
          1
        ][
          1
        ][
          "field3"
        ],
        { 1, 2, 3 } }
        \intersect { {1}, {2}, {3} }:
        step < 5
          /\ var0' = "default_OF_MODEL"
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  step
    >= Head((Tail([field1 |-> [field0 |-> <<1, 2, 3>>]]["field1"]["field0"])))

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
  {[
    [ terminalArg7 \in { TRUE, FALSE } |-> { 1, 2, 3 } ] EXCEPT
      ![step < Len(<<TRUE, FALSE>>)] = { 1, 2, 3 }
  ]}
    /= { [ indexedArg8 \in {TRUE} |-> {1} ],
      [ indexedArg9 \in {FALSE} |-> {2} ],
      [ indexedArg10 \in {TRUE} |-> {3} ] }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
