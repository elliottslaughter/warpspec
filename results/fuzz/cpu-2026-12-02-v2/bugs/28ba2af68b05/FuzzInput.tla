------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
  *)
  var0

VARIABLE
  (*
    @type: MODEL;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((MODEL, Seq((Str -> Bool))) => Bool);
*)
Op4(parameter2, parameter3) == FALSE

(*
  @type: (((Str -> Seq(<<Str>>))) => Bool);
*)
Act6(actionArg5) == var1' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { (Cardinality({ [field2 |-> TRUE], [field2 |-> FALSE] })), 1 }
    /\ var1 = "default_OF_MODEL"
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in { <<
          [field3 |-> <<1, "1", TRUE>>], [
            indexedArg8 \in {<<1, "value1_OF_MODEL", TRUE>>} |->
              TRUE
          ]
        >>,
        <<
          [field3 |-> <<2, "2", FALSE>>], [
            indexedArg9 \in {<<2, "value2_OF_MODEL", FALSE>>} |->
              FALSE
          ]
        >>,
        <<
          [field3 |-> <<3, "3", TRUE>>], [
            indexedArg10 \in {<<3, "value3_OF_MODEL", TRUE>>} |->
              TRUE
          ]
        >> }:
        step < 5
          /\ var0' = 1
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [field0 |-> { <<"1">>, <<"2">>, <<"3">> }, field1 |-> ""]
      /= [field0 |-> { <<"1">>, <<"2">>, <<"3">> }, field1 |-> ""]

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
