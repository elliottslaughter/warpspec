------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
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
Init == var0 \in {(1 ^ 1)} /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { ([
              terminalArg5 \in
                { [field1 |-> "1"], [field1 |-> "2"], [field1 |-> "3"] } |->
                [field0 |-> var0]
            ][
              [field1 |-> ""]
            ][
              "field0"
            ]
              % 1),
            var0,
            1 }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  {
    ([
      terminalArg2 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
        <<"value1_OF_MODEL", "value2_OF_MODEL">>
    ]):
      mapped1 \in { <<<<TRUE>>>>, <<<<FALSE>>>> }
  }
    \in { {[ indexedArg3 \in {"value1_OF_MODEL"} |-> <<"value1_OF_MODEL">> ]},
      {[ indexedArg4 \in {"value2_OF_MODEL"} |-> <<"value2_OF_MODEL">> ]} }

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
  { (IF FALSE => FALSE THEN { "1", "2", "3" } ELSE { "1", "2", "3" }),
      { "1", "2", "3" },
      { "1", "2", "3" },
      { "1", "2", "3" } }
      \subseteq { {"1"}, {"2"}, {"3"} }
    => FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
