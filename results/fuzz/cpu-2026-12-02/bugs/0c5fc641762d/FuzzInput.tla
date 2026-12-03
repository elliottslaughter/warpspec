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
  @type: (((((Bool -> Bool)) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in DOMAIN ([
        terminalArg3 \in { {[field0 |-> TRUE]}, {[field0 |-> FALSE]} } |->
          FALSE
      ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in {{
            filtered4 \in
              { [field0 |-> FALSE], [field0 |-> FALSE], [field0 |-> FALSE] }:
              FALSE
          }}
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (IF FALSE THEN step ELSE 1) >= step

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
Prop == <>([](\E q5 \in { TRUE, FALSE }: q5) ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
