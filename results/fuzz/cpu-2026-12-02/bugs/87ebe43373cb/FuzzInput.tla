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
  @type: (((Bool -> Bool)) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act3 == var0' = [ terminalArg4 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ],
        [ terminalArg6 \in { TRUE, FALSE } |-> FALSE ],
        [ terminalArg7 \in { TRUE, FALSE } |-> FALSE ] }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam8 \in { (CHOOSE bound9 \in { TRUE, FALSE }: bound9),
        FALSE,
        FALSE,
        FALSE,
        FALSE }:
        step < 5
          /\ var0' = [ terminalArg10 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step <= 1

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
  ((LET (*@type: (() => Bool); *) LocalOp11 == FALSE IN FALSE) ~> FALSE)
    ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
