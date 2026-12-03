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
Act2 == var0' = [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init == var0 = <<[ terminalArg4 \in { TRUE, FALSE } |-> FALSE ]>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in {
        filtered6 \in
          { "value1_OF_MODEL", "value2_OF_MODEL" }
            \ { "value1_OF_MODEL", "value2_OF_MODEL" }:
          FALSE
      }:
        step < 5
          /\ var0' = [ terminalArg7 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (LET (*@type: (() => Int); *) LocalOp1 == step IN 1) < step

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
