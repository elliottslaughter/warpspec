------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Bool -> Bool);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((Bool) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: ((Set(Set(Bool))) => Bool);
*)
Act5(actionArg4) == var0' = [ terminalArg6 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = <<
        [ indexedArg7 \in {TRUE} |-> TRUE ], [
          indexedArg8 \in {FALSE} |->
            FALSE
        ]
      >>[
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam9 \in { {[
          indexedArg10 \in {[field0 |-> TRUE, field1 |-> 1]} |->
            1
        ]},
        {[ indexedArg11 \in {[field0 |-> FALSE, field1 |-> 2]} |-> 2 ]},
        {[ indexedArg12 \in {[field0 |-> TRUE, field1 |-> 3]} |-> 3 ]} }:
        step < 5
          /\ var0' = [ terminalArg13 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == CHOOSE bound3 \in BOOLEAN: bound3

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
