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
  @type: ((<<Bool>>) => Bool);
*)
Act5(actionArg4) == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 = [field0 |-> ""]["field0"] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in {
        ([ terminalArg8 \in { 1, 2, 3 } |-> { TRUE, FALSE } ]):
          mapped7 \in { TRUE, FALSE }
      }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ terminalArg3 \in { <<TRUE>>, <<FALSE>> } |-> FALSE ][<<FALSE>>]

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
