------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((Set(Bool)) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { FALSE, FALSE, FALSE, FALSE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {
        ([ terminalArg7 \in { 1, 2, 3 } |-> { TRUE, FALSE } ]):
          mapped5 \in { TRUE, FALSE },
          mapped6 \in { [field0 |-> TRUE], [field0 |-> FALSE] }
      }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ terminalArg3 \in { TRUE, FALSE } |-> step ][var0] - 1 > step

(*
  @type: (() => Bool);
*)
Fairness == WF_var0(FALSE)

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  (LET (*@type: ((Set(Bool)) => Bool); *) Lambda9(parameter8) == var0 IN
  Op2(Lambda9))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
