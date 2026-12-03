------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<(Bool -> Bool)>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => ({ field0: Bool } -> Bool));
*)
Op1 == [ terminalArg2 \in { [field0 |-> TRUE], [field0 |-> FALSE] } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Act4 == var0' = <<[ terminalArg5 \in { TRUE, FALSE } |-> FALSE ]>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 = <<<<[ terminalArg6 \in { TRUE, FALSE } |-> FALSE ]>>>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { (IF FALSE
            THEN <<[ terminalArg7 \in { TRUE, FALSE } |-> FALSE ]>>
            ELSE var0),
            <<[ terminalArg8 \in { TRUE, FALSE } |-> FALSE ]>>,
            var0,
            <<[ terminalArg9 \in { TRUE, FALSE } |-> FALSE ]>>,
            var0 }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \E q3 \in { FALSE, FALSE, FALSE, FALSE, FALSE, FALSE, FALSE }: q3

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
Prop == <>([]([](FALSE ~> FALSE)) ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
