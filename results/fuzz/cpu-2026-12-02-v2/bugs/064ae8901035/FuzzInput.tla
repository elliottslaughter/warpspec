------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set((MODEL -> Seq(Bool)));
  *)
  var0

VARIABLE
  (*
    @type: (Bool -> Bool);
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in (LET (*
        @type: ((Str, { field0: (Int -> <<Str>>), field1: MODEL, field2: Str }) => Set(Set((MODEL -> Seq(Bool)))));
      *)
      LocalOp4(parameter2, parameter3) ==
        { {[ indexedArg5 \in {"value1_OF_MODEL"} |-> <<TRUE>> ]},
          {[ indexedArg6 \in {"value2_OF_MODEL"} |-> <<FALSE>> ]} }
      IN
      { {[ indexedArg7 \in {"value1_OF_MODEL"} |-> <<TRUE>> ]},
        {[ indexedArg8 \in {"value2_OF_MODEL"} |-> <<FALSE>> ]} })
    /\ var1 = [ terminalArg9 \in { TRUE, FALSE } |-> FALSE ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam10 \in {((IF ~((CASE (CASE 1 > 1 -> 1) ^ 1 <= 1
          -> <<FALSE, [field3 |-> 1]>>)[
        2
      ][
        "field3"
      ]
        < 1)
      THEN <<{<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>}>>
      ELSE <<{<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>}>>)
        \o <<{<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>}>>)[
        1
      ]}
        \ { {<<<<"1">>>>}, {<<<<"2">>>>}, {<<<<"3">>>>} }:
        step < 5
          /\ var0'
            = { [ indexedArg11 \in {"value1_OF_MODEL"} |-> <<TRUE>> ],
              [ indexedArg12 \in {"value2_OF_MODEL"} |-> <<FALSE>> ] }
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv == -step >= step

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  IsFiniteSet({ [
      [ terminalArg15 \in { TRUE, FALSE } |-> <<{"1"}, {"2"}, {"3"}>> ] EXCEPT
        ![(LET (*
          @type: (((Int -> Int)) => Seq(Str));
        *)
        LocalOp14(parameter13) == SubSeq(<<"1", "2", "3">>, step, 1)
        IN
        Head(<<"1", "2", "3">>))
          /= ""] =
          <<{"1"}, {"2"}, {"3"}>>
    ],
    [ terminalArg16 \in { TRUE, FALSE } |-> <<{"1"}, {"2"}, {"3"}>> ],
    [ terminalArg17 \in { TRUE, FALSE } |-> <<{"1"}, {"2"}, {"3"}>> ] })

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
