------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<<<Bool>>>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<MODEL>>) => Bool);
*)
Act2(actionArg1) == var0' = <<<<FALSE>>>>

(*
  @type: (() => Bool);
*)
Init == var0 = <<<<<<FALSE>>>>>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { var0,
            var0,
            <<<<FALSE>>>>,
            var0,
            <<<<FALSE>>>>,
            var0,
            <<<<FALSE>>>> }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [field0 |-> "", field1 |-> ""] /= [field0 |-> "", field1 |-> ""]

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
Prop == []([](<<[field2 |-> TRUE], [field2 |-> FALSE]>>[step]["field2"]))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
