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
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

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
  ((\E actionParam7 \in { [ indexedArg8 \in {<<<<1>>>>} |-> TRUE ],
        [ indexedArg9 \in {<<<<2>>>>} |-> FALSE ],
        [ indexedArg10 \in {<<<<3>>>>} |-> TRUE ] }:
        step < 5
          /\ var0' = [ terminalArg11 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \E q3 \in { "1", "2", "3" }: FALSE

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
Prop == step >= step

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
