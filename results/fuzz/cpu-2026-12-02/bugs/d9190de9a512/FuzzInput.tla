------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(<<Str>>);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq(Int));
*)
Op1 == <<1, 1, 1>> \o <<1, 2, 3>>

(*
  @type: ((Int, <<{ field0: Seq(Str) }>>) => Bool);
*)
Act18(actionArg16, actionArg17) == var0' = <<<<"1">>, <<"2">>, <<"3">>>>

(*
  @type: (() => Bool);
*)
Init == var0 \in {<<<<"">>>>} /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam19 \in { [field1 |-> IF FALSE THEN <<1>>[1] ELSE 1,
          field2 |-> 1],
        [field1 |-> 1, field2 |-> 1],
        [field1 |-> 1, field2 |-> 1] }:
        step < 5 /\ var0' = <<<<"1">>, <<"2">>, <<"3">>>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [
    terminalArg2 \in
      { [ indexedArg3 \in {[ indexedArg4 \in {1} |-> TRUE ]} |-> {"1"} ],
        [ indexedArg5 \in {[ indexedArg6 \in {2} |-> FALSE ]} |-> {"2"} ],
        [ indexedArg7 \in {[ indexedArg8 \in {3} |-> TRUE ]} |-> {"3"} ] } |->
      FALSE
  ]
    = [
      terminalArg9 \in
        { [ indexedArg10 \in {[ indexedArg11 \in {1} |-> TRUE ]} |-> {"1"} ],
          [ indexedArg12 \in {[ indexedArg13 \in {2} |-> FALSE ]} |-> {"2"} ],
          [ indexedArg14 \in {[ indexedArg15 \in {3} |-> TRUE ]} |-> {"3"} ] } |->
        FALSE
    ]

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
