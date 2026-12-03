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
  @type: (() => Bool);
*)
Init ==
  var0
      = [
        [ terminalArg1 \in { TRUE, FALSE } |-> FALSE ] EXCEPT
          ![FALSE] = FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in [
        terminalArg3 \in { <<<<TRUE>>>>, <<<<FALSE>>>> } |->
          { TRUE, FALSE }
      ][
        <<<<FALSE>>>>
      ]:
        step < 5
          /\ var0' = [ terminalArg4 \in { TRUE, FALSE } |-> actionParam2 ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step >= 1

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
Prop == Cardinality({ 1, 2, 3 }) % step < 1

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
