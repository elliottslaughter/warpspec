------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set((<<MODEL, Bool>> -> Bool));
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
Act4 == var0' = var0 \union var0

(*
  @type: (() => Bool);
*)
Act5 ==
  var0'
    = { [ indexedArg6 \in {<<"value1_OF_MODEL", TRUE>>} |-> TRUE ],
      [ indexedArg7 \in {<<"value2_OF_MODEL", FALSE>>} |-> FALSE ] }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in DOMAIN (CASE { TRUE, FALSE } \subseteq { TRUE, FALSE }
          -> [
            terminalArg8 \in
              { {[ indexedArg9 \in {<<"value1_OF_MODEL", TRUE>>} |-> TRUE ]},
                {[ indexedArg10 \in {<<"value2_OF_MODEL", FALSE>>} |-> FALSE ]} } |->
              <<"1", "2", "3">>
          ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam11 \in <<{ "value1_OF_MODEL", "value2_OF_MODEL" }>>[1]:
        \E actionParam12 \in { <<
            <<1, 1>>, [
              indexedArg13 \in {"value1_OF_MODEL"} |->
                "value1_OF_MODEL"
            ], [
              indexedArg14 \in {TRUE} |->
                [field0 |-> "value1_OF_MODEL", field1 |-> TRUE]
            ]
          >>,
          <<
            <<2, 2>>, [
              indexedArg15 \in {"value2_OF_MODEL"} |->
                "value2_OF_MODEL"
            ], [
              indexedArg16 \in {FALSE} |->
                [field0 |-> "value2_OF_MODEL", field1 |-> FALSE]
            ]
          >>,
          <<
            <<3, 3>>, [
              indexedArg17 \in {"value3_OF_MODEL"} |->
                "value3_OF_MODEL"
            ], [
              indexedArg18 \in {TRUE} |->
                [field0 |-> "value3_OF_MODEL", field1 |-> TRUE]
            ]
          >> }:
          step < 5
            /\ var0'
              = { [ indexedArg19 \in {<<"value1_OF_MODEL", TRUE>>} |-> TRUE ],
                [ indexedArg20 \in {<<"value2_OF_MODEL", FALSE>>} |-> FALSE ] }
            /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*@type: (() => Int); *) LocalOp1 == Head(<<>>) IN
    LET (*@type: ((Set(Bool)) => Int); *) LocalOp3(parameter2) == step IN 1)
      <= step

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
