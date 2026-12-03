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
  @type: ((Seq(Bool)) => Bool);
*)
Act4(actionArg3) == var0' = [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = <<
        [ indexedArg6 \in {TRUE} |-> TRUE ], [
          indexedArg7 \in {FALSE} |->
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
  ((\E actionParam8 \in { <<1>>, <<1>>, <<1>>, <<1>>, <<1>>, <<1>> }:
        step < 5
          /\ var0' = [ terminalArg9 \in { TRUE, FALSE } |-> FALSE ]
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
