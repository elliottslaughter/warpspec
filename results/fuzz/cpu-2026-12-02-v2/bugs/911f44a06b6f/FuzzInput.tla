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
  @type: ((((Bool) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (({ field0: Bool }) => Bool);
*)
Act6(actionArg5) == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 \in <<{ "1", "2", "3" }>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ (var0' = "" \/ var0' = "") /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*@type: ((Bool) => Bool); *) Lambda4(parameter3) == parameter3 IN
  Op2(Lambda4))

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
