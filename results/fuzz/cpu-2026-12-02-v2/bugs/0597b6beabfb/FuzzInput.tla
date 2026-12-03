------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Bool);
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
Act1 == var0' = { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { { TRUE, FALSE }, { TRUE, FALSE }, { TRUE, FALSE } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { [ terminalArg3 \in { <<1>>, <<2>>, <<3>> } |-> FALSE ],
        [ terminalArg4 \in { <<1>>, <<2>>, <<3>> } |-> FALSE ],
        [ terminalArg5 \in { <<1>>, <<2>>, <<3>> } |-> FALSE ],
        [ terminalArg6 \in { <<1>>, <<2>>, <<3>> } |-> FALSE ] }:
        step < 5 /\ var0' = { TRUE, FALSE } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == Head((Append(<<FALSE, FALSE, FALSE>>, FALSE)))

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
  [field0 |-> FALSE, field1 |-> step, field2 |-> "", field3 |-> FALSE]["field0"]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
