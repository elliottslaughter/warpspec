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
  @type: ((Bool) => Bool);
*)
Act6(actionArg5) == var0' = [ terminalArg7 \in { TRUE, FALSE } |-> actionArg5 ]

(*
  @type: (() => Bool);
*)
Init ==
  var0 = [field0 |-> [ terminalArg8 \in { TRUE, FALSE } |-> FALSE ]]["field0"]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam9 \in { <<[field1 |-> [field2 |-> 1]]>>,
        <<[field1 |-> [field2 |-> 2]]>>,
        <<[field1 |-> [field2 |-> 3]]>> }:
        step < 5
          /\ var0' = [ terminalArg10 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: ((Bool) => Bool); *) LocalOp4(parameter3) == FALSE IN FALSE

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
Prop == []({ TRUE, FALSE } \subseteq { TRUE, FALSE })

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
