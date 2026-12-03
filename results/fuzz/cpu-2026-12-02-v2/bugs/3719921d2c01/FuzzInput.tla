------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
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
Init == var0 = "default_OF_MODEL" /\ var1 \in { 1, 2, 3 } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (LET (*
          @type: (() => { field1: Bool });
        *)
        LocalOp6 ==
          [
            (LET (*
              @type: ((Bool, Int) => { field1: Bool });
            *)
            LocalOp9(parameter7, parameter8) == [field1 |-> parameter7]
            IN
            LET (*@type: (() => MODEL); *) LocalOp10 == "model11_OF_MODEL" IN
            LET (*
              @type: (() => Set(<<<<MODEL>>>>));
            *)
            LocalOp12 ==
              IF var1
                < -(IF \E q13 \in {
                  ([field2 |-> { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} }]):
                    mapped14 \in
                      { var0,
                        var0,
                        var0,
                        (CHOOSE bound15 \in { "default_OF_MODEL",
                          var0,
                          "default_OF_MODEL" }:
                          FALSE) }
                }:
                  FALSE
                THEN var1
                ELSE 1)
              THEN { <<<<"value1_OF_MODEL">>>>, <<<<"value2_OF_MODEL">>>> }
              ELSE { <<<<"value1_OF_MODEL">>>>, <<<<"value2_OF_MODEL">>>> }
            IN
            [field1 |-> FALSE]) EXCEPT
              !["field1"] = FALSE
          ]
        IN
        [field1 |-> FALSE])[
          "field1"
        ]
        /\ var0' = var0
        /\ var1' \in {var1}
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [
    (IF (LET (*
      @type: ((Str, ((Set(Int), <<Bool>>, <<Int>>, Str) => Int), Bool) => Str);
    *)
    LocalOp5(parameter2, parameter3(_, _, _, _), parameter4) == parameter2
    IN
    "")
      \notin { "1", "2", "3" }
    THEN <<[field0 |-> <<1, 2, 3>>], <<<<"1">>, <<"2">>, <<"3">>>>>>
    ELSE <<[field0 |-> <<1, 2, 3>>], <<<<"1">>, <<"2">>, <<"3">>>>>>) EXCEPT
      ![2] = <<<<"1">>, <<"2">>, <<"3">>>>
  ][
    1
  ][
    "field0"
  ][
    var1
  ]
    < step

(*
  @type: (() => Bool);
*)
Fairness ==
  SF_(CASE [ terminalArg16 \in { 1, 2, 3 } |-> FALSE ][
      ((CASE {<<[field3 |-> FALSE], <<FALSE>>>>[1]}
          \union { [field3 |-> TRUE], [field3 |-> FALSE] }
          \subseteq { [field3 |-> TRUE], [field3 |-> FALSE] }
          -> step)
        - 1)
    ]
      \notin { TRUE, FALSE }
      -> <<{ TRUE, FALSE }, <<"">>>>)((~(<<(step' = var1)>>_(""))))

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
