------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<Seq(Bool)>>;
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
Op1 == Head(<<"1", "2", "3">>)

(*
  @type: (() => Bool);
*)
Init == var0 = <<<<<<TRUE, FALSE>>>>>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in (LET (*
            @type: ((MODEL, Seq(Seq(<<Bool>>))) => Set(<<Seq(Bool)>>));
          *)
          LocalOp8(parameter6, parameter7) == { <<<<TRUE>>>>, <<<<FALSE>>>> }
          IN
          { <<<<TRUE>>>>, <<<<FALSE>>>> })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  ({ [ indexedArg2 \in {"value1_OF_MODEL"} |-> TRUE ],
    [ indexedArg3 \in {"value2_OF_MODEL"} |-> FALSE ] }
    \subseteq { [ indexedArg4 \in {"value1_OF_MODEL"} |-> TRUE ],
      [ indexedArg5 \in {"value2_OF_MODEL"} |-> FALSE ] })
    \notin { TRUE, FALSE }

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
  [](<>([]([ terminalArg9 \in { TRUE, FALSE } |-> FALSE ][FALSE]))) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
