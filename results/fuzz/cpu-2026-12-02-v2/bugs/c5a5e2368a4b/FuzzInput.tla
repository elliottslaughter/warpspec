------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: { field1: MODEL } };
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
  var0 = <<[field0 |-> [field1 |-> "default_OF_MODEL"]], 1>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { ({ <<
            [ indexedArg3 \in {1} |-> "1" ], [
              indexedArg4 \in {"value1_OF_MODEL"} |->
                "1"
            ]
          >>,
          <<
            [ indexedArg5 \in {2} |-> "2" ], [
              indexedArg6 \in {"value2_OF_MODEL"} |->
                "2"
            ]
          >>,
          <<
            [ indexedArg7 \in {3} |-> "3" ], [
              indexedArg8 \in {"value3_OF_MODEL"} |->
                "3"
            ]
          >> }
          \union { <<
              [ indexedArg9 \in {1} |-> "1" ], [
                indexedArg10 \in {"value1_OF_MODEL"} |->
                  "1"
              ]
            >>,
            <<
              [ indexedArg11 \in {2} |-> "2" ], [
                indexedArg12 \in {"value2_OF_MODEL"} |->
                  "2"
              ]
            >>,
            <<
              [ indexedArg13 \in {3} |-> "3" ], [
                indexedArg14 \in {"value3_OF_MODEL"} |->
                  "3"
              ]
            >> }),
        { <<
            [ indexedArg15 \in {1} |-> "1" ], [
              indexedArg16 \in {"value1_OF_MODEL"} |->
                "1"
            ]
          >>,
          <<
            [ indexedArg17 \in {2} |-> "2" ], [
              indexedArg18 \in {"value2_OF_MODEL"} |->
                "2"
            ]
          >>,
          <<
            [ indexedArg19 \in {3} |-> "3" ], [
              indexedArg20 \in {"value3_OF_MODEL"} |->
                "3"
            ]
          >> },
        { <<
            [ indexedArg21 \in {1} |-> "1" ], [
              indexedArg22 \in {"value1_OF_MODEL"} |->
                "1"
            ]
          >>,
          <<
            [ indexedArg23 \in {2} |-> "2" ], [
              indexedArg24 \in {"value2_OF_MODEL"} |->
                "2"
            ]
          >>,
          <<
            [ indexedArg25 \in {3} |-> "3" ], [
              indexedArg26 \in {"value3_OF_MODEL"} |->
                "3"
            ]
          >> },
        { <<
            [ indexedArg27 \in {1} |-> "1" ], [
              indexedArg28 \in {"value1_OF_MODEL"} |->
                "1"
            ]
          >>,
          <<
            [ indexedArg29 \in {2} |-> "2" ], [
              indexedArg30 \in {"value2_OF_MODEL"} |->
                "2"
            ]
          >>,
          <<
            [ indexedArg31 \in {3} |-> "3" ], [
              indexedArg32 \in {"value3_OF_MODEL"} |->
                "3"
            ]
          >> } }:
        step < 5
          /\ var0' = [field0 |-> [field1 |-> "default_OF_MODEL"]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (CHOOSE bound1 \in { (Head(<<TRUE, FALSE>>)),
    FALSE,
    FALSE,
    FALSE,
    FALSE,
    FALSE,
    FALSE }:
    bound1)
    => FALSE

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
  <>((\A q33 \in { [field2 |->
        [ indexedArg34 \in {[field3 |-> "1", field4 |-> TRUE]} |-> TRUE ]],
    [field2 |->
        [ indexedArg35 \in {[field3 |-> "2", field4 |-> FALSE]} |-> FALSE ]],
    [field2 |->
        [ indexedArg36 \in {[field3 |-> "3", field4 |-> TRUE]} |-> TRUE ]] }:
    FALSE)
    ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
