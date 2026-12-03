------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: Set(Bool) });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (({ field1: { field2: Set(Bool) } }) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act3 == var0' = { [field0 |-> {TRUE}], [field0 |-> {FALSE}] }

(*
  @type: (() => Bool);
*)
Act4 == var0' = { [field0 |-> {TRUE}], [field0 |-> {FALSE}] }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in DOMAIN ([
        terminalArg5 \in { {[field0 |-> {TRUE}]}, {[field0 |-> {FALSE}]} } |->
          [
            terminalArg6 \in { [field4 |-> TRUE], [field4 |-> FALSE] } |->
              FALSE
          ]
      ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (Act4
          \/ var0'
            = { (IF FALSE
              THEN [field0 |-> { TRUE, FALSE }]
              ELSE [field0 |-> { TRUE, FALSE }]),
              [field0 |-> { TRUE, FALSE }] })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<[field3 |-> FALSE], "">>[1]["field3"]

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
Prop == <>(ENABLED FALSE ~> ([]FALSE ~> FALSE))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
