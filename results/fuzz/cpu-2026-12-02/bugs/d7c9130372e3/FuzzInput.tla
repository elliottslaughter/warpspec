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
Init ==
  var0 = [ terminalArg2 \in { TRUE, FALSE } |-> { TRUE, FALSE } ][FALSE]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in {<<"default_OF_MODEL">>[1]}:
        step < 5 /\ var0' = { TRUE, FALSE } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (LET (*@type: (() => Int); *) LocalOp1 == step IN 1) > step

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
