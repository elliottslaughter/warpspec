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
Init == var0 \in <<{TRUE}, {FALSE}>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in ({ "value1_OF_MODEL", "value2_OF_MODEL" }
        \ { "value1_OF_MODEL", "value2_OF_MODEL" })
        \union { "value1_OF_MODEL", "value2_OF_MODEL" }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == { TRUE, FALSE } \in { {TRUE}, {FALSE} }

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
