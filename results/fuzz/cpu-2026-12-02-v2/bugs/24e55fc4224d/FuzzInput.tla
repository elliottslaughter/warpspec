------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Int) => <<Str>>);
*)
Op2(parameter1) == [ terminalArg3 \in { TRUE, FALSE } |-> <<"">> ][FALSE]

(*
  @type: ((((Seq(Bool) -> Set(Bool)) -> { field0: <<Bool, Int>> })) => Bool);
*)
Act5(actionArg4) == var0' = 1

(*
  @type: (() => Bool);
*)
Init == var0 \in { ((1 + 1) ^ 1 - 1), 1 } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ Act5([field1 |->
            [
              terminalArg6 \in
                { [ indexedArg7 \in {<<TRUE>>} |-> {TRUE} ],
                  [ indexedArg8 \in {<<FALSE>>} |-> {FALSE} ] } |->
                [field0 |-> <<FALSE, 1>>]
            ],
          field2 |->
            <<
              <<"", "default_OF_MODEL">>, [
                terminalArg9 \in { 1, 2, 3 } |->
                  FALSE
              ]
            >>,
          field3 |->
            [ terminalArg10 \in { TRUE, FALSE } |-> "default_OF_MODEL" ],
          field4 |-> FALSE][
          "field1"
        ])
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
