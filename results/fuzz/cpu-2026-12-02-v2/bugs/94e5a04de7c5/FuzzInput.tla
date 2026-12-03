------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(MODEL);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool) => <<{ field0: <<MODEL>> }>>);
*)
Op2(parameter1) == <<[field0 |-> <<"default_OF_MODEL">>]>>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [field2 |-> <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>]["field2"][
          1
        ],
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" } }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (IF [
          [
            terminalArg3 \in
              { [field3 |-> {{1}}, field4 |-> TRUE, field5 |-> "1"],
                [field3 |-> {{2}}, field4 |-> FALSE, field5 |-> "2"],
                [field3 |-> {{3}}, field4 |-> TRUE, field5 |-> "3"] } |->
              FALSE
          ] EXCEPT
            ![CASE ~FALSE
                -> [field3 |-> { {1}, {2}, {3} },
                  field4 |-> FALSE,
                  field5 |-> ""]] =
              FALSE
        ][
          [field3 |-> { {1}, {2}, {3} }, field4 |-> FALSE, field5 |-> ""]
        ]
        THEN var0' = { "value1_OF_MODEL", "value2_OF_MODEL" }
        ELSE var0' = { "value1_OF_MODEL", "value2_OF_MODEL" })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  Tail(<<
    (IF FALSE
    THEN <<[field1 |-> "value1_OF_MODEL"], [field1 |-> "value2_OF_MODEL"]>>
    ELSE <<[field1 |-> "value1_OF_MODEL"], [field1 |-> "value2_OF_MODEL"]>>), <<
      [field1 |-> "value1_OF_MODEL"], [field1 |-> "value2_OF_MODEL"]
    >>, <<[field1 |-> "value1_OF_MODEL"], [field1 |-> "value2_OF_MODEL"]>>
  >>)
    = <<<<[field1 |-> "value1_OF_MODEL"]>>, <<[field1 |-> "value2_OF_MODEL"]>>>>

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
