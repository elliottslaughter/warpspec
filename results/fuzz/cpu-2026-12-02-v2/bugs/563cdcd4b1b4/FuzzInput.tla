------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Bool };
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
Act1 == var0' = [field0 |-> FALSE]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [
        terminalArg2 \in { TRUE, FALSE } |->
          { [field0 |-> TRUE], [field0 |-> FALSE] }
      ][
        FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = [field0 |-> FALSE = FALSE] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (~FALSE => FALSE)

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
Prop ==
  (IF Head([ <<TRUE, FALSE>> EXCEPT ![step] = FALSE ]) THEN FALSE ELSE FALSE)
    ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
