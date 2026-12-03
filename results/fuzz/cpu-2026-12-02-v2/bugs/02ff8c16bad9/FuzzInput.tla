------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: Bool });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Str);
*)
Op1 == CHOOSE bound2 \in { "1", "2", "3" }: FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in SUBSET ([
        terminalArg3 \in { TRUE, FALSE } |->
          { [field0 |-> TRUE], [field0 |-> FALSE] }
      ][
        FALSE
      ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = {
            filtered4 \in
              { [field0 |-> FALSE], [field0 |-> FALSE], [field0 |-> FALSE] }:
              FALSE
          }
            \union var0
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (IF FALSE /= FALSE THEN step ELSE 1) > step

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
  [
    (Head(<<<<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>>>>[1])) EXCEPT
      !["field0"] = FALSE
  ][
    "field0"
  ]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
