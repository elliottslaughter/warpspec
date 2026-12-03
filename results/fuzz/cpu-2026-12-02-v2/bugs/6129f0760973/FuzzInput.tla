------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Set(Bool) };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str, Bool) => Bool);
*)
Op3(parameter1, parameter2) == parameter2

(*
  @type: (() => Bool);
*)
Init == var0 = <<[field0 |-> { TRUE, FALSE }]>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { ((LET (*
          @type: ((Bool) => Seq(Int));
        *)
        LocalOp7(parameter6) == <<1, 2, 3>>
        IN
        Head(<<1, 2, 3>>))),
        1,
        1,
        1,
        1,
        1,
        1 }:
        step < 5 /\ var0' = [field0 |-> { TRUE, FALSE }] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q4 \in { [field1 |-> ""], [field1 |-> ""], [field1 |-> ""] }: FALSE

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
