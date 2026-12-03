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
Act6 ==
  IF (\E q7 \in [field1 |-> "", field2 |-> { TRUE, FALSE }]["field2"]: q7)
  THEN var0' = 1
  ELSE var0' = 1

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*
        @type: (() => Seq(Set(Str)));
      *)
      LocalOp8 ==
        CHOOSE bound9 \in { <<{"1"}>>, <<{"2"}>>, <<{"3"}>> }
          \union { <<{"1"}>>, <<{"2"}>>, <<{"3"}>> }:
          FALSE
      IN
      Len(<<{"1"}, {"2"}, {"3"}>>))
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam10 \in [(SUBSET {(IF \A q11 \in {[
        [
          terminalArg12 \in
            { [field3 |-> 1, field4 |-> 1, field5 |-> TRUE],
              [field3 |-> 2, field4 |-> 2, field5 |-> FALSE],
              [field3 |-> 3, field4 |-> 3, field5 |-> TRUE] } |->
            "default_OF_MODEL"
        ] EXCEPT
          ![[field6 |-> [field3 |-> var0, field4 |-> 1, field5 |-> FALSE]][
            "field6"
          ]] =
            "default_OF_MODEL"
      ]}:
        FALSE
      THEN ""
      ELSE "")})
        -> { {"1"}, {"2"}, {"3"} }]:
        step < 5 /\ var0' = 1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (IF (CASE TRUE
      -> {
        ([ terminalArg2 \in { "1", "2", "3" } |-> { {"1"}, {"2"}, {"3"} } ]):
          mapped1 \in { TRUE, FALSE }
      })
    \subseteq { [ indexedArg3 \in {"1"} |-> {{"1"}} ],
      [ indexedArg4 \in {"2"} |-> {{"2"}} ],
      [ indexedArg5 \in {"3"} |-> {{"3"}} ] }
  THEN [field0 |-> FALSE]
  ELSE [field0 |-> FALSE])[
    "field0"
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
