------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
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
  @type: ((Bool) => Bool);
*)
Act5(actionArg4) == var0' = ""

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in (LET (*@type: (() => Set(Str)); *) LocalOp6 == { "1", "2", "3" } IN
      { "1", "2", "3" })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ (IF FALSE THEN var0' = "" ELSE var0' = "") /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ][FALSE]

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
