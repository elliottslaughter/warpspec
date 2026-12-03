------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: { field1: Bool } };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str, Set(Bool)) => Bool);
*)
Act4(actionArg2, actionArg3) == var0' = [field0 |-> [field1 |-> FALSE]]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {}
        \union { [field0 |-> [field1 |-> TRUE]], [field0 |-> [field1 |-> FALSE]]
        }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in {
        filtered6 \in
          { <<
              [
                indexedArg7 \in {[ indexedArg8 \in {"value1_OF_MODEL"} |-> 1 ]} |->
                  "value1_OF_MODEL"
              ]
            >>,
            <<
              [
                indexedArg9 \in {[ indexedArg10 \in {"value2_OF_MODEL"} |-> 2 ]} |->
                  "value2_OF_MODEL"
              ]
            >>,
            <<
              [
                indexedArg11 \in
                  {[ indexedArg12 \in {"value3_OF_MODEL"} |-> 3 ]} |->
                  "value3_OF_MODEL"
              ]
            >> }:
          FALSE
      }
        \intersect { <<
            [
              indexedArg13 \in {[ indexedArg14 \in {"value1_OF_MODEL"} |-> 1 ]} |->
                "value1_OF_MODEL"
            ]
          >>,
          <<
            [
              indexedArg15 \in {[ indexedArg16 \in {"value2_OF_MODEL"} |-> 2 ]} |->
                "value2_OF_MODEL"
            ]
          >>,
          <<
            [
              indexedArg17 \in {[ indexedArg18 \in {"value3_OF_MODEL"} |-> 3 ]} |->
                "value3_OF_MODEL"
            ]
          >> }:
        step < 5 /\ var0' = [field0 |-> [field1 |-> FALSE]] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: (() => Bool); *) LocalOp1 == FALSE <=> FALSE IN FALSE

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
