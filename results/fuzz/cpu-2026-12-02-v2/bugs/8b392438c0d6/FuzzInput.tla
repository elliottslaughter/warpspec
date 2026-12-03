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
  @type: (({ field0: Bool }) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act4 == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 = <<"1", "2", "3">>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { ((LET (*@type: (() => Int); *) LocalOp6 == 1 IN 1) * 1),
        1,
        1,
        1,
        1,
        1,
        1 }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \E q3 \in { [field1 |-> <<{TRUE}>>], [field1 |-> <<{FALSE}>>] }: FALSE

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
Prop == []([](<<FALSE>>[1]))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
