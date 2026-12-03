------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: (Bool -> Bool);
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((MODEL) => Int);
*)
Op3(parameter2) == 1

(*
  @type: ((MODEL, Seq(<<<<Bool>>>>)) => Bool);
*)
Act7(actionArg5, actionArg6) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 = TRUE
    /\ var1
      = (LET (*
        @type: (() => (Bool -> Bool));
      *)
      LocalOp8 == [ terminalArg9 \in { TRUE, FALSE } |-> FALSE ]
      IN
      [ terminalArg10 \in { TRUE, FALSE } |-> FALSE ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam11 \in {(CHOOSE bound12 \in { { {TRUE}, {FALSE} },
        { {TRUE}, {FALSE} },
        { {TRUE}, {FALSE} },
        { {TRUE}, {FALSE} } }
        \ { {{TRUE}}, {{FALSE}} }:
        var0)}:
        step < 5
          /\ var0' = FALSE
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (CHOOSE bound4 \in { (step > 1), var0, FALSE, var0, FALSE, var0, FALSE }:
      bound4)

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
