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
  @type: ((Str) => Bool);
*)
Act2(actionArg1) == var0' = [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [ terminalArg4 \in { TRUE, FALSE } |-> FALSE ],
        [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ],
        [ terminalArg6 \in { TRUE, FALSE } |-> FALSE ] }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in { [field0 |->
            [field1 |-> [field2 |-> "1", field3 |-> 1]]],
        [field0 |-> [field1 |-> [field2 |-> "2", field3 |-> 2]]],
        [field0 |-> [field1 |-> [field2 |-> "3", field3 |-> 3]]] }:
        step < 5
          /\ var0' = [ terminalArg8 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == { TRUE, FALSE } \subseteq { TRUE, FALSE } <=> FALSE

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
