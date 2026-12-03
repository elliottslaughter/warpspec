------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Set(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (({ field0: Int }) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (({ field1: Bool, field2: Int }) => Bool);
*)
Act4(actionArg3) == var0' = { {TRUE}, {FALSE} }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = DOMAIN ([ terminalArg5 \in { {TRUE}, {FALSE} } |-> FALSE ])
        \ { {TRUE}, {FALSE} }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in { (LET (*
          @type: (() => <<Str>>);
        *)
        LocalOp7 == <<"">>
        IN
        "default_OF_MODEL"),
        "default_OF_MODEL" }:
        step < 5 /\ var0' = { {TRUE}, {FALSE} } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
