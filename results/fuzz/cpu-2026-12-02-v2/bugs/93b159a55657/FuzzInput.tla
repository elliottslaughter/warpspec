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
  @type: (() => Bool);
*)
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in { [ indexedArg2 \in {TRUE} |-> TRUE ],
        [ indexedArg3 \in {FALSE} |-> FALSE ] }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<var0>>[1]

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
Prop == "default_OF_MODEL" \in { "value1_OF_MODEL", "value2_OF_MODEL" }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
