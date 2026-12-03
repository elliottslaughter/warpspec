------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Seq(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (({ field2: Str, field3: Bool }) => Bool);
*)
Act3(actionArg2) == var0' = <<<<TRUE>>, <<FALSE>>>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in [field4 |-> { <<<<TRUE>>>>, <<<<FALSE>>>> }]["field4"] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { [ <<>> EXCEPT ![1] = <<TRUE, FALSE>> ],
            <<<<TRUE>>, <<FALSE>>>>,
            var0 }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \A q1 \in { [field0 |-> {[field1 |-> "1"]}],
    [field0 |-> {[field1 |-> "2"]}],
    [field0 |-> {[field1 |-> "3"]}] }:
    FALSE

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
Prop == <<FALSE, FALSE, step, 1, FALSE>>[1]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
