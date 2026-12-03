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
Init == var0 \in { (FALSE): mapped4 \in { TRUE, FALSE } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in UNION ({ { var0, FALSE, var0 },
            { TRUE, FALSE },
            { TRUE, FALSE },
            { TRUE, FALSE },
            { TRUE, FALSE } })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ terminalArg3 \in { TRUE, FALSE } |-> step ][var0] - 1 > step

(*
  @type: (() => Bool);
*)
Fairness == WF_FALSE(var0)

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  (LET (*@type: ((Set(Bool)) => Bool); *) Lambda6(parameter5) == FALSE IN
  Op2(Lambda6))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
